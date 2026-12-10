//! Ekonomi: gelir kalemleri ve deniz ticareti.
//!
//! Gelir artık yalnız sabit bir taban değil: toprak (kare sayısının karekökü),
//! liman, maden, nehir ve ticaret ayrı kalemlerdir. Tamamlanmış limanlar
//! başka ulusların limanlarına ticaret gemisi yollar; varan gemi iki tarafa da
//! uzaklıkla artan altın getirir. Ambargo ve savaş ticareti keser; savaştığın
//! ya da ambargo koyduğun ulusun ticaret gemisi savaş gemilerinin hedefidir.
//! Bkz. `docs/MECHANICS.md`, "Ekonomi".

use crate::PlayerId;
use crate::diplomacy::DiploEvent;
use crate::game::Game;
use crate::naval::{Ship, ShipKind};
use crate::player::PlayerKind;
use crate::site::SiteKind;
use crate::unit::UnitKind;

/// Tick başına gelir kalemleri.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Income {
    pub base: f64,
    pub land: f64,
    pub ports: f64,
    pub mines: f64,
    pub rivers: f64,
    /// Son dakikaların ticaret ortalaması (tick başına).
    pub trade: f64,
}

impl Income {
    /// Ticaret hariç, her tick doğrudan eklenen gelir.
    pub fn steady(&self) -> f64 {
        self.base + self.land + self.ports + self.mines + self.rivers
    }

    pub fn total(&self) -> f64 {
        self.steady() + self.trade
    }
}

impl Game {
    /// Gelir dökümü. `rivers` verilmezse sayılır (arayüz için; tick toplu sayar).
    pub fn income(&self, player: PlayerId) -> Income {
        self.income_with(player, self.river_count_of(player))
    }

    pub(crate) fn income_with(&self, player: PlayerId, rivers: u32) -> Income {
        let Some(p) = self.player(player) else {
            return Income::default();
        };
        let base = match p.kind {
            PlayerKind::Bot => self.rules.bot_gold_per_tick,
            _ => self.rules.human_gold_per_tick,
        };
        // Toprak: geniş ülke daha çok vergi verir ama azalan getiriyle.
        let land_scale = if p.kind == PlayerKind::Bot { 0.5 } else { 1.0 };
        Income {
            base,
            land: (p.tiles as f64).sqrt() * self.rules.land_gold_per_sqrt_tile * land_scale,
            ports: self.port_count(player) as f64 * self.rules.port_gold_per_tick,
            mines: self.site_count(player, SiteKind::Mine) as f64 * self.rules.mine_gold_per_tick,
            rivers: rivers as f64 * self.rules.river_gold_per_tile,
            trade: p.trade_rate,
        }
    }

    pub fn trade_ship_count(&self, player: PlayerId) -> u32 {
        self.ships()
            .iter()
            .filter(|s| s.owner == player && s.is_trade())
            .count() as u32
    }

    /// Ticaret ortağı olabilir mi: ikisi de yaşıyor, müttefik ya da barışta,
    /// ambargo yok.
    pub fn can_trade(&self, a: PlayerId, b: PlayerId) -> bool {
        a != b
            && self.player(a).is_some_and(|p| p.alive)
            && self.player(b).is_some_and(|p| p.alive)
            && !self.diplomacy().trade_blocked(a, b)
            && !self.at_war(a, b)
    }

    /// Her tick: ticaret ortalamasını söndürür, sırası gelen limanlardan sefer açar.
    pub(crate) fn step_trade(&mut self) {
        // Ortalama: ~100 sn'lik pencere.
        for p in self.players_mut() {
            p.trade_rate *= 0.99;
        }
        let interval = self.rules.trade_interval_ticks.max(1) as u64;
        let tick = self.tick;
        let due: Vec<(u32, PlayerId, u32)> = self
            .units()
            .iter()
            .filter(|u| {
                u.kind == UnitKind::Port
                    && !u.is_under_construction()
                    && (tick + u.id as u64 * 7).is_multiple_of(interval)
            })
            .map(|u| (u.id, u.owner, u.tile))
            .collect();
        for (port_id, owner, tile) in due {
            self.launch_trade(port_id, owner, tile);
        }
    }

