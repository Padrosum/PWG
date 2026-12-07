use std::collections::HashSet;

use pbattle_map::{Map, Terrain};

use crate::attack::Attack;
use crate::config::Rules;
use crate::player::{Player, PlayerKind};
use crate::rng::Pcg32;
use crate::unit::{Buildable, Unit, UnitKind};
use crate::{NO_PLAYER, PlayerId};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum GamePhase {
    Spawn,
    Playing,
    Over,
}

#[derive(Clone, Debug)]
pub struct PlayerView {
    pub id: PlayerId,
    pub kind: PlayerKind,
    pub name: String,
    pub color: u32,
    pub troops: f64,
    pub gold: f64,
    pub tiles: u32,
    pub alive: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct GameStats {
    pub land_tiles: u32,
    pub owned_tiles: u32,
    pub human_tiles: u32,
    pub living_players: u32,
    pub attacks: u32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct TickReport {
    pub eliminated: Option<PlayerId>,
    pub winner: Option<PlayerId>,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ActionError {
    #[error("oyun doğma evresinde değil")]
    NotSpawnPhase,
    #[error("oyun sürüyor")]
    NotPlaying,
    #[error("geçersiz kare")]
    InvalidTile,
    #[error("kare dolu veya sahipli değil")]
    Occupied,
    #[error("başka yapıya çok yakın")]
    TooClose,
    #[error("yeterli altın yok")]
    NotEnoughGold,
    #[error("yapı sınırı doldu")]
    LimitReached,
    #[error("yeterli asker yok")]
    NotEnoughTroops,
    #[error("hedef geçersiz")]
    InvalidTarget,
    #[error("oyuncu ölü")]
    Dead,
}

pub const PLAYER_COLORS: [u32; 24] = [
    0xE5484D, 0x3E9BFF, 0x30A46C, 0xF5A524, 0x8E4EC6, 0x12A594, 0xD6409F, 0x9E9E9E, 0xB54708,
    0x0091FF, 0x46A758, 0xFFB224, 0xA180F0, 0x00A2C7, 0xE93D82, 0x707070, 0xD44D0F, 0x52A8FF,
    0x63C174, 0xFFC53D, 0xBAA1F5, 0x29C7DB, 0xF76A9A, 0x8D8D8D,
];

const NATION_NAMES: [&str; 24] = [
    "Aydınlık",
    "Kartal",
    "Bozkurt",
    "Mavi Vatan",
    "Demirözü",
    "Yalçın",
    "Gökçeada",
    "Alaz",
    "Sarıkız",
    "Karadeniz",
    "Akdeniz",
    "Efeler",
    "Trakya",
    "Anadolu",
    "Kapadokya",
    "Likya",
    "Bitinya",
    "Pontus",
    "Kilikya",
    "Mezopotamya",
    "Toros",
    "Ege",
    "Marmara",
    "Van",
];

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Game {
    pub map: Map,
    pub rules: Rules,
    pub tick: u64,
    pub phase: GamePhase,
    /// Her karenin sahibi; `NO_PLAYER` tarafsız demektir.
    owner: Vec<PlayerId>,
    borders: Vec<HashSet<u32>>,
    players: Vec<Player>,
    units: Vec<Unit>,
    attacks: Vec<Attack>,
    pub rng: Pcg32,
    next_unit: u32,
    next_attack: u64,
    land_tiles: u32,
    spawn_deadline: u64,
    winner: Option<PlayerId>,
    #[serde(skip)]
    eliminated_this_tick: Vec<PlayerId>,
    pub human: PlayerId,
}

impl Game {
    pub fn new(
        map: Map,
        human_name: String,
        nations: u32,
        bots: u32,
        rules: Rules,
        seed: u64,
    ) -> Self {
        // Geçilmez kayalar sahiplenilemez.
        let mut owned_land = 0;
        for i in 0..map.len() as u32 {
            if map.is_land(i) && !map.is_impassable(i) {
                owned_land += 1;
            }
        }
        let mut game = Self {
            owner: vec![NO_PLAYER; map.len()],
            borders: Vec::new(),
            map,
            rules: rules.clone(),
            tick: 0,
            phase: GamePhase::Spawn,
            players: Vec::new(),
            units: Vec::new(),
            attacks: Vec::new(),
            rng: Pcg32::new(seed),
            next_unit: 1,
            next_attack: 1,
            land_tiles: owned_land,
            spawn_deadline: rules.spawn_ticks(),
            winner: None,
            eliminated_this_tick: Vec::new(),
            human: 0,
        };
        let human = game.add_player(PlayerKind::Human, human_name);
        game.human = human;
        for i in 0..nations {
            let name = NATION_NAMES[(i as usize) % NATION_NAMES.len()].to_string();
            game.add_player(PlayerKind::Nation, name);
        }
        for i in 0..bots {
            game.add_player(PlayerKind::Bot, format!("Kabile {}", i + 1));
        }
        game
    }

    fn add_player(&mut self, kind: PlayerKind, name: String) -> PlayerId {
        let id = self.players.len() as PlayerId;
        let color = PLAYER_COLORS[id as usize % PLAYER_COLORS.len()];
        self.players.push(Player::new(id, kind, name, color));
        self.borders.push(HashSet::new());
        id
    }

    pub fn player(&self, id: PlayerId) -> Option<&Player> {
        self.players.get(id as usize)
    }

    pub fn player_mut(&mut self, id: PlayerId) -> Option<&mut Player> {
        self.players.get_mut(id as usize)
    }

    pub fn players(&self) -> &[Player] {
        &self.players
    }

    pub fn human(&self) -> &Player {
        &self.players[self.human as usize]
    }

    pub fn units(&self) -> &[Unit] {
        &self.units
    }

    pub fn attacks(&self) -> &[Attack] {
        &self.attacks
    }

    pub fn winner(&self) -> Option<PlayerId> {
        self.winner
    }

    pub fn land_tiles(&self) -> u32 {
        self.land_tiles
    }

    pub fn owned_tiles(&self) -> u32 {
        self.owner.iter().filter(|&&o| o != NO_PLAYER).count() as u32
    }

    pub fn owner_at(&self, tile: u32) -> Option<PlayerId> {
        let o = self.owner[tile as usize];
        (o != NO_PLAYER).then_some(o)
    }

    pub fn owner_raw(&self, tile: u32) -> PlayerId {
        self.owner[tile as usize]
    }

    pub fn owner_list(&self) -> &[PlayerId] {
        &self.owner
    }

    pub fn is_owned_by(&self, tile: u32, player: PlayerId) -> bool {
        self.owner[tile as usize] == player
    }

    pub fn stats(&self) -> GameStats {
        let mut owned = 0u32;
        for &o in &self.owner {
            if o != NO_PLAYER {
                owned += 1;
            }
        }
        GameStats {
            land_tiles: self.land_tiles,
            owned_tiles: owned,
            human_tiles: self.players[self.human as usize].tiles,
            living_players: self.players.iter().filter(|p| p.alive).count() as u32,
            attacks: self.attacks.len() as u32,
        }
    }

    pub fn views(&self) -> Vec<PlayerView> {
        self.players
            .iter()
            .map(|p| PlayerView {
                id: p.id,
                kind: p.kind,
                name: p.name.clone(),
                color: p.color,
                troops: p.troops,
                gold: p.gold,
                tiles: p.tiles,
                alive: p.alive,
            })
            .collect()
    }

    pub fn border_tiles_of(&self, player: PlayerId) -> impl Iterator<Item = u32> + '_ {
        self.borders[player as usize].iter().copied()
    }

    pub fn tiles_of(&self, player: PlayerId) -> impl Iterator<Item = u32> + '_ {
        self.owner
            .iter()
            .enumerate()
            .filter(move |&(_, o)| *o == player)
            .map(|(i, _)| i as u32)
    }

    pub fn has_unit_at(&self, tile: u32) -> bool {
        self.units.iter().any(|u| u.tile == tile)
    }

    pub fn unit_at(&self, tile: u32) -> Option<&Unit> {
        self.units.iter().find(|u| u.tile == tile)
    }

    pub fn city_count(&self, player: PlayerId) -> u32 {
        self.units
            .iter()
            .filter(|u| u.owner == player && u.kind == UnitKind::City && !u.is_under_construction())
            .count() as u32
    }

    pub fn defense_post_count(&self, player: PlayerId) -> u32 {
        self.units
            .iter()
            .filter(|u| u.owner == player && u.kind == UnitKind::DefensePost)
            .count() as u32
    }

    pub fn max_troops(&self, player: PlayerId) -> f64 {
        let Some(p) = self.player(player) else {
            return 0.0;
        };
        let mut cap = self.rules.troop_cap(p.tiles, p.kind);
        if p.kind == PlayerKind::Human {
            cap += self.city_count(player) as f64 * self.rules.city_troop_cap;
        }
        cap
    }

    /// Doğma evresinde insan oyuncuyu verilen kareye yerleştirir ve oyunu başlatır.
    pub fn spawn_human(&mut self, tile: u32) -> Result<(), ActionError> {
        if self.phase != GamePhase::Spawn {
            return Err(ActionError::NotSpawnPhase);
        }
        if !self.map.is_land(tile) || self.map.is_impassable(tile) {
            return Err(ActionError::InvalidTile);
        }
        if self.owner_at(tile).is_some() {
            return Err(ActionError::Occupied);
        }
        self.place_player(self.human, tile);
        // Kalan yapay zekâları hemen yerleştir.
        let rest: Vec<PlayerId> = self
            .players
            .iter()
            .map(|p| p.id)
            .filter(|&id| id != self.human)
            .collect();
        for id in rest {
            self.spawn_ai(id);
        }
        self.phase = GamePhase::Playing;
        self.tick = self.tick.max(1);
        Ok(())
    }

    fn spawn_ai(&mut self, player: PlayerId) {
        let mut best: Option<(u32, u32)> = None;
        for _ in 0..250 {
            let tile = self.random_land_tile();
            if !self.map.is_land(tile)
                || self.map.is_impassable(tile)
                || self.owner_at(tile).is_some()
            {
                continue;
            }
            let mut min_dist = u32::MAX;
            for p in &self.players {
                if let Some(s) = p.spawn_tile {
                    let d = self.map_distance(tile, s);
                    min_dist = min_dist.min(d);
                }
            }
            // Kalabalık haritalarda mesafe eşiği düşürülür.
            let wanted = if self.players.len() > 20 { 25 } else { 60 };
            if min_dist >= wanted {
                best = Some((tile, min_dist));
                break;
            }
            if best.is_none_or(|(_, d)| min_dist > d) {
                best = Some((tile, min_dist));
            }
        }
        if let Some((tile, _)) = best {
            self.place_player(player, tile);
        }
    }

    pub fn random_land_tile(&mut self) -> u32 {
        for _ in 0..10_000 {
            let t = self.rng.below(self.map.len() as u32);
            if self.map.is_land(t) && !self.map.is_impassable(t) {
                return t;
            }
        }
        0
    }

    fn map_distance(&self, a: u32, b: u32) -> u32 {
        self.map.x(a).abs_diff(self.map.x(b)) + self.map.y(a).abs_diff(self.map.y(b))
    }

    fn place_player(&mut self, player: PlayerId, center: u32) {
        let radius = 10i32;
        let mut tiles = Vec::new();
        let cx = self.map.x(center) as i32;
        let cy = self.map.y(center) as i32;
        for dy in -radius..=radius {
            for dx in -radius..=radius {
                if dx.abs() + dy.abs() > radius {
                    continue;
                }
                let x = cx + dx;
                let y = cy + dy;
                if x < 0 || y < 0 || x >= self.map.width() as i32 || y >= self.map.height() as i32 {
                    continue;
                }
                let t = self.map.idx(x as u32, y as u32);
                if self.map.is_land(t) && !self.map.is_impassable(t) {
                    tiles.push(t);
                }
            }
        }
        if tiles.is_empty() {
            tiles.push(center);
        }
        let kind = self.players[player as usize].kind;
        let troops = match kind {
            PlayerKind::Human => self.rules.starting_troops,
            PlayerKind::Bot => 10_000.0,
            PlayerKind::Nation => self.rules.difficulty.nation_start_troops(),
        };
        {
            let p = &mut self.players[player as usize];
            p.spawned = true;
            p.spawn_tile = Some(center);
            p.troops = troops;
            p.gold = 0.0;
            p.immunity_until = self.tick + self.rules.spawn_immunity_ticks();
        }
        for t in tiles {
            self.set_owner(t, player);
        }
        self.players[player as usize].spawn_tile = Some(center);
    }

    /// Simülasyonu bir adım ilerletir. Görünüm katmanı saniyede `tick_hz` kez çağırır.
    pub fn tick(&mut self) -> TickReport {
        let mut report = TickReport::default();
        if self.phase == GamePhase::Over {
            return report;
        }
        self.tick += 1;
        self.eliminated_this_tick.clear();

        if self.phase == GamePhase::Spawn {
            if self.tick.is_multiple_of(3) {
                let next = self
                    .players
                    .iter()
                    .find(|p| !p.spawned && p.kind != PlayerKind::Human)
                    .map(|p| p.id);
                if let Some(id) = next {
                    self.spawn_ai(id);
                }
            }
            if self.tick >= self.spawn_deadline {
                let mut tile = self.random_land_tile();
                for _ in 0..500 {
                    if self.map.is_land(tile) && self.owner_at(tile).is_none() {
                        break;
                    }
                    tile = self.random_land_tile();
                }
                let _ = self.spawn_human(tile);
            }
            return report;
        }

        // Ordu ve altın.
        for i in 0..self.players.len() {
            if !self.players[i].alive || !self.players[i].spawned {
                continue;
            }
            let id = self.players[i].id;
            let kind = self.players[i].kind;
            let troops = self.players[i].troops;
            let cap = self.max_troops(id);
            let growth = (10.0 + troops.powf(0.73) / 4.0).max(0.0) * (1.0 - troops / cap).max(0.0);
            let scale = match kind {
                PlayerKind::Bot => 0.5,
                PlayerKind::Nation => self.rules.difficulty.nation_growth_scale(),
                PlayerKind::Human => 1.0,
            };
            let income = match kind {
                PlayerKind::Bot => self.rules.bot_gold_per_tick,
                _ => self.rules.human_gold_per_tick,
            };
            let p = &mut self.players[i];
            p.troops = (p.troops + growth * scale).min(cap);
            p.gold = (p.gold + income).min(self.rules.max_gold);
        }

        // İnşaatlar.
        for u in &mut self.units {
            if u.build_left > 0 {
                u.build_left -= 1;
            }
        }

        // Saldırılar.
        let mut attacks = std::mem::take(&mut self.attacks);
        let mut i = 0;
        while i < attacks.len() {
            let alive = attacks[i].step(&mut *self);
            if alive {
                i += 1;
            } else {
                let a = attacks.remove(i);
                if let Some(target) = a.target
                    && let Some(p) = self.player(target)
                    && p.tiles == 0
                    && p.alive
                {
                    self.eliminate(target);
                }
            }
        }
        self.attacks = attacks;

        // Yapay zekâ sırası dışarıdan (pbattle-ai) sürülür.
        report.eliminated = self.eliminated_this_tick.first().copied();
        self.check_win(&mut report);
        report
    }

    fn eliminate(&mut self, player: PlayerId) {
        if self.player(player).is_none_or(|p| !p.alive) {
            return;
        }
        {
            let p = &mut self.players[player as usize];
            p.alive = false;
            p.troops = 0.0;
        }
        self.eliminated_this_tick.push(player);
        self.units.retain(|u| u.owner != player);
        self.attacks.retain(|a| a.attacker != player);
        for p in &mut self.players {
            if p.id != player {
                p.kills = p.kills.saturating_add(1);
            }
        }
    }

    fn check_win(&mut self, report: &mut TickReport) {
        if self.phase == GamePhase::Over {
            return;
        }
        let threshold = self.land_tiles as f64 * self.rules.win_land_ratio;
        if let Some(id) = self
            .players
            .iter()
            .find(|p| p.alive && p.tiles as f64 >= threshold)
            .map(|p| p.id)
        {
            self.winner = Some(id);
            self.phase = GamePhase::Over;
            report.winner = Some(id);
            return;
        }
        let living: Vec<PlayerId> = self
            .players
            .iter()
            .filter(|p| p.alive && p.spawned)
            .map(|p| p.id)
            .collect();
        if living.len() == 1 && self.players.len() > 1 {
            self.winner = Some(living[0]);
            self.phase = GamePhase::Over;
            report.winner = Some(living[0]);
        }
    }

    /// Sahipliği değiştirir; karedeki yapıyı devralır veya yıkar.
    pub fn conquer(&mut self, tile: u32, new_owner: PlayerId) {
        let old = self.owner[tile as usize];
        if old == new_owner {
            return;
        }
        self.set_owner(tile, new_owner);

        if old != NO_PLAYER {
            let mut captured: Vec<usize> = Vec::new();
            for (i, u) in self.units.iter().enumerate() {
                if u.tile == tile && u.owner == old {
                    captured.push(i);
                }
            }
            for i in captured.into_iter().rev() {
                let under = self.units[i].is_under_construction();
                let is_city = self.units[i].kind == UnitKind::City;
                let id = self.units[i].id;
                if under {
                    self.units.retain(|x| x.id != id);
                    self.players[old as usize].units.retain(|&x| x != id);
                    if is_city {
                        let p = &mut self.players[old as usize];
                        p.built_cities = p.built_cities.saturating_sub(1);
                    }
                } else {
                    self.units[i].owner = new_owner;
                    self.players[old as usize].units.retain(|&x| x != id);
                    self.players[new_owner as usize].units.push(id);
                }
            }
            if self.players[old as usize].tiles == 0 {
                self.eliminate(old);
            }
        }
    }

    fn set_owner(&mut self, tile: u32, new_owner: PlayerId) {
        let old = self.owner[tile as usize];
        if old == new_owner {
            return;
        }
        if old != NO_PLAYER {
            let p = &mut self.players[old as usize];
            p.tiles = p.tiles.saturating_sub(1);
        }
        self.owner[tile as usize] = new_owner;
        if new_owner != NO_PLAYER {
            self.players[new_owner as usize].tiles += 1;
        }
        let affected = [old, new_owner];
        for p in affected {
            if p != NO_PLAYER {
                self.refresh_border_around(p, tile);
            }
        }
    }

    fn refresh_border_around(&mut self, p: PlayerId, tile: u32) {
        let mut buf = [0u32; 4];
        let mut consider = [0u32; 5];
        consider[0] = tile;
        let n = self.map.neighbors4(tile, &mut buf);
        consider[1..=n].copy_from_slice(&buf[..n]);
        for &t in &consider[..=n] {
            if !self.map.is_land(t) || self.map.is_impassable(t) {
                self.borders[p as usize].remove(&t);
                continue;
            }
            if self.owner_at(t) != Some(p) {
                self.borders[p as usize].remove(&t);
                continue;
            }
            let mut nb_buf = [0u32; 4];
            let m = self.map.neighbors4(t, &mut nb_buf);
            let edge = nb_buf[..m].iter().any(|&nb| {
                self.map.is_land(nb) && !self.map.is_impassable(nb) && self.owner_at(nb) != Some(p)
            });
            if edge {
                self.borders[p as usize].insert(t);
            } else {
                self.borders[p as usize].remove(&t);
            }
        }
    }

    /// Saldırı başlatır. `ratio` gönderilen ordunun oranıdır.
    pub fn attack_with_ratio(
        &mut self,
        attacker: PlayerId,
        target: Option<PlayerId>,
        source: Option<u32>,
        ratio: f64,
    ) -> Result<(), ActionError> {
        if self.phase != GamePhase::Playing {
            return Err(ActionError::NotPlaying);
        }
        let (troops, kind) = {
            let p = self.player(attacker).ok_or(ActionError::Dead)?;
            if !p.alive {
                return Err(ActionError::Dead);
            }
            (p.troops, p.kind)
        };
        if let Some(t) = target {
            let p = self.player(t).ok_or(ActionError::InvalidTarget)?;
            if !p.alive || t == attacker {
                return Err(ActionError::InvalidTarget);
            }
            if p.is_immune(self.tick) {
                return Err(ActionError::InvalidTarget);
            }
        }
        let ratio = ratio.clamp(0.01, 1.0);
        let send = troops * ratio;
        if send < 100.0 {
            return Err(ActionError::NotEnoughTroops);
        }
        if let Some(src) = source
            && self.owner_at(src) != Some(attacker)
        {
            return Err(ActionError::InvalidTile);
        }
        self.players[attacker as usize].troops -= send;
        self.players[attacker as usize].last_attack_tick = self.tick;
        let mut a = Attack::new(self.next_attack, attacker, target, send);
        self.next_attack += 1;
        a.seed(&mut *self, source);
        if a.border.is_empty() {
            self.players[attacker as usize].troops += send;
            return Err(ActionError::InvalidTarget);
        }
        let _ = kind;
        self.attacks.push(a);
        Ok(())
    }

    pub fn attack(
        &mut self,
        attacker: PlayerId,
        target: Option<PlayerId>,
    ) -> Result<(), ActionError> {
        let ratio = if self
            .player(attacker)
            .is_some_and(|p| p.kind == PlayerKind::Human)
        {
            self.rules.human_attack_ratio
        } else {
            self.rules.bot_attack_ratio
        };
        self.attack_with_ratio(attacker, target, None, ratio)
    }

    pub fn build_at(
        &mut self,
        player: PlayerId,
        what: Buildable,
        tile: u32,
    ) -> Result<(), ActionError> {
        if self.phase != GamePhase::Playing {
            return Err(ActionError::NotPlaying);
        }
        let (gold, cities, posts, kind) = {
            let p = self.player(player).ok_or(ActionError::Dead)?;
            if !p.alive {
                return Err(ActionError::Dead);
            }
            (p.gold, p.built_cities, p.built_defense_posts, p.kind)
        };
        if self.owner_at(tile) != Some(player) || self.map.is_impassable(tile) {
            return Err(ActionError::Occupied);
        }
        if self.has_unit_at(tile) {
            return Err(ActionError::Occupied);
        }
        let limit = match what {
            Buildable::City => self.rules.max_cities,
            Buildable::DefensePost => self.rules.max_defense_posts,
        };
        let used = match what {
            Buildable::City => cities,
            Buildable::DefensePost => posts,
        };
        if used >= limit {
            return Err(ActionError::LimitReached);
        }
        let cost = what.gold_cost(used);
        if gold < cost {
            return Err(ActionError::NotEnoughGold);
        }
        let min2 = (self.rules.structure_min_dist * self.rules.structure_min_dist) as i64;
        let x = self.map.x(tile) as i64;
        let y = self.map.y(tile) as i64;
        for u in &self.units {
            let dx = self.map.x(u.tile) as i64 - x;
            let dy = self.map.y(u.tile) as i64 - y;
            if dx * dx + dy * dy < min2 {
                return Err(ActionError::TooClose);
            }
        }
        let p = &mut self.players[player as usize];
        p.gold -= cost;
        match what {
            Buildable::City => p.built_cities += 1,
            Buildable::DefensePost => p.built_defense_posts += 1,
        }
        let u = Unit {
            id: self.next_unit,
            kind: what.unit_kind(),
            owner: player,
            tile,
            build_left: what.build_ticks(&self.rules),
            level: 1,
        };
        self.next_unit += 1;
        let id = u.id;
        self.units.push(u);
        self.players[player as usize].units.push(id);
        let _ = kind;
        Ok(())
    }

    /// Yapay zekâ için uygun bir inşaat karesi seçer.
    pub fn auto_build_tile(&mut self, player: PlayerId, what: Buildable) -> Option<u32> {
        let min2 = (self.rules.structure_min_dist * self.rules.structure_min_dist) as i64;
        let mut candidates: Vec<u32> = self.tiles_of(player).collect();
        self.rng.shuffle(&mut candidates);
        candidates.truncate(400);
        for t in candidates {
            if self.has_unit_at(t) || self.map.is_impassable(t) {
                continue;
            }
            let x = self.map.x(t) as i64;
            let y = self.map.y(t) as i64;
            let ok = self.units.iter().all(|u| {
                let dx = self.map.x(u.tile) as i64 - x;
                let dy = self.map.y(u.tile) as i64 - y;
                dx * dx + dy * dy >= min2
            });
            if !ok {
                continue;
            }
            // Şehirler iç bölgede, savunma noktaları sınırda olsun.
            match what {
                Buildable::City => {
                    if !self.borders[player as usize].contains(&t) {
                        return Some(t);
                    }
                }
                Buildable::DefensePost => {
                    if self.borders[player as usize].contains(&t) {
                        return Some(t);
                    }
                }
            }
        }
        None
    }

    pub fn active_defense_post_near(&self, tile: u32, player: PlayerId) -> bool {
        let r2 = (self.rules.defense_post_range * self.rules.defense_post_range) as i64;
        let x = self.map.x(tile) as i64;
        let y = self.map.y(tile) as i64;
        self.units.iter().any(|u| {
            u.owner == player && u.kind == UnitKind::DefensePost && !u.is_under_construction() && {
                let dx = self.map.x(u.tile) as i64 - x;
                let dy = self.map.y(u.tile) as i64 - y;
                dx * dx + dy * dy <= r2
            }
        })
    }

    /// OpenFront'un saldırı kayıp formülü (bkz. docs/MECHANICS.md).
    pub(crate) fn attack_logic(
        &mut self,
        a: &Attack,
        tile: u32,
        border_size: f64,
    ) -> (f64, f64, f64) {
        const BASE: f64 = 0.463;
        const DENSITY: f64 = 0.0039;
        const CHEAPEST: f64 = 0.6;
        const SPEED_DIV: f64 = 8.55;
        const MIDPOINT: f64 = 300_000.0;

        let (mag0, tile_cost0) = match self.map.terrain(tile) {
            Terrain::Plains => (80.0, 16.5),
            Terrain::Highland => (100.0, 20.0),
            Terrain::Mountain => (120.0, 25.0),
            _ => (80.0, 16.5),
        };
        let mut mag = mag0;
        let mut tile_cost = tile_cost0;

        let defender = a.target;
        if let Some(d) = defender
            && self.active_defense_post_near(tile, d)
        {
            mag *= self.rules.defense_post_defense_bonus;
            tile_cost *= self.rules.defense_post_speed_bonus;
        }

        let atk_tiles = self.players[a.attacker as usize].tiles;
        let atk_kind = self.players[a.attacker as usize].kind;

        if defender.is_none() {
            let budget = border_size * 2.0;
            let loss = mag
                / if atk_kind == PlayerKind::Bot {
                    10.0
                } else {
                    5.0
                };
            let frac = ((2000.0 * tile_cost) / a.troops.max(1.0)).clamp(5.0, 100.0) / budget;
            return (loss, 0.0, frac);
        }

        let d = defender.unwrap();
        let def_troops = self.players[d as usize].troops;
        let def_tiles = self.players[d as usize].tiles.max(1);

        if (atk_kind == PlayerKind::Human || atk_kind == PlayerKind::Nation)
            && self.players[d as usize].kind == PlayerKind::Bot
        {
            mag *= 0.7;
        }

        let large = |tiles: f64, depth: f64| 1.0 - depth * sigmoid(tiles.ln(), 2.5, MIDPOINT.ln());
        let large_atk = large(atk_tiles as f64, 0.7);
        let large_def = large(self.players[d as usize].tiles as f64, 0.3);

        let def_loss = def_troops / def_tiles as f64;
        let ratio = def_troops / a.troops.max(1.0);
        let atk_loss =
            mag * ratio.clamp(CHEAPEST, 2.0) * (BASE * large_atk * large_def + DENSITY * def_loss);

        let speed_cost = ratio.clamp(0.82, 7.5).min(50.0) / SPEED_DIV;
        let large_atk_speed = large(atk_tiles as f64, 0.73);
        let frac = speed_cost * tile_cost * large_atk_speed * large_def / border_size;
        (atk_loss, def_loss, frac)
    }

    /// Yapay zekâ için: sınır komşusu tarafsız kareler.
    pub fn neutral_frontier(&self, player: PlayerId, limit: usize) -> Vec<u32> {
        let mut buf = [0u32; 4];
        let mut out = Vec::new();
        for tile in self.border_tiles_of(player) {
            let n = self.map.neighbors4(tile, &mut buf);
            for &nb in &buf[..n] {
                if self.map.is_land(nb)
                    && !self.map.is_impassable(nb)
                    && self.owner_at(nb).is_none()
                {
                    out.push(nb);
                    if out.len() >= limit {
                        return out;
                    }
                }
            }
        }
        out
    }

    /// Yapay zekâ için: sınırdaki düşman oyuncular ve temas kareleri.
    pub fn enemy_contacts(&self, player: PlayerId) -> Vec<(PlayerId, u32)> {
        let mut buf = [0u32; 4];
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        for tile in self.border_tiles_of(player) {
            let n = self.map.neighbors4(tile, &mut buf);
            for &nb in &buf[..n] {
                if let Some(o) = self.owner_at(nb)
                    && o != player
                    && seen.insert((o, nb >> 4))
                {
                    out.push((o, nb));
                }
            }
        }
        out
    }
}

fn sigmoid(x: f64, steepness: f64, midpoint: f64) -> f64 {
    1.0 / (1.0 + (-steepness * (x - midpoint)).exp())
}

/// Oyunu tohumdan kurar: harita üretimi + oyuncular.
pub fn new_game(
    seed: u64,
    human_name: String,
    nations: u32,
    bots: u32,
    size: (u32, u32),
    rules: Rules,
) -> Game {
    let map = Map::generate(seed ^ 0x5eed, size.0, size.1, 0.42).expect("harita üretilemedi");
    Game::new(map, human_name, nations, bots, rules, seed)
}
