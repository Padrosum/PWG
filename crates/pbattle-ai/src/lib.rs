//! Yapay zekâ. Dışarıdan her tick çağrılan `think` karar verir; oyun
//! çekirdeği AI'yı tanımaz.

use pbattle_core::{ActionError, Buildable, Game, GamePhase, PlayerId, PlayerKind};

pub struct Ai {
    pub seed: u64,
}

impl Ai {
    pub fn new(seed: u64) -> Self {
        Self { seed }
    }

    pub fn think(&mut self, game: &mut Game) {
        if game.phase != GamePhase::Playing {
            return;
        }
        let ids: Vec<PlayerId> = game
            .players()
            .iter()
            .filter(|p| p.kind.is_ai() && p.alive && p.spawned)
            .map(|p| p.id)
            .collect();
        for id in ids {
            self.think_player(game, id);
        }
    }

    fn think_player(&mut self, game: &mut Game, id: PlayerId) {
        let tick = game.tick;
        let r = pseudo(&mut game.rng, self.seed.wrapping_add(id as u64), tick);
        let Some(p) = game.player(id) else { return };
        let troops = p.troops;
        let gold = p.gold;
        let cap = game.max_troops(id);
        let cities = game.city_count(id);
        let posts = game.defense_post_count(id);
        let kind = p.kind;
        if !p.alive {
            return;
        }

        // Nefes alma: her oyuncu kendi ritminde düşünür.
        let pause = if kind == PlayerKind::Bot { 5 } else { 3 };
        if !(tick + r as u64).is_multiple_of(pause) {
            return;
        }

        // İnşaat.
        if kind == PlayerKind::Nation {
            let max_cities = game.rules.max_cities;
            let max_posts = game.rules.max_defense_posts;
            if cities < max_cities && gold > 2_500_000.0 && r.is_multiple_of(11) {
                if let Some(t) = game.auto_build_tile(id, Buildable::City) {
                    let _ = game.build_at(id, Buildable::City, t);
                }
            } else if posts < max_posts
                && gold > 400_000.0
                && r.is_multiple_of(7)
                && let Some(t) = game.auto_build_tile(id, Buildable::DefensePost)
            {
                let _ = game.build_at(id, Buildable::DefensePost, t);
            }
        }

        // Savunma: ordunun üçte birinden azsa ve saldırı varsa bekle.
        let under_attack = game.attacks().iter().any(|a| a.target == Some(id));
        if troops < cap * 0.12 || (under_attack && troops < cap * 0.3) {
            return;
        }

        // Saldırı hedefi seç: zayıf komşu > tarafsız.
        let contacts = game.enemy_contacts(id);
        let mut best: Option<(PlayerId, f64)> = None;
        for (other, _) in contacts {
            if let Some(p) = game.player(other) {
                let score = p.tiles as f64 / (p.troops.max(1.0) + 500.0);
                if best.is_none_or(|(_, s)| score > s) {
                    best = Some((other, score));
                }
            }
        }

        let human = game.human;
        let aggression = match kind {
            PlayerKind::Nation => 0.55,
            _ => 0.4,
        };
        let wants_attack = r as f64 / 100.0 < aggression && troops > cap * 0.35;

        if wants_attack && let Some((target, score)) = best {
            let is_human = target == human;
            // İnsan oyuncuya karşı biraz daha istekli ol.
            if score > 0.05 || is_human {
                let _ = game.attack(id, Some(target));
                return;
            }
        }

        // Tarafsız genişleme: ordu yeterliyse.
        if troops > cap * 0.25 && r.is_multiple_of(2) {
            let _ = game.attack(id, None);
        }
    }
}

/// Oyunun PRNG'sinden bağımsız, deterministik küçük karıştırıcı.
fn pseudo(rng: &mut pbattle_core::Pcg32, seed: u64, tick: u64) -> u32 {
    let _ = (rng, seed, tick);
    let x = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ tick.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    (x >> 32) as u32
}

/// Elle tetiklenen yardımcı: oyuncu adına tek bir saldırı dene.
pub fn try_attack(
    game: &mut Game,
    id: PlayerId,
    target: Option<PlayerId>,
) -> Result<(), ActionError> {
    game.attack(id, target)
}