    fn launch_trade(&mut self, port_id: u32, owner: PlayerId, port_tile: u32) {
        if self.player(owner).is_none_or(|p| !p.alive) {
            return;
        }
        let ports = self.port_count(owner);
        if self.trade_ship_count(owner) >= ports * self.rules.trade_ships_per_port {
            return;
        }
        let (start, comp) = {
            let nav = self.map.sea_nav();
            let Some(w) = nav.adjacent_water(&self.map, port_tile) else {
                return;
            };
            let Some(c) = nav.water_component(w) else {
                return;
            };
            (w, c)
        };
        // Aynı denizdeki ortak limanlar; müttefik ve dost ağırlıklı.
        let mut cands: Vec<(u32, u32, PlayerId, u32)> = Vec::new();
        let mut total = 0u32;
        for u in self.units() {
            if u.kind != UnitKind::Port || u.is_under_construction() || u.owner == owner {
                continue;
            }
            if !self.can_trade(owner, u.owner) {
                continue;
            }
            let nav = self.map.sea_nav();
            let Some(w) = nav.adjacent_water_in(&self.map, u.tile, comp) else {
                continue;
            };
            let ally = if self.allied(owner, u.owner) { 6 } else { 0 };
            let o = self.diplomacy().opinion(u.owner, owner);
            let weight = (4 + ally + (o / 25.0).clamp(-3.0, 4.0) as i32).max(1) as u32;
            total += weight;
            cands.push((weight, u.id, u.owner, w));
        }
        if cands.is_empty() {
            return;
        }
        let mut roll = self.rng.below(total);
        let mut pick = cands[0];
        for c in &cands {
            if roll < c.0 {
                pick = *c;
                break;
            }
            roll -= c.0;
        }
        let (_, dest_port, dest_owner, goal) = pick;
        let Some(path) = self.map.sea_nav().find_path(&self.map, start, goal) else {
            return;
        };
        let mut gold =
            self.rules.trade_gold_base + path.len() as f64 * self.rules.trade_gold_per_tile;
        if self.allied(owner, dest_owner) {
            gold *= self.rules.trade_ally_bonus;
        }
        let id = self.alloc_ship_id();
        let x = self.map.x(start) as f32 + 0.5;
        let y = self.map.y(start) as f32 + 0.5;
        let wp = usize::from(path.len() > 1);
        let hp = self.rules.trade_ship_hp;
        self.push_ship(Ship {
            id,
            owner,
            x,
            y,
            heading: 0.0,
            hp,
            max_hp: hp,
            path,
            waypoint: wp,
            kind: ShipKind::Trade {
                origin_port: port_id,
                dest_port,
                dest_owner,
                gold,
            },
        });
    }

    /// Varışta liman hâlâ alıcınınsa ve ticaret açıksa iki taraf da kazanır.
    pub(crate) fn deliver_trade(
        &mut self,
        owner: PlayerId,
        dest_port: u32,
        dest_owner: PlayerId,
        gold: f64,
    ) {
        let port_ok = self
            .units()
            .iter()
            .any(|u| u.id == dest_port && u.owner == dest_owner && u.kind == UnitKind::Port);
        if !port_ok || !self.can_trade(owner, dest_owner) {
            return;
        }
        let max_gold = self.rules.max_gold;
        for p in [owner, dest_owner] {
            if let Some(pl) = self.player_mut(p) {
                pl.gold = (pl.gold + gold).min(max_gold);
                pl.trade_rate += gold * 0.01;
                pl.trade_total += gold;
            }
        }
        self.diplo.shift(dest_owner, owner, 1.5);
        self.diplo.shift(owner, dest_owner, 1.0);
        self.diplo.push(DiploEvent::TradeArrived {
            from: owner,
            to: dest_owner,
            gold,
        });
    }

    pub(crate) fn note_trade_sunk(&mut self, owner: PlayerId, by: PlayerId, gold: f64) {
        self.diplo.shift(owner, by, -10.0);
        self.diplo.push(DiploEvent::TradeSunk { owner, by, gold });
    }
}
