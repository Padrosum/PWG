//! Deniz savaşı çekirdeği: taşıma gemileri, kıyı çıkarması, geri çekilme,
//! savaş gemisi devriyesi, topçu mermileri, gemi sağlığı ve gazilik.

use crate::PlayerId;
use crate::attack::Attack;
use crate::config::Rules;
use crate::game::{ActionError, Game, GamePhase};
use crate::unit::{UnitKind, warship_gold_cost};
use pbattle_map::Map;

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub enum ShipKind {
    Transport {
        troops: f64,
        target_owner: Option<PlayerId>,
        origin_shore: u32,
        origin_water: u32,
        dest_shore: u32,
        retreating: bool,
        from_port: bool,
    },
    Warship {
        patrol_center: u32,
        kills: u32,
        veterancy: u8,
        fire_cooldown: u32,
        regen_delay: u32,
        target_ship: Option<u32>,
    },
    /// Ticaret gemisi: kendi limanından başka bir ulusun limanına mal taşır;
    /// varınca iki taraf da `gold` kazanır.
    Trade {
        origin_port: u32,
        dest_port: u32,
        dest_owner: PlayerId,
        gold: f64,
    },
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Ship {
    pub id: u32,
    pub owner: PlayerId,
    pub x: f32,
    pub y: f32,
    /// Radyan cinsinden yön (`atan2(dy, dx)`).
    pub heading: f32,
    pub hp: f32,
    pub max_hp: f32,
    pub path: Vec<u32>,
    pub waypoint: usize,
    pub kind: ShipKind,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Shell {
    pub owner: PlayerId,
    pub shooter: u32,
    pub x: f32,
    pub y: f32,
    pub target_x: f32,
    pub target_y: f32,
    pub target_ship: u32,
    pub damage: f32,
}

impl Ship {
    pub fn is_warship(&self) -> bool {
        matches!(self.kind, ShipKind::Warship { .. })
    }

    pub fn is_transport(&self) -> bool {
        matches!(self.kind, ShipKind::Transport { .. })
    }

    pub fn is_trade(&self) -> bool {
        matches!(self.kind, ShipKind::Trade { .. })
    }

    /// Ticaret gemisinin yükü (varışta iki tarafa ödenecek altın).
    pub fn cargo(&self) -> f64 {
        match self.kind {
            ShipKind::Trade { gold, .. } => gold,
            _ => 0.0,
        }
    }

    pub fn is_retreating(&self) -> bool {
        matches!(
            self.kind,
            ShipKind::Transport {
                retreating: true,
                ..
            }
        )
    }

    pub fn troops(&self) -> f64 {
        match self.kind {
            ShipKind::Transport { troops, .. } => troops,
            _ => 0.0,
        }
    }

    pub fn veterancy(&self) -> u8 {
        match self.kind {
            ShipKind::Warship { veterancy, .. } => veterancy,
            _ => 0,
        }
    }

    pub fn kills(&self) -> u32 {
        match self.kind {
            ShipKind::Warship { kills, .. } => kills,
            _ => 0,
        }
    }

    pub fn patrol_center(&self) -> Option<u32> {
        match self.kind {
            ShipKind::Warship { patrol_center, .. } => Some(patrol_center),
            _ => None,
        }
    }

    pub fn dest_shore(&self) -> Option<u32> {
        match self.kind {
            ShipKind::Transport {
                dest_shore,
                origin_shore,
                retreating,
                ..
            } => Some(if retreating { origin_shore } else { dest_shore }),
            _ => None,
        }
    }

    pub fn veterancy_title(level: u8) -> &'static str {
        match level {
            0 => "Acemi",
            1 => "Kıdemli",
            2 => "Gazi",
            _ => "Seçkin",
        }
    }

    pub fn veterancy_for_kills(kills: u32) -> u8 {
        match kills {
            0 => 0,
            1..=2 => 1,
            3..=5 => 2,
            _ => 3,
        }
    }

    pub fn max_hp_for_veterancy(base: f32, vet: u8) -> f32 {
        let mult = match vet {
            0 => 1.0,
            1 => 1.15,
            2 => 1.35,
            _ => 1.60,
        };
        base * mult
    }

    pub fn effective_range(&self, rules: &Rules) -> f32 {
        match self.kind {
            ShipKind::Warship { veterancy, .. } => {
                if veterancy >= 3 {
                    rules.warship_range * 1.15
                } else {
                    rules.warship_range
                }
            }
            _ => 0.0,
        }
    }

    pub fn effective_damage(&self, rules: &Rules) -> f32 {
        match self.kind {
            ShipKind::Warship { veterancy, .. } => {
                let mult = match veterancy {
                    0 => 1.0,
                    1 => 1.15,
                    2 => 1.35,
                    _ => 1.60,
                };
                rules.warship_damage * mult
            }
            _ => 0.0,
        }
    }

    pub fn effective_speed(&self, rules: &Rules) -> f32 {
        match self.kind {
            ShipKind::Transport { from_port, .. } => {
                if from_port {
                    rules.transport_speed * rules.port_transport_speed_bonus
                } else {
                    rules.transport_speed
                }
            }
            ShipKind::Warship { veterancy, .. } => {
                let mult = match veterancy {
                    0 => 1.0,
                    1 => 1.10,
                    2 => 1.20,
                    _ => 1.30,
                };
                rules.warship_speed * mult
            }
            ShipKind::Trade { .. } => rules.trade_ship_speed,
        }
    }

    pub fn effective_reload(&self, rules: &Rules) -> u32 {
        match self.kind {
            ShipKind::Warship { veterancy, .. } => {
                let mult = match veterancy {
                    0 | 1 => 1.0,
                    2 => 0.85,
                    _ => 0.75,
                };
                ((rules.warship_reload_ticks as f32 * mult).round() as u32).max(4)
            }
            _ => u32::MAX,
        }
    }

    pub fn current_tile(&self, map: &Map) -> u32 {
        let x = (self.x.floor() as i32).clamp(0, map.width() as i32 - 1) as u32;
        let y = (self.y.floor() as i32).clamp(0, map.height() as i32 - 1) as u32;
        map.idx(x, y)
    }

    /// Rota boyunca ilerler; son noktaya ulaşıldıysa `true` döner.
    fn advance(&mut self, map_width: u32, speed: f32) -> bool {
        let mut left = speed;
        while self.waypoint < self.path.len() && left > 0.0 {
            let wp = self.path[self.waypoint];
            let tx = (wp % map_width) as f32 + 0.5;
            let ty = (wp / map_width) as f32 + 0.5;
            let dx = tx - self.x;
            let dy = ty - self.y;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist > 1e-4 {
                self.heading = dy.atan2(dx);
            }
            if dist <= left {
                self.x = tx;
                self.y = ty;
                left -= dist;
                self.waypoint += 1;
            } else {
                self.x += dx / dist * left;
                self.y += dy / dist * left;
                left = 0.0;
            }
        }
        self.waypoint >= self.path.len()
    }
}

impl Game {
    /// Oyuncunun belirli bir su bileşeninde en iyi kalkış noktasını bulur:
    /// önce o denizdeki tamamlanmış limanlar, yoksa en yakın kıyı karesi.
    /// Dönüş: `(kıyı_kara, komşu_su, limandan_mı)`.
    pub fn best_launch_point(
        &self,
        player: PlayerId,
        water_comp: u32,
        target_water: u32,
    ) -> Option<(u32, u32, bool)> {
        let nav = self.map.sea_nav();
        let tx = self.map.x(target_water) as i64;
        let ty = self.map.y(target_water) as i64;

        // 1) Aynı su bileşeninde tamamlanmış liman.
        let mut best_port: Option<(i64, u32, u32)> = None;
        for u in self.units() {
            if u.owner != player || u.kind != UnitKind::Port || u.is_under_construction() {
                continue;
            }
            if let Some(w) = nav.adjacent_water_in(&self.map, u.tile, water_comp) {
                let dx = self.map.x(w) as i64 - tx;
                let dy = self.map.y(w) as i64 - ty;
                let d2 = dx * dx + dy * dy;
                if best_port.is_none_or(|(bd, bt, _)| (d2, u.tile) < (bd, bt)) {
                    best_port = Some((d2, u.tile, w));
                }
            }
        }
        if let Some((_, shore, water)) = best_port {
            return Some((shore, water, true));
        }

        // 2) Oyuncunun o denize bakan en yakın kıyı karesi.
        let mut best_shore: Option<(i64, u32, u32)> = None;
        for shore in self.shore_tiles_of(player) {
            if let Some(w) = nav.adjacent_water_in(&self.map, shore, water_comp) {
                let dx = self.map.x(w) as i64 - tx;
                let dy = self.map.y(w) as i64 - ty;
                let d2 = dx * dx + dy * dy;
                if best_shore.is_none_or(|(bd, bt, _)| (d2, shore) < (bd, bt)) {
                    best_shore = Some((d2, shore, w));
                }
            }
        }
        best_shore.map(|(_, shore, water)| (shore, water, false))
    }

    /// Tamamlanmış bir limandan savaş gemisi üretir ve seçilen su noktasına devriyeye yollar.
    pub fn build_warship(
        &mut self,
        player: PlayerId,
        target_water: u32,
    ) -> Result<u32, ActionError> {
        if self.phase != GamePhase::Playing {
            return Err(ActionError::NotPlaying);
        }
        let gold = match self.player(player) {
            Some(p) if p.alive => p.gold,
            _ => return Err(ActionError::Dead),
        };
        let active = self.warship_count(player);
        if active >= self.rules.max_warships {
            return Err(ActionError::LimitReached);
        }
        let cost = warship_gold_cost(active);
        if gold < cost {
            return Err(ActionError::NotEnoughGold);
        }

        let patrol_water = self
            .map
            .sea_nav()
            .nearest_navigable_water(&self.map, target_water, 5)
            .ok_or(ActionError::NotWater)?;
        let comp = self
            .map
            .sea_nav()
            .water_component(patrol_water)
            .ok_or(ActionError::NotWater)?;

        let tx = self.map.x(patrol_water) as i64;
        let ty = self.map.y(patrol_water) as i64;
        let mut best_port: Option<(i64, u32, u32)> = None;
        {
            let nav = self.map.sea_nav();
            for u in self.units() {
                if u.owner != player || u.kind != UnitKind::Port || u.is_under_construction() {
                    continue;
                }
                if let Some(w) = nav.adjacent_water_in(&self.map, u.tile, comp) {
                    let dx = self.map.x(w) as i64 - tx;
                    let dy = self.map.y(w) as i64 - ty;
                    let d2 = dx * dx + dy * dy;
                    if best_port.is_none_or(|(bd, bt, _)| (d2, u.tile) < (bd, bt)) {
                        best_port = Some((d2, u.tile, w));
                    }
                }
            }
        }
        let (_, _, spawn_water) = best_port.ok_or(ActionError::NoPort)?;
        let path = self
            .map
            .sea_nav()
            .find_path(&self.map, spawn_water, patrol_water)
            .ok_or(ActionError::NoSeaRoute)?;

        self.player_mut(player).unwrap().gold -= cost;
        let id = self.alloc_ship_id();
        let x = self.map.x(spawn_water) as f32 + 0.5;
        let y = self.map.y(spawn_water) as f32 + 0.5;
        let wp = usize::from(path.len() > 1);
        let hp = self.rules.warship_hp;
        self.push_ship(Ship {
            id,
            owner: player,
            x,
            y,
            heading: 0.0,
            hp,
            max_hp: hp,
            path,
            waypoint: wp,
            kind: ShipKind::Warship {
                patrol_center: patrol_water,
                kills: 0,
                veterancy: 0,
                fire_cooldown: 0,
                regen_delay: 0,
                target_ship: None,
            },
        });
        Ok(id)
    }

    /// Seçili savaş gemisinin devriye merkezini yeni su noktasına taşır.
    pub fn move_warship(
        &mut self,
        player: PlayerId,
        ship_id: u32,
        target_water: u32,
    ) -> Result<(), ActionError> {
        if self.phase != GamePhase::Playing {
            return Err(ActionError::NotPlaying);
        }
        if !self.player(player).is_some_and(|p| p.alive) {
            return Err(ActionError::Dead);
        }
        let patrol_water = self
            .map
            .sea_nav()
            .nearest_navigable_water(&self.map, target_water, 5)
            .ok_or(ActionError::NotWater)?;

        let idx = self
            .ships()
            .iter()
            .position(|s| s.id == ship_id && s.owner == player && s.is_warship())
            .ok_or(ActionError::InvalidShip)?;

        let cur = self.ships()[idx].current_tile(&self.map);
        let start_water = self
            .map
            .sea_nav()
            .nearest_navigable_water(&self.map, cur, 4)
            .ok_or(ActionError::NoSeaRoute)?;
        let path = self
            .map
            .sea_nav()
            .find_path(&self.map, start_water, patrol_water)
            .ok_or(ActionError::NoSeaRoute)?;

        let wp = usize::from(path.len() > 1);
        if let Some(ship) = self.ship_mut_by_index(idx) {
            ship.path = path;
            ship.waypoint = wp;
            if let ShipKind::Warship {
                patrol_center,
                target_ship,
                ..
            } = &mut ship.kind
            {
                *patrol_center = patrol_water;
                *target_ship = None;
            }
        }
        Ok(())
    }

    /// Kıyıya birlik taşımak üzere deniz taşıtı kaldırır.
    pub fn launch_transport(
        &mut self,
        attacker: PlayerId,
        dest_tile: u32,
        ratio: f64,
    ) -> Result<u32, ActionError> {
        if self.phase != GamePhase::Playing {
            return Err(ActionError::NotPlaying);
        }
        let troops = match self.player(attacker) {
            Some(p) if p.alive => p.troops,
            _ => return Err(ActionError::Dead),
        };
        let send = troops * ratio.clamp(0.01, 1.0);
        if send < 100.0 {
            return Err(ActionError::NotEnoughTroops);
        }

        // Hedef kıyı karesini belirle.
        let (dest_shore, dest_water, target_owner) =
            self.resolve_landing_shore(attacker, dest_tile)?;
        if let Some(t) = target_owner {
            let p = self.player(t).ok_or(ActionError::InvalidTarget)?;
            if !p.alive || t == attacker {
                return Err(ActionError::InvalidTarget);
            }
            if p.is_immune(self.tick) {
                return Err(ActionError::Immune);
            }
            if self.allied(attacker, t) {
                return Err(ActionError::Allied);
            }
        }

        let comp = self
            .map
            .sea_nav()
            .water_component(dest_water)
            .ok_or(ActionError::NoSeaRoute)?;
        let (origin_shore, origin_water, from_port) = self
            .best_launch_point(attacker, comp, dest_water)
            .ok_or(ActionError::NoSeaRoute)?;

        let path = self
            .map
            .sea_nav()
            .find_path(&self.map, origin_water, dest_water)
            .ok_or(ActionError::NoSeaRoute)?;

        self.player_mut(attacker).unwrap().troops -= send;
        self.note_aggression(attacker, target_owner);
        let id = self.alloc_ship_id();
        let x = self.map.x(origin_water) as f32 + 0.5;
        let y = self.map.y(origin_water) as f32 + 0.5;
        let wp = usize::from(path.len() > 1);
        let hp = self.rules.transport_hp;
        self.push_ship(Ship {
            id,
            owner: attacker,
            x,
            y,
            heading: 0.0,
            hp,
            max_hp: hp,
            path,
            waypoint: wp,
            kind: ShipKind::Transport {
                troops: send,
                target_owner,
                origin_shore,
                origin_water,
                dest_shore,
                retreating: false,
                from_port,
            },
        });
        Ok(id)
    }

    /// Tıklanan kara ya da su karesinden çıkarma yapılacak kıyı karesini çözer.
    fn resolve_landing_shore(
        &self,
        attacker: PlayerId,
        dest_tile: u32,
    ) -> Result<(u32, u32, Option<PlayerId>), ActionError> {
        let nav = self.map.sea_nav();
        if self.is_conquerable(dest_tile) {
            let owner = self.owner_at(dest_tile);
            if owner == Some(attacker) {
                return Err(ActionError::InvalidTarget);
            }
            if self.map.is_shoreline(dest_tile)
                && let Some(w) = nav.adjacent_water(&self.map, dest_tile)
            {
                return Ok((dest_tile, w, owner));
            }
            // İç kara tıklandıysa aynı sahibine ait en yakın kıyıyı bul.
            let sx = self.map.x(dest_tile) as i32;
            let sy = self.map.y(dest_tile) as i32;
            let r = 36i32;
            let mut best: Option<(i32, u32, u32)> = None;
            for dy in -r..=r {
                let y = sy + dy;
                if y < 0 || y >= self.map.height() as i32 {
                    continue;
                }
                for dx in -r..=r {
                    let x = sx + dx;
                    if x < 0 || x >= self.map.width() as i32 {
                        continue;
                    }
                    let d2 = dx * dx + dy * dy;
                    if d2 > r * r {
                        continue;
                    }
                    let t = self.map.idx(x as u32, y as u32);
                    if self.is_conquerable(t)
                        && self.map.is_shoreline(t)
                        && self.owner_at(t) == owner
                        && let Some(w) = nav.adjacent_water(&self.map, t)
                        && best.is_none_or(|(bd, bt, _)| (d2, t) < (bd, bt))
                    {
                        best = Some((d2, t, w));
                    }
                }
            }
            let (_, shore, water) = best.ok_or(ActionError::NoSeaRoute)?;
            return Ok((shore, water, owner));
        }

        // Su tıklandıysa yakındaki düşman/tarafsız kıyıya yasla.
        let (shore, water) = nav
            .nearest_shore(&self.map, dest_tile, None, 16)
            .ok_or(ActionError::NoSeaRoute)?;
        let owner = self.owner_at(shore);
        if owner == Some(attacker) {
            return Err(ActionError::InvalidTarget);
        }
        Ok((shore, water, owner))
    }

    /// Seferdeki taşıma gemisini kalkış kıyısına (veya en yakın kendi kıyısına) geri çeker.
    pub fn retreat_ship(&mut self, player: PlayerId, ship_id: u32) -> Result<(), ActionError> {
        if self.phase != GamePhase::Playing {
            return Err(ActionError::NotPlaying);
        }
        if !self.player(player).is_some_and(|p| p.alive) {
            return Err(ActionError::Dead);
        }
        let idx = self
            .ships()
            .iter()
            .position(|s| {
                s.id == ship_id && s.owner == player && s.is_transport() && !s.is_retreating()
            })
            .ok_or(ActionError::InvalidShip)?;

        let (cur_tile, origin_shore, origin_water) = {
            let s = &self.ships()[idx];
            match s.kind {
                ShipKind::Transport {
                    origin_shore,
                    origin_water,
                    ..
                } => (s.current_tile(&self.map), origin_shore, origin_water),
                _ => return Err(ActionError::InvalidShip),
            }
        };

        let start_water = self
            .map
            .sea_nav()
            .nearest_navigable_water(&self.map, cur_tile, 4)
            .unwrap_or(origin_water);
        let comp = self
            .map
            .sea_nav()
            .water_component(start_water)
            .ok_or(ActionError::NoSeaRoute)?;

        let (home_shore, home_water) = if self.owner_at(origin_shore) == Some(player)
            && self.map.sea_nav().same_water(start_water, origin_water)
        {
            (origin_shore, origin_water)
        } else if let Some((s, w, _)) = self.best_launch_point(player, comp, start_water) {
            (s, w)
        } else {
            (origin_shore, origin_water)
        };

        let path = self
            .map
            .sea_nav()
            .find_path(&self.map, start_water, home_water)
            .unwrap_or_else(|| vec![start_water, home_water]);
        let wp = usize::from(path.len() > 1);

        if let Some(ship) = self.ship_mut_by_index(idx) {
            ship.path = path;
            ship.waypoint = wp;
            if let ShipKind::Transport {
                origin_shore,
                origin_water,
                retreating,
                ..
            } = &mut ship.kind
            {
                *origin_shore = home_shore;
                *origin_water = home_water;
                *retreating = true;
            }
        }
        Ok(())
    }

    /// Her tick çağrılır: gemileri hareket ettirir, çıkarmaları çözer, savaş
    /// gemilerini devriyeye ve ateşe sürer, topçu mermilerini ilerletir.
    pub(crate) fn step_naval(&mut self) {
        self.step_ships();
        self.step_shells();
    }

    fn step_ships(&mut self) {
        let rules = self.rules.clone();
        let mut landed: Vec<(u32, PlayerId, u32, f64)> = Vec::new();
        let mut returned: Vec<(u32, PlayerId, f64)> = Vec::new();
        let mut retreat_ids: Vec<(PlayerId, u32)> = Vec::new();
        let mut patrol_requests: Vec<(usize, u32, u32)> = Vec::new();
        let mut intercept_requests: Vec<(usize, u32, u32)> = Vec::new();
        let mut new_shells: Vec<Shell> = Vec::new();

        // Savaş gemisi hedef taraması için anlık gemi özetleri.
        struct ShipSnap {
            id: u32,
            owner: PlayerId,
            x: f32,
            y: f32,
            warship: bool,
            trade: bool,
            comp: Option<u32>,
        }
        let snaps: Vec<ShipSnap> = {
            let nav = self.map.sea_nav();
            self.ships()
                .iter()
                .map(|s| {
                    let t = s.current_tile(&self.map);
                    ShipSnap {
                        id: s.id,
                        owner: s.owner,
                        x: s.x,
                        y: s.y,
                        warship: s.is_warship(),
                        trade: s.is_trade(),
                        comp: nav.water_component(t),
                    }
                })
                .collect()
        };

        // Savaş gemisi kime ateş eder: müttefike asla; ticaret gemisine yalnız
        // savaştığı ya da ambargo koyduğu ulusunkine (abluka).
        let war_pairs: Vec<(PlayerId, PlayerId)> = self
            .attacks()
            .iter()
            .filter_map(|a| a.target.map(|t| (a.attacker, t)))
            .chain(self.ships().iter().filter_map(|s| match &s.kind {
                ShipKind::Transport {
                    target_owner: Some(t),
                    ..
                } => Some((s.owner, *t)),
                _ => None,
            }))
            .collect();
        let hostile = |game: &Game, me: PlayerId, other: PlayerId, trade: bool| -> bool {
            if game.allied(me, other) {
                return false;
            }
            if !trade {
                return true;
            }
            game.diplomacy().embargoes(me, other)
                || war_pairs
                    .iter()
                    .any(|&(a, b)| (a == me && b == other) || (a == other && b == me))
        };
        let mut arrived: Vec<(u32, PlayerId, u32, PlayerId, f64)> = Vec::new();

        let tick = self.tick;
        let ship_count = self.ships().len();
        for idx in 0..ship_count {
            let speed = self.ships()[idx].effective_speed(&rules);
            let owner = self.ships()[idx].owner;
            if !self.player(owner).is_some_and(|p| p.alive) {
                continue;
            }
            let map_w = self.map.width();
            let reached = self.ship_mut_by_index(idx).unwrap().advance(map_w, speed);

            let ship_id = self.ships()[idx].id;
            match self.ships()[idx].kind.clone() {
                ShipKind::Transport {
                    troops,
                    dest_shore,
                    retreating,
                    ..
                } => {
                    if reached {
                        if retreating {
                            returned.push((ship_id, owner, troops));
                        } else {
                            // Hedef doğma korumasındaysa çıkarma yerine geri çekil.
                            let immune = self
                                .owner_at(dest_shore)
                                .and_then(|o| self.player(o))
                                .is_some_and(|p| p.id != owner && p.is_immune(tick));
                            if immune {
                                retreat_ids.push((owner, ship_id));
                            } else {
                                landed.push((ship_id, owner, dest_shore, troops));
                            }
                        }
                    }
                }
                ShipKind::Trade {
                    dest_port,
                    dest_owner,
                    gold,
                    ..
                } => {
                    if reached {
                        arrived.push((ship_id, owner, dest_port, dest_owner, gold));
                    }
                }
                ShipKind::Warship {
                    patrol_center,
                    fire_cooldown,
                    regen_delay,
                    ..
                } => {
                    let sx = self.ships()[idx].x;
                    let sy = self.ships()[idx].y;
                    let range = self.ships()[idx].effective_range(&rules);
                    let damage = self.ships()[idx].effective_damage(&rules);
                    let reload = self.ships()[idx].effective_reload(&rules);
                    let comp = snaps[idx].comp;

                    // Çatışma dışı onarım (kendi limanına yakınsa %50 daha hızlı).
                    let near_port = self.units().iter().any(|u| {
                        u.owner == owner
                            && u.kind == UnitKind::Port
                            && !u.is_under_construction()
                            && {
                                let dx = self.map.x(u.tile) as f32 - sx;
                                let dy = self.map.y(u.tile) as f32 - sy;
                                dx * dx + dy * dy <= 24.0 * 24.0
                            }
                    });
                    if let Some(ship) = self.ship_mut_by_index(idx) {
                        if let ShipKind::Warship {
                            fire_cooldown: fc,
                            regen_delay: rd,
                            ..
                        } = &mut ship.kind
                        {
                            *fc = fc.saturating_sub(1);
                            *rd = rd.saturating_sub(1);
                        }
                        if regen_delay == 0 && ship.hp < ship.max_hp {
                            let heal =
                                rules.warship_regen_per_tick * if near_port { 1.5 } else { 1.0 };
                            ship.hp = (ship.hp + heal).min(ship.max_hp);
                        }
                    }

                    // Menzildeki en öncelikli düşman gemisini ara (taşıma gemilerine öncelik).
                    let px = self.map.x(patrol_center) as f32 + 0.5;
                    let py = self.map.y(patrol_center) as f32 + 0.5;
                    let detect_r = rules.warship_patrol_radius * 2.4;
                    let mut best_fire: Option<(f32, u32, f32, f32)> = None;
                    let mut best_chase: Option<(f32, u32, f32, f32)> = None;

                    for other in &snaps {
                        if other.owner == owner
                            || other.comp != comp
                            || !hostile(self, owner, other.owner, other.trade)
                        {
                            continue;
                        }
                        if self
                            .player(other.owner)
                            .is_none_or(|p| !p.alive || p.is_immune(tick))
                        {
                            continue;
                        }
                        let dist = ((other.x - sx).powi(2) + (other.y - sy).powi(2)).sqrt();
                        let score = if other.warship { dist } else { dist * 0.72 };
                        if dist <= range
                            && best_fire.is_none_or(|(bs, bid, _, _)| (score, other.id) < (bs, bid))
                        {
                            best_fire = Some((score, other.id, other.x, other.y));
                        }
                        let from_patrol = ((other.x - px).powi(2) + (other.y - py).powi(2)).sqrt();
                        if from_patrol <= detect_r
                            && best_chase
                                .is_none_or(|(bs, bid, _, _)| (score, other.id) < (bs, bid))
                        {
                            best_chase = Some((score, other.id, other.x, other.y));
                        }
                    }

                    if let Some((_, tid, tx, ty)) = best_fire {
                        if fire_cooldown == 0 {
                            new_shells.push(Shell {
                                owner,
                                shooter: ship_id,
                                x: sx,
                                y: sy,
                                target_x: tx,
                                target_y: ty,
                                target_ship: tid,
                                damage,
                            });
                            if let Some(ship) = self.ship_mut_by_index(idx)
                                && let ShipKind::Warship {
                                    fire_cooldown: fc,
                                    target_ship,
                                    ..
                                } = &mut ship.kind
                            {
                                *fc = reload;
                                *target_ship = Some(tid);
                            }
                        }
                    } else if let Some((_, tid, tx, ty)) = best_chase {
                        if let Some(ship) = self.ship_mut_by_index(idx)
                            && let ShipKind::Warship { target_ship, .. } = &mut ship.kind
                        {
                            *target_ship = Some(tid);
                        }
                        if (tick + ship_id as u64).is_multiple_of(8) || reached {
                            let gx =
                                (tx.floor() as i32).clamp(0, self.map.width() as i32 - 1) as u32;
                            let gy =
                                (ty.floor() as i32).clamp(0, self.map.height() as i32 - 1) as u32;
                            if let Some(c) = comp {
                                intercept_requests.push((idx, self.map.idx(gx, gy), c));
                            }
                        }
                    } else {
                        if let Some(ship) = self.ship_mut_by_index(idx)
                            && let ShipKind::Warship { target_ship, .. } = &mut ship.kind
                        {
                            *target_ship = None;
                        }
                        if reached && let Some(c) = comp {
                            patrol_requests.push((idx, patrol_center, c));
                        }
                    }
                }
            }
        }

        // Devriye ve önleme rotalarını güncelle.
        for (idx, target_tile, comp) in intercept_requests {
            let cur = self.ships()[idx].current_tile(&self.map);
            let nav = self.map.sea_nav();
            if let Some(start) = nav.nearest_navigable_water(&self.map, cur, 3)
                && let Some(goal) = nav.nearest_navigable_water(&self.map, target_tile, 3)
                && nav.water_component(goal) == Some(comp)
                && let Some(path) = nav.find_path(&self.map, start, goal)
            {
                let wp = usize::from(path.len() > 1);
                if let Some(s) = self.ship_mut_by_index(idx) {
                    s.path = path;
                    s.waypoint = wp;
                }
            }
        }

        for (idx, center, comp) in patrol_requests {
            if let Some(goal) = self.pick_patrol_waypoint(center, comp, rules.warship_patrol_radius)
            {
                let cur = self.ships()[idx].current_tile(&self.map);
                let nav = self.map.sea_nav();
                if let Some(start) = nav.nearest_navigable_water(&self.map, cur, 3)
                    && let Some(path) = nav.find_path(&self.map, start, goal)
                {
                    let wp = usize::from(path.len() > 1);
                    if let Some(s) = self.ship_mut_by_index(idx) {
                        s.path = path;
                        s.waypoint = wp;
                    }
                }
            }
        }

        // Mermileri ekle.
        for sh in new_shells {
            self.push_shell(sh);
        }

        // Dokunulmaz hedefe varan taşıma gemilerini geri çek.
        for (owner, ship_id) in retreat_ids {
            let _ = self.retreat_ship(owner, ship_id);
        }

        // Geri dönen gemilerin askerlerini iade et.
        let mut remove_ids: Vec<u32> = Vec::new();
        for (ship_id, owner, troops) in returned {
            remove_ids.push(ship_id);
            if self.player(owner).is_some_and(|p| p.alive) {
                let cap = self.max_troops(owner);
                let p = self.player_mut(owner).unwrap();
                p.troops = (p.troops + troops).min(cap);
            }
        }

        // Limana varan ticaret gemileri.
        for (ship_id, owner, dest_port, dest_owner, gold) in arrived {
            remove_ids.push(ship_id);
            self.deliver_trade(owner, dest_port, dest_owner, gold);
        }

        // Kıyıya ulaşan çıkarmaları çöz.
        for (ship_id, owner, dest_shore, troops) in landed {
            remove_ids.push(ship_id);
            self.land_transport(owner, dest_shore, troops);
        }

        if !remove_ids.is_empty() {
            self.retain_ships(|s| !remove_ids.contains(&s.id));
        }
    }

    fn land_transport(&mut self, owner: PlayerId, dest_shore: u32, mut troops: f64) {
        if !self.player(owner).is_some_and(|p| p.alive) || troops < 1.0 {
            return;
        }
        if !self.is_conquerable(dest_shore) {
            let cap = self.max_troops(owner);
            let p = self.player_mut(owner).unwrap();
            p.troops = (p.troops + troops).min(cap);
            return;
        }

        let target = self.owner_at(dest_shore);
        if target == Some(owner) {
            let cap = self.max_troops(owner);
            let p = self.player_mut(owner).unwrap();
            p.troops = (p.troops + troops).min(cap);
            return;
        }

        // İlk kıyı karesi + çevresinde küçük köprübaşı.
        let mut beachhead = Vec::with_capacity(5);
        let probe = Attack::new(owner, target, troops);
        let (atk_loss, def_loss, _) = self.attack_logic(&probe, dest_shore, 4.0);
        troops -= atk_loss;
        if let Some(d) = target
            && let Some(def) = self.player_mut(d)
        {
            def.troops = (def.troops - def_loss).max(0.0);
        }
        if troops < 1.0 {
            return;
        }
        self.conquer(dest_shore, owner);
        beachhead.push(dest_shore);

        let mut buf = [0u32; 4];
        let n = self.map.neighbors4(dest_shore, &mut buf);
        for &nb in &buf[..n] {
            if troops < 25.0 {
                break;
            }
            if self.is_conquerable(nb) && self.owner_at(nb) == target {
                let p2 = Attack::new(owner, target, troops);
                let (al, dl, _) = self.attack_logic(&p2, nb, 4.0);
                if troops <= al {
                    break;
                }
                troops -= al;
                if let Some(d) = target
                    && let Some(def) = self.player_mut(d)
                {
                    def.troops = (def.troops - dl).max(0.0);
                }
                self.conquer(nb, owner);
                beachhead.push(nb);
            }
        }

        // Küçük savunucu tek seferde düşebilir.
        if let Some(d) = target
            && self
                .player(d)
                .is_some_and(|p| p.alive && p.tiles < self.rules.instant_conquest_tiles)
        {
            let rest: Vec<u32> = self.tiles_of(d).collect();
            for x in rest {
                self.conquer(x, owner);
            }
            if troops > 0.0 && self.player(owner).is_some_and(|p| p.alive) {
                let cap = self.max_troops(owner);
                let p = self.player_mut(owner).unwrap();
                p.troops = (p.troops + troops).min(cap);
            }
            return;
        }

        if troops < 1.0 {
            return;
        }

        // Kalan birliklerle çıkarma cephesinden saldırıyı başlat veya besle.
        self.seed_amphibious_attack(owner, target, troops, &beachhead);
    }

    fn step_shells(&mut self) {
        let speed = self.rules.shell_speed;
        let regen_delay = self.rules.warship_regen_delay;
        let warship_base_hp = self.rules.warship_hp;
        let mut shells = self.take_shells();
        let mut hits: Vec<(u32, u32, PlayerId, f32)> = Vec::new();
        let mut kept = Vec::with_capacity(shells.len());

        for mut sh in shells.drain(..) {
            // Hedef gemi hâlâ hayattaysa mermiyi güncel konumuna yönelt.
            if let Some(target) = self.ship(sh.target_ship) {
                sh.target_x = target.x;
                sh.target_y = target.y;
            }
            let dx = sh.target_x - sh.x;
            let dy = sh.target_y - sh.y;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist <= speed {
                hits.push((sh.target_ship, sh.shooter, sh.owner, sh.damage));
            } else {
                sh.x += dx / dist * speed;
                sh.y += dy / dist * speed;
                kept.push(sh);
            }
        }
        self.set_shells(kept);

        if hits.is_empty() {
            return;
        }

        let mut sunk_ids: Vec<u32> = Vec::new();
        let mut kills_to_credit: Vec<(u32, PlayerId, bool, f64)> = Vec::new();

        for (target_id, shooter_id, shooter_owner, dmg) in hits {
            if sunk_ids.contains(&target_id) {
                continue;
            }
            let Some(idx) = self.ships().iter().position(|s| s.id == target_id) else {
                continue;
            };
            let was_warship = self.ships()[idx].is_warship();
            let victim = self.ships()[idx].owner;
            let cargo = self.ships()[idx].cargo();
            let ship = self.ship_mut_by_index(idx).unwrap();
            ship.hp -= dmg;
            if let ShipKind::Warship {
                regen_delay: rd, ..
            } = &mut ship.kind
            {
                *rd = regen_delay;
            }
            if ship.hp <= 0.0 {
                sunk_ids.push(target_id);
                kills_to_credit.push((shooter_id, shooter_owner, was_warship, cargo));
                if cargo > 0.0 {
                    self.note_trade_sunk(victim, shooter_owner, cargo);
                }
            }
        }

        if !sunk_ids.is_empty() {
            self.retain_ships(|s| !sunk_ids.contains(&s.id));
        }

        for (shooter_id, shooter_owner, was_warship, cargo) in kills_to_credit {
            // Gazilik terfisi.
            if let Some(idx) = self.ships().iter().position(|s| s.id == shooter_id) {
                let ship = self.ship_mut_by_index(idx).unwrap();
                if let ShipKind::Warship {
                    kills, veterancy, ..
                } = &mut ship.kind
                {
                    *kills += 1;
                    let new_vet = Ship::veterancy_for_kills(*kills);
                    if new_vet > *veterancy {
                        *veterancy = new_vet;
                        let new_max = Ship::max_hp_for_veterancy(warship_base_hp, new_vet);
                        let delta = (new_max - ship.max_hp).max(0.0);
                        ship.max_hp = new_max;
                        ship.hp = (ship.hp + delta).min(ship.max_hp);
                    }
                }
            }
            // Deniz ganimeti.
            let max_gold = self.rules.max_gold;
            if let Some(p) = self.player_mut(shooter_owner)
                && p.alive
            {
                // Batırılan ticaret gemisinin yükünün yarısı ganimettir.
                let bounty = if was_warship {
                    75_000.0
                } else if cargo > 0.0 {
                    cargo * 0.5
                } else {
                    25_000.0
                };
                p.gold = (p.gold + bounty).min(max_gold);
            }
        }
    }

    fn pick_patrol_waypoint(&mut self, center: u32, comp: u32, radius: f32) -> Option<u32> {
        let cx = self.map.x(center) as i32;
        let cy = self.map.y(center) as i32;
        let r = radius.round().max(4.0) as i32;
        let span = (r * 2 + 1) as u32;
        let w = self.map.width() as i32;
        let h = self.map.height() as i32;

        for _ in 0..24 {
            let dx = self.rng.below(span) as i32 - r;
            let dy = self.rng.below(span) as i32 - r;
            if dx * dx + dy * dy > r * r {
                continue;
            }
            let x = cx + dx;
            let y = cy + dy;
            if x < 0 || y < 0 || x >= w || y >= h {
                continue;
            }
            let t = self.map.idx(x as u32, y as u32);
            let nav = self.map.sea_nav();
            if nav.water_component(t) == Some(comp) && nav.dist_to_land(t) >= 2 {
                return Some(t);
            }
        }
        Some(center)
    }

    /// Yapay zekâ için: oyuncunun deniz üzerinden ulaşabileceği tarafsız ya da
    /// düşman kıyı hedeflerinden örnekler seçer.
    pub fn sample_sea_targets(
        &mut self,
        player: PlayerId,
        samples: usize,
    ) -> Vec<(Option<PlayerId>, u32)> {
        let mut my_comps: Vec<u32> = Vec::new();
        {
            let nav = self.map.sea_nav();
            for shore in self.shore_tiles_of(player) {
                if let Some(w) = nav.adjacent_water(&self.map, shore)
                    && let Some(c) = nav.water_component(w)
                    && !my_comps.contains(&c)
                {
                    my_comps.push(c);
                }
            }
        }
        if my_comps.is_empty() {
            return Vec::new();
        }
        my_comps.sort_unstable();

        let mut out = Vec::new();
        let shore_count = self.map.sea_nav().shore_tiles().len() as u32;
        if shore_count == 0 {
            return out;
        }
        for _ in 0..samples {
            let idx = self.rng.below(shore_count) as usize;
            let t = self.map.sea_nav().shore_tiles()[idx];
            if !self.is_conquerable(t) {
                continue;
            }
            let owner = self.owner_at(t);
            if owner == Some(player) {
                continue;
            }
            if let Some(o) = owner
                && self
                    .player(o)
                    .is_none_or(|p| !p.alive || p.is_immune(self.tick))
            {
                continue;
            }
            let nav = self.map.sea_nav();
            let reachable = nav
                .adjacent_water(&self.map, t)
                .and_then(|w| nav.water_component(w))
                .is_some_and(|c| my_comps.contains(&c));
            if reachable {
                out.push((owner, t));
                if out.len() >= 12 {
                    break;
                }
            }
        }
        out
    }
}
