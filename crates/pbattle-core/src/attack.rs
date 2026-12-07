use std::collections::{BinaryHeap, HashSet};

use crate::{Game, PlayerId};

/// Bir yöne doğru ilerleyen işgal. Cephe kümeleri öncelik kuyruğuyla büyür.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Attack {
    pub id: u64,
    pub attacker: PlayerId,
    /// `None` = tarafsız (Terra Nullius) toprak.
    pub target: Option<PlayerId>,
    pub troops: f64,
    pub border: HashSet<u32>,
    pub frontier: BinaryHeap<(i64, u32)>,
    pub active: bool,
    pub source: Option<u32>,
}

impl Attack {
    pub fn new(id: u64, attacker: PlayerId, target: Option<PlayerId>, troops: f64) -> Self {
        Self {
            id,
            attacker,
            target,
            troops,
            border: HashSet::new(),
            frontier: BinaryHeap::new(),
            active: true,
            source: None,
        }
    }

    /// Cepheyi hedefin sahip olduğu, saldırgana komşu karalarla doldurur.
    pub fn seed(&mut self, game: &mut Game, source: Option<u32>) {
        self.source = source;
        let mut buf = [0u32; 4];
        let mut seeded: Vec<u32> = Vec::new();

        if let Some(src) = source {
            let n = game.map.neighbors4(src, &mut buf);
            for &nb in &buf[..n] {
                if self.matches(game, nb) {
                    seeded.push(nb);
                }
            }
        }

        // Kaynak yoksa ya da sınırda değilse tüm sınırı tara.
        if seeded.is_empty() {
            for tile in game.border_tiles_of(self.attacker) {
                let n = game.map.neighbors4(tile, &mut buf);
                for &nb in &buf[..n] {
                    if self.matches(game, nb) {
                        seeded.push(nb);
                    }
                }
            }
        }

        seeded.sort_unstable();
        seeded.dedup();
        for tile in seeded {
            self.enqueue(game, tile);
        }
    }

    fn matches(&self, game: &Game, tile: u32) -> bool {
        if !game.map.is_land(tile) || game.map.is_impassable(tile) {
            return false;
        }
        match self.target {
            Some(t) => game.owner_at(tile) == Some(t),
            None => game.owner_at(tile).is_none(),
        }
    }

    fn enqueue(&mut self, game: &mut Game, tile: u32) {
        if !self.border.insert(tile) {
            return;
        }
        let mut buf = [0u32; 4];
        let n = game.map.neighbors4(tile, &mut buf);
        let mut mine = 0;
        for &nb in &buf[..n] {
            if game.owner_at(nb) == Some(self.attacker) {
                mine += 1;
            }
        }
        let mag = match game.map.terrain(tile) {
            pbattle_map::Terrain::Plains => 1.0,
            pbattle_map::Terrain::Highland => 1.5,
            pbattle_map::Terrain::Mountain => 2.0,
            _ => 0.0,
        };
        let roll = game.rng.range(0, 7) as f64;
        let priority = ((roll + 10.0) * (1.0 + mine as f64 * 0.35 + mag / 2.0)
            + game.tick as f64
            + game.rng.f64() * 0.001)
            * 1000.0;
        self.frontier.push((priority as i64, tile));
    }

    /// Bir tick ilerletir. `false` dönerse saldırı bitti.
    pub fn step(&mut self, game: &mut Game) -> bool {
        let target_owner = self.target;
        let Some(attacker_kind) = game.player(self.attacker).map(|p| p.kind) else {
            return false;
        };
        if !game.player(self.attacker).is_some_and(|p| p.alive) {
            return false;
        }

        let border_size = self.border.len() as f64 + game.rng.range(0, 5) as f64;
        let mut budget = 1.0f64;

        while budget > 0.0 {
            if self.troops < 1.0 {
                return false;
            }
            let Some((_, tile)) = self.frontier.pop() else {
                // Kuyruk boş: cephe yeniden taranır, ilerleme yoksa biter.
                self.refresh(game);
                return !self.frontier.is_empty();
            };
            self.border.remove(&tile);

            if !self.matches(game, tile) {
                continue;
            }
            if !game.map.is_land(tile) || game.map.is_impassable(tile) {
                continue;
            }
            let mut buf = [0u32; 4];
            let n = game.map.neighbors4(tile, &mut buf);
            if !buf[..n]
                .iter()
                .any(|&nb| game.owner_at(nb) == Some(self.attacker))
            {
                continue;
            }

            self.add_neighbors(game, tile);

            let (attacker_loss, defender_loss, tick_fraction) =
                game.attack_logic(self, tile, border_size);
            budget -= tick_fraction;
            self.troops -= attacker_loss;
            if let Some(t) = target_owner
                && let Some(def) = game.player_mut(t)
            {
                def.troops = (def.troops - defender_loss).max(0.0);
            }
            game.conquer(tile, self.attacker);

            // Küçük hedef tek kalede düşer.
            if let Some(t) = target_owner
                && game
                    .player(t)
                    .is_some_and(|p| p.tiles < game.rules.instant_conquest_tiles)
            {
                let rest: Vec<u32> = game.tiles_of(t).collect();
                for x in rest {
                    game.conquer(x, self.attacker);
                }
            }
            if attacker_kind == crate::PlayerKind::Human && self.target.is_some() {
                // İnsan saldırısı aynı tickte birden fazla kare alabilir;
                // bütçe zaten sınırlar.
            }
        }
        true
    }

    fn add_neighbors(&mut self, game: &mut Game, tile: u32) {
        let mut buf = [0u32; 4];
        let n = game.map.neighbors4(tile, &mut buf);
        let mut list = Vec::new();
        for &nb in &buf[..n] {
            if self.matches(game, nb) {
                list.push(nb);
            }
        }
        list.sort_unstable();
        for nb in list {
            self.enqueue(game, nb);
        }
    }

    fn refresh(&mut self, game: &mut Game) {
        self.border.clear();
        let mut buf = [0u32; 4];
        let frontier: Vec<u32> = game
            .border_tiles_of(self.attacker)
            .flat_map(|tile| {
                let n = game.map.neighbors4(tile, &mut buf);
                buf[..n]
                    .iter()
                    .copied()
                    .filter(|&nb| self.matches(game, nb))
                    .collect::<Vec<_>>()
            })
            .collect();
        for t in frontier {
            self.enqueue(game, t);
        }
    }
}
