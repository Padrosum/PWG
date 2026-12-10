//! Stratejik silahlar: füze silosu, atom ve hidrojen bombası, MIRV, SAM
//! rampası ve radyoaktif serpinti (fallout).
//!
//! OpenFront'un nükleer kuralları temel alındı; yarıçaplar ve fiyatlar
//! Pbattle'ın daha küçük haritalarına ve altın ekonomisine göre ölçeklendi
//! (bkz. `docs/MECHANICS.md`, "Stratejik silahlar").

use std::collections::BTreeMap;

use crate::diplomacy::DiploEvent;
use crate::game::{ActionError, Game, GamePhase};
use crate::unit::UnitKind;
use crate::{NO_PLAYER, PlayerId};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum NukeKind {
    Atom,
    Hydrogen,
    /// Çok başlıklı füze: yolun yarısında hedef ülkenin üstüne başlıklar saçar.
    Mirv,
    /// MIRV başlığı: küçük, durdurulamaz.
    Warhead,
}

impl NukeKind {
    pub const LAUNCHABLE: [NukeKind; 3] = [NukeKind::Atom, NukeKind::Hydrogen, NukeKind::Mirv];

    pub fn name(self) -> &'static str {
        match self {
            Self::Atom => "Atom bombası",
            Self::Hydrogen => "Hidrojen bombası",
            Self::Mirv => "MIRV",
            Self::Warhead => "MIRV başlığı",
        }
    }

    pub fn cost(self) -> f64 {
        match self {
            Self::Atom => 500_000.0,
            Self::Hydrogen => 2_500_000.0,
            Self::Mirv => 10_000_000.0,
            Self::Warhead => 0.0,
        }
    }

    /// İç yarıçap (her şey silinir) ve dış yarıçap (azalan olasılık).
    pub fn radii(self) -> (f32, f32) {
        match self {
            Self::Atom => (8.0, 18.0),
            Self::Hydrogen => (24.0, 42.0),
            Self::Mirv => (0.0, 0.0),
            Self::Warhead => (3.0, 7.0),
        }
    }

    /// SAM rampası vurabilir mi.
    pub fn interceptable(self) -> bool {
        matches!(self, Self::Atom | Self::Hydrogen)
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Nuke {
    pub id: u32,
    pub owner: PlayerId,
    pub kind: NukeKind,
    /// Kalkış noktası (dünya koordinatı).
    pub from: (f32, f32),
    pub target: u32,
    pub target_owner: Option<PlayerId>,
    pub launched: u64,
    /// Uçuş süresi (tick).
    pub eta: u32,
}

impl Nuke {
    /// 0 kalkış, 1 varış.
    pub fn progress(&self, tick: u64) -> f32 {
        (tick.saturating_sub(self.launched) as f32 / self.eta.max(1) as f32).clamp(0.0, 1.0)
    }

    /// Yerdeki izdüşüm ve yay yüksekliği (kare cinsinden; çizim için).
    pub fn position(&self, map_width: u32, tick: u64) -> (f32, f32, f32) {
        let t = self.progress(tick);
        let (tx, ty) = (
            (self.target % map_width) as f32 + 0.5,
            (self.target / map_width) as f32 + 0.5,
        );
        let x = self.from.0 + (tx - self.from.0) * t;
        let y = self.from.1 + (ty - self.from.1) * t;
        let dist = ((tx - self.from.0).powi(2) + (ty - self.from.1).powi(2)).sqrt();
        let alt = 4.0 * t * (1.0 - t) * (dist * 0.3).max(6.0);
        (x, y, alt)
    }

    pub fn target_xy(&self, map_width: u32) -> (f32, f32) {
        (
            (self.target % map_width) as f32 + 0.5,
            (self.target / map_width) as f32 + 0.5,
        )
    }
}

/// Serpinti: karenin serpintisinin bittiği tick.
pub type Fallout = BTreeMap<u32, u64>;

impl Game {
    pub fn nukes(&self) -> &[Nuke] {
        &self.nukes
    }

    /// Karedeki serpintinin kalan oranı (0 yok, 1 taze).
    pub fn fallout_level(&self, tile: u32) -> f32 {
        match self.fallout.get(&tile) {
            Some(&until) if until > self.tick => {
                ((until - self.tick) as f32 / self.rules.fallout_ticks.max(1) as f32).min(1.0)
            }
            _ => 0.0,
        }
    }

    /// Bütün haritanın serpinti düzeyi (0-255), çizim dokusu için.
    pub fn fallout_bytes(&self) -> Vec<u8> {
        let mut out = vec![0u8; self.map.len()];
        for &t in self.fallout.keys() {
            out[t as usize] = (self.fallout_level(t) * 255.0) as u8;
        }
        out
    }

    pub fn has_fallout(&self) -> bool {
        !self.fallout.is_empty()
    }

    /// Serpintili karede saldırı çarpanları (kayıp, süre).
    pub fn fallout_modifiers(&self, tile: u32) -> (f64, f64) {
        let f = self.fallout_level(tile) as f64;
        if f <= 0.0 {
            return (1.0, 1.0);
        }
        (
            1.0 + (self.rules.fallout_loss_mult - 1.0) * f,
            1.0 + (self.rules.fallout_speed_mult - 1.0) * f,
        )
    }

    /// Fırlatmaya hazır (tamamlanmış, dolmuş) siloların sayısı.
    pub fn ready_silos(&self, player: PlayerId) -> u32 {
        self.units()
            .iter()
            .filter(|u| {
                u.owner == player
                    && u.kind == UnitKind::MissileSilo
                    && !u.is_under_construction()
                    && u.cooldown == 0
            })
            .count() as u32
    }

    pub fn unit_count(&self, player: PlayerId, kind: UnitKind) -> u32 {
        self.units()
            .iter()
            .filter(|u| u.owner == player && u.kind == kind && !u.is_under_construction())
            .count() as u32
    }

    /// Hedefe en yakın hazır silo (fırlatma noktası).
    fn pick_silo(&self, player: PlayerId, target: u32) -> Option<usize> {
        let (tx, ty) = (self.map.x(target) as i64, self.map.y(target) as i64);
        self.units()
            .iter()
            .enumerate()
            .filter(|(_, u)| {
                u.owner == player
                    && u.kind == UnitKind::MissileSilo
                    && !u.is_under_construction()
                    && u.cooldown == 0
            })
            .min_by_key(|(_, u)| {
                let dx = self.map.x(u.tile) as i64 - tx;
                let dy = self.map.y(u.tile) as i64 - ty;
                (dx * dx + dy * dy, u.id)
            })
            .map(|(i, _)| i)
    }

    /// Nükleer silah fırlatır. Müttefike ve doğma korumasındakine atılamaz.
    pub fn launch_nuke(
        &mut self,
        player: PlayerId,
        kind: NukeKind,
        target: u32,
    ) -> Result<u32, ActionError> {
        if self.phase != GamePhase::Playing {
            return Err(ActionError::NotPlaying);
        }
        if !self.rules.nukes {
            return Err(ActionError::NukesOff);
        }
        if kind == NukeKind::Warhead || target as usize >= self.map.len() {
            return Err(ActionError::InvalidTarget);
        }
        let gold = match self.player(player) {
            Some(p) if p.alive => p.gold,
            _ => return Err(ActionError::Dead),
        };
        let target_owner = self.owner_at(target);
        if let Some(t) = target_owner {
            if t == player {
                return Err(ActionError::InvalidTarget);
            }
            if self.allied(player, t) {
                return Err(ActionError::Allied);
            }
            if self.player(t).is_some_and(|p| p.is_immune(self.tick)) {
                return Err(ActionError::Immune);
            }
        }
        if kind == NukeKind::Mirv && target_owner.is_none() {
            return Err(ActionError::InvalidTarget);
        }
        let silo = self.pick_silo(player, target).ok_or(ActionError::NoSilo)?;
        if gold < kind.cost() {
            return Err(ActionError::NotEnoughGold);
        }
        let cooldown = self.rules.silo_cooldown_ticks;
        let silo_tile = {
            let u = &mut self.units_mut()[silo];
            u.cooldown = cooldown;
            u.tile
        };
        self.player_mut(player).unwrap().gold -= kind.cost();
        let from = (
            self.map.x(silo_tile) as f32 + 0.5,
            self.map.y(silo_tile) as f32 + 0.5,
        );
        let id = self.push_nuke(player, kind, from, target, target_owner, None);
        // Nükleer tabu: hedef çok, herkes biraz kızar.
        if let Some(t) = target_owner {
            self.diplo.shift(t, player, -60.0);
        }
        for p in 0..self.players().len() as PlayerId {
            if p != player && Some(p) != target_owner && !self.allied(p, player) {
                self.diplo.shift(p, player, -12.0);
            }
        }
        self.diplo.push(DiploEvent::NukeLaunched {
            owner: player,
            kind,
            target,
            target_owner,
        });
        Ok(id)
    }

    fn push_nuke(
        &mut self,
        owner: PlayerId,
        kind: NukeKind,
        from: (f32, f32),
        target: u32,
        target_owner: Option<PlayerId>,
        eta: Option<u32>,
    ) -> u32 {
        let (tx, ty) = (
            self.map.x(target) as f32 + 0.5,
            self.map.y(target) as f32 + 0.5,
        );
        let dist = ((tx - from.0).powi(2) + (ty - from.1).powi(2)).sqrt();
        let eta = eta.unwrap_or(((dist / self.rules.nuke_speed).ceil() as u32).max(30));
        self.next_nuke += 1;
        let id = self.next_nuke;
        self.nukes.push(Nuke {
            id,
            owner,
            kind,
            from,
            target,
            target_owner,
            launched: self.tick,
            eta,
        });
        id
    }

    /// Her tick: silo/SAM dolumu, SAM önlemesi, MIRV bölünmesi, varış,
    /// serpinti temizliği.
    pub(crate) fn step_nuclear(&mut self) {
        for u in self.units_mut() {
            u.cooldown = u.cooldown.saturating_sub(1);
        }
        if self.tick.is_multiple_of(50) && !self.fallout.is_empty() {
            let tick = self.tick;
            self.fallout.retain(|_, &mut until| until > tick);
        }
        if self.nukes.is_empty() {
            return;
        }
        let tick = self.tick;
        let w = self.map.width();
        let mut nukes = std::mem::take(&mut self.nukes);
        let mut spawned: Vec<Nuke> = Vec::new();
        let mut i = 0;
        while i < nukes.len() {
            let n = nukes[i].clone();
            let t = n.progress(tick);
            // SAM: iniş evresinde, hedefi menzilinde olan ilk hazır rampa vurur.
            if n.kind.interceptable() && t >= 0.5 && self.try_intercept(&n) {
                nukes.remove(i);
                continue;
            }
            if n.kind == NukeKind::Mirv && t >= 0.5 {
                let (x, y, _) = n.position(w, tick);
                let rest = n.eta - (tick - n.launched) as u32;
                spawned.extend(self.split_mirv(&n, (x, y), rest));
                nukes.remove(i);
                continue;
            }
            if t >= 1.0 {
                nukes.remove(i);
                self.detonate(&n);
                continue;
            }
            i += 1;
        }
        // Patlamalar sırasında eklenenler (yok) ile bölünen başlıklar.
        nukes.append(&mut self.nukes);
        nukes.extend(spawned);
        self.nukes = nukes;
    }

    fn try_intercept(&mut self, n: &Nuke) -> bool {
        let range2 = self.rules.sam_range * self.rules.sam_range;
        let (tx, ty) = n.target_xy(self.map.width());
        let mut best: Option<(f32, usize)> = None;
        for (i, u) in self.units().iter().enumerate() {
            if u.kind != UnitKind::SamLauncher || u.is_under_construction() || u.cooldown > 0 {
                continue;
            }
            if u.owner == n.owner || self.allied(u.owner, n.owner) {
                continue;
            }
            let dx = self.map.x(u.tile) as f32 + 0.5 - tx;
            let dy = self.map.y(u.tile) as f32 + 0.5 - ty;
            let d2 = dx * dx + dy * dy;
            if d2 <= range2 && best.is_none_or(|(b, _)| d2 < b) {
                best = Some((d2, i));
            }
        }
        let Some((_, i)) = best else { return false };
        let cooldown = self.rules.sam_cooldown_ticks;
        let (sam_owner, sam_tile) = {
            let u = &mut self.units_mut()[i];
            u.cooldown = cooldown;
            (u.owner, u.tile)
        };
        self.diplo.push(DiploEvent::NukeIntercepted {
            owner: n.owner,
            by: sam_owner,
            kind: n.kind,
            at: sam_tile,
        });
        true
    }

    /// MIRV'i hedef ülkenin üstüne başlıklara böler.
    fn split_mirv(&mut self, n: &Nuke, at: (f32, f32), rest: u32) -> Vec<Nuke> {
        let Some(victim) = n.target_owner else {
            return Vec::new();
        };
        let (cx, cy) = (self.map.x(n.target) as i64, self.map.y(n.target) as i64);
        let r = self.rules.mirv_spread as i64;
        // Yalnız patlama çemberini çevreleyen kutu taranır (bütün harita değil).
        let (w, h) = (self.map.width() as i64, self.map.height() as i64);
        let mut tiles: Vec<u32> = Vec::new();
        for y in (cy - r).max(0)..=(cy + r).min(h - 1) {
            for x in (cx - r).max(0)..=(cx + r).min(w - 1) {
                let (dx, dy) = (x - cx, y - cy);
                let t = self.map.idx(x as u32, y as u32);
                if dx * dx + dy * dy <= r * r && self.owner_at(t) == Some(victim) {
                    tiles.push(t);
                }
            }
        }
        let count = (self.player(victim).map_or(0, |p| p.tiles) / 150).clamp(16, 80) as usize;
        self.rng.sample_front(&mut tiles, count);
        let mut out = Vec::new();
        for &t in tiles.iter().take(count) {
            let jitter = self.rng.below(12);
            self.next_nuke += 1;
            out.push(Nuke {
                id: self.next_nuke,
                owner: n.owner,
                kind: NukeKind::Warhead,
                from: at,
                target: t,
                target_owner: Some(victim),
                launched: self.tick,
                eta: rest.max(8) + jitter,
            });
        }
        out
    }

    /// Patlama: iç yarıçapta her kare, dışta azalan olasılıkla tarafsızlaşır;
    /// yapılar ve gemiler yok olur, ordular kaybedilen toprak oranında erir,
    /// her yere serpinti düşer.
    fn detonate(&mut self, n: &Nuke) {
        let (inner, outer) = n.kind.radii();
        let (cx, cy) = (self.map.x(n.target) as i32, self.map.y(n.target) as i32);
        let (w, h) = (self.map.width() as i32, self.map.height() as i32);
        let r = outer.ceil() as i32;
        let fallout_ticks = self.rules.fallout_ticks;
        let mut lost: BTreeMap<PlayerId, u32> = BTreeMap::new();
        let before: Vec<u32> = self.players().iter().map(|p| p.tiles).collect();
        let mut wiped: Vec<u32> = Vec::new();
        for dy in -r..=r {
            for dx in -r..=r {
                let (x, y) = (cx + dx, cy + dy);
                if x < 0 || y < 0 || x >= w || y >= h {
                    continue;
                }
                let d = ((dx * dx + dy * dy) as f32).sqrt();
                if d > outer {
                    continue;
                }
                let t = self.map.idx(x as u32, y as u32);
                if !self.map.is_land(t) || self.map.is_impassable(t) {
                    continue;
                }
                let p = if d <= inner {
                    1.0
                } else {
                    (outer - d) / (outer - inner).max(1.0) * 0.8
                };
                // Serpinti: merkezde tam süre, kenarda yarısı.
                let until = self.tick + (fallout_ticks as f32 * (1.0 - 0.5 * d / outer)) as u64;
                let e = self.fallout.entry(t).or_insert(0);
                *e = (*e).max(until);
                let roll = self.rng.below(10_000) as f32 / 10_000.0;
                if roll < p {
                    if let Some(o) = self.owner_at(t) {
                        *lost.entry(o).or_insert(0) += 1;
                        wiped.push(t);
                    }
                    if d <= inner {
                        self.destroy_unit_at(t);
                    }
                }
            }
        }
        for &t in &wiped {
            self.destroy_unit_at(t);
            self.set_owner(t, NO_PLAYER);
        }
        // Gemiler iç yarıçapta batar.
        let (fx, fy) = (cx as f32 + 0.5, cy as f32 + 0.5);
        let r2 = inner * inner;
        self.retain_ships(|s| (s.x - fx).powi(2) + (s.y - fy).powi(2) > r2);
        // Ordular kaybedilen toprak oranında erir.
        let mut total = 0;
        for (&o, &n_lost) in &lost {
            total += n_lost;
            let had = before.get(o as usize).copied().unwrap_or(1).max(1);
            let frac = (n_lost as f64 / had as f64 * self.rules.nuke_troop_mult).min(1.0);
            if let Some(p) = self.player_mut(o) {
                p.troops *= 1.0 - frac;
            }
        }
        for &o in lost.keys() {
            if self.player(o).is_some_and(|p| p.alive && p.tiles == 0) {
                self.eliminate(o);
            }
        }
        self.diplo.push(DiploEvent::NukeHit {
            owner: n.owner,
            kind: n.kind,
            at: n.target,
            target_owner: n.target_owner,
            tiles: total,
        });
    }

    fn destroy_unit_at(&mut self, tile: u32) {
        let Some(pos) = self.units().iter().position(|u| u.tile == tile) else {
            return;
        };
        let u = self.units_mut().remove(pos);
        // Maliyet basamağı geri iner: yıkılan yapı yeniden kurulabilir.
        if let Some(p) = self.player_mut(u.owner) {
            let c = match u.kind {
                UnitKind::City => &mut p.built_cities,
                UnitKind::DefensePost => &mut p.built_defense_posts,
                UnitKind::Port => &mut p.built_ports,
                UnitKind::MissileSilo => &mut p.built_silos,
                UnitKind::SamLauncher => &mut p.built_sams,
            };
            *c = c.saturating_sub(1);
        }
    }
}
