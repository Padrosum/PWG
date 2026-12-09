use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet};

use crate::{Game, PlayerId};

/// Saldırı planı.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Plan {
    /// Cephe bütün sınır boyunca yayılır (tıklanan yer varsa ona doğru eğilir).
    #[default]
    Spread,
    /// Dar koridorla hedef kareye yüklenir, hedef ve çevresi alınınca durur.
    Strike,
    /// Tıklanan noktanın çevresindeki bölgeyi alır ve durur; artan asker döner.
    Zone,
}

impl Plan {
    pub const ALL: [Plan; 3] = [Plan::Spread, Plan::Strike, Plan::Zone];

    pub fn name(self) -> &'static str {
        match self {
            Plan::Spread => "Yayıl",
            Plan::Strike => "Hücum",
            Plan::Zone => "Bölge",
        }
    }
}

/// Planlı saldırının sınırı: merkez çevresinde daire ve saldırganın
/// toprağından merkeze uzanan koridor.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Zone {
    pub center: u32,
    pub radius: u16,
    /// Koridorun başladığı, saldırganın merkeze en yakın karesi.
    pub origin: u32,
    /// Koridorun yarı genişliği (kare).
    pub corridor: f32,
}

impl Zone {
    pub fn contains(&self, game: &Game, tile: u32) -> bool {
        let p = |t: u32| (game.map.x(t) as f32, game.map.y(t) as f32);
        let (x, y) = p(tile);
        let (cx, cy) = p(self.center);
        let r = self.radius as f32 + 0.5;
        if (x - cx).powi(2) + (y - cy).powi(2) <= r * r {
            return true;
        }
        // Koridor: kare, başlangıç-merkez doğru parçasına yakın mı.
        let (ox, oy) = p(self.origin);
        let (vx, vy) = (cx - ox, cy - oy);
        let len2 = vx * vx + vy * vy;
        let t = if len2 > 0.0 {
            (((x - ox) * vx + (y - oy) * vy) / len2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let (qx, qy) = (ox + vx * t, oy + vy * t);
        (x - qx).powi(2) + (y - qy).powi(2) <= self.corridor * self.corridor
    }
}

/// Cephenin bir kesiminde ilerleme oku: kesimin ortası (kare koordinatı),
/// ilerleme yönü (birim) ve kesimdeki cephe karesi sayısı.
#[derive(Clone, Copy, Debug)]
pub struct FrontArrow {
    pub x: f32,
    pub y: f32,
    pub dx: f32,
    pub dy: f32,
    pub tiles: u32,
}

/// Bir hedefe doğru ilerleyen işgal. Cephe, en düşük öncelikli kareyi önce
/// alan bir kuyrukla büyür; saldırgana çok komşusu olan kareler öne geçtiği
/// için cephe düz bir hat halinde ilerler.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Attack {
    pub attacker: PlayerId,
    /// `None` = tarafsız toprak.
    pub target: Option<PlayerId>,
    pub troops: f64,
    /// Hedefli saldırının odak karesi; alınınca düşer.
    #[serde(default)]
    pub focus: Option<u32>,
    /// Düşman toprağında alınan karelerin ikmal derinliği: saldırganın bu
    /// saldırıdan önceki toprağı ya da ele geçirilen kasaba/kale 0'dır.
    #[serde(default)]
    depth: HashMap<u32, u16>,
    #[serde(default)]
    pub plan: Plan,
    /// Hücum ve bölge planlarında alınabilecek kareler.
    #[serde(default)]
    pub zone: Option<Zone>,
    border: HashSet<u32>,
    frontier: BinaryHeap<Reverse<(i64, u32)>>,
}

impl Attack {
    pub(crate) fn new(attacker: PlayerId, target: Option<PlayerId>, troops: f64) -> Self {
        Self {
            attacker,
            target,
            troops,
            focus: None,
            depth: HashMap::new(),
            plan: Plan::Spread,
            zone: None,
            border: HashSet::new(),
            frontier: BinaryHeap::new(),
        }
    }

    /// `tile` alınırsa ikmal derinliği ne olur: saldırganın komşu
    /// karelerinden en sığının bir fazlası.
    pub fn depth_of(&self, game: &Game, tile: u32) -> u32 {
        let mut buf = [0u32; 4];
        let n = game.map.neighbors4(tile, &mut buf);
        let base = buf[..n]
            .iter()
            .filter(|&&nb| game.owner_at(nb) == Some(self.attacker))
            .map(|nb| self.depth.get(nb).copied().unwrap_or(0) as u32)
            .min()
            .unwrap_or(0);
        base + 1
    }

    /// Cepheyi `cell` karelik ızgara hücrelerine böler; her hücre için
    /// cephenin ortası ve o kesimde gerçekten ilerlediği yön (saldırganın
    /// komşu karesinden cephe karesine bakan vektörlerin toplamı). En kalabalık
    /// kesim önce gelir.
    pub fn front_arrows(&self, game: &Game, cell: u32) -> Vec<FrontArrow> {
        let cell = cell.max(1);
        let mut acc: HashMap<(u32, u32), [f32; 5]> = HashMap::new();
        let mut buf = [0u32; 4];
        for &t in &self.border {
            let (x, y) = (game.map.x(t), game.map.y(t));
            let n = game.map.neighbors4(t, &mut buf);
            let (mut dx, mut dy) = (0.0f32, 0.0f32);
            for &nb in &buf[..n] {
                if game.owner_at(nb) == Some(self.attacker) {
                    dx += x as f32 - game.map.x(nb) as f32;
                    dy += y as f32 - game.map.y(nb) as f32;
                }
            }
            let e = acc.entry((x / cell, y / cell)).or_default();
            e[0] += x as f32;
            e[1] += y as f32;
            e[2] += dx;
            e[3] += dy;
            e[4] += 1.0;
        }
        let mut out: Vec<FrontArrow> = acc
            .into_values()
            .filter_map(|[sx, sy, dx, dy, n]| {
                let len = (dx * dx + dy * dy).sqrt();
                // Yönü belirsiz kesim (iki yandan sarılmış cep) ok almaz.
                if len < n * 0.25 || len == 0.0 {
                    return None;
                }
                Some(FrontArrow {
                    x: sx / n + 0.5,
                    y: sy / n + 0.5,
                    dx: dx / len,
                    dy: dy / len,
                    tiles: n as u32,
                })
            })
            .collect();
        out.sort_by(|a, b| b.tiles.cmp(&a.tiles).then(a.x.total_cmp(&b.x)));
        out
    }

    /// Bu saldırının en derin ikmal noktası.
    pub fn max_depth(&self) -> u32 {
        self.depth.values().copied().max().unwrap_or(0) as u32
    }

    pub(crate) fn has_front(&self) -> bool {
        !self.border.is_empty()
    }

    fn matches(&self, game: &Game, tile: u32) -> bool {
        game.is_conquerable(tile)
            && game.owner_at(tile) == self.target
            && self.zone.is_none_or(|z| z.contains(game, tile))
    }

    fn enqueue(&mut self, game: &mut Game, tile: u32) {
        if !self.border.insert(tile) {
            return;
        }
        self.push(game, tile);
    }

    /// Kareyi güncel komşuluğuyla kuyruğa (yeniden) koyar. Aynı kare kuyrukta
    /// iki kez bulunabilir; alındıktan sonra çıkan eski kayıt atlanır.
    fn push(&mut self, game: &mut Game, tile: u32) {
        let mut buf = [0u32; 4];
        let n = game.map.neighbors4(tile, &mut buf);
        let mine = buf[..n]
            .iter()
            .filter(|&&nb| game.owner_at(nb) == Some(self.attacker))
            .count() as f64;
        let mag = match game.map.terrain(tile) {
            pbattle_map::Terrain::Highland => 1.5,
            pbattle_map::Terrain::Mountain => 2.0,
            _ => 1.0,
        };
        // Sürekli zar: tam sayı zar eşitlikleri kare numarasıyla bozardı ve
        // her saldırı haritanın kuzeybatısına doğru kayardı.
        let roll = game.rng.next_u32() as f64 / u32::MAX as f64 * 7.0;
        let mut priority = (roll + 10.0) * (1.0 - mine * 0.5 + mag / 2.0) + game.tick as f64;
        if let Some(f) = self.focus {
            let dx = game.map.x(tile) as f64 - game.map.x(f) as f64;
            let dy = game.map.y(tile) as f64 - game.map.y(f) as f64;
            // Zarın bir payı uzaklığa da karışır: kama kenarları kusursuz 45°
            // çizgi olmaz, cephe gibi pürüzlü kalır.
            let jitter = 0.95 + roll / 7.0 * 0.1;
            priority += (dx * dx + dy * dy).sqrt() * game.rules.attack_focus_weight * jitter;
        }
        self.frontier
            .push(Reverse(((priority * 1000.0) as i64, tile)));
    }

    /// Cepheyi saldırganın sınırına komşu hedef kareleriyle yeniden kurar.
    pub(crate) fn refresh(&mut self, game: &mut Game) {
        self.border.clear();
        self.frontier.clear();
        let mut buf = [0u32; 4];
        let mut tiles = Vec::new();
        for tile in game.border_tiles_of(self.attacker) {
            let n = game.map.neighbors4(tile, &mut buf);
            tiles.extend(
                buf[..n]
                    .iter()
                    .copied()
                    .filter(|&nb| self.matches(game, nb)),
            );
        }
        tiles.sort_unstable();
        tiles.dedup();
        for t in tiles {
            self.enqueue(game, t);
        }
    }

    /// Çıkarma köprübaşı etrafındaki hedef karelerini doğrudan cepheye ekler.
    pub(crate) fn seed_around(&mut self, game: &mut Game, center: u32) {
        let mut buf = [0u32; 4];
        let n = game.map.neighbors4(center, &mut buf);
        for &nb in &buf[..n] {
            if self.matches(game, nb) {
                self.enqueue(game, nb);
            }
        }
    }

    /// Bir tick ilerletir. `false` dönerse saldırı bitti.
    pub(crate) fn step(&mut self, game: &mut Game) -> bool {
        if !game.player(self.attacker).is_some_and(|p| p.alive) {
            return false;
        }
        if let Some(t) = self.target
            && !game.player(t).is_some_and(|p| p.alive)
        {
            return false;
        }

        let border_size = self.border.len() as f64 + game.rng.range(0, 5) as f64;
        let mut budget = 1.0f64;
        let mut buf = [0u32; 4];
        // Bu tick alınan karelerin komşuları bir sonraki ticke kadar bekler:
        // cephe tick başına en çok bir katman ilerler, tek hat hâlinde koşamaz.
        let mut fresh: Vec<u32> = Vec::new();
        // Kuşatılmaya başlayan cephe kareleri öne alınır; geride delik kalmaz.
        let mut enclosed: Vec<u32> = Vec::new();

        while budget > 0.0 {
            if self.troops < 1.0 {
                return false;
            }
            let Some(Reverse((_, tile))) = self.frontier.pop() else {
                if fresh.is_empty() {
                    self.refresh(game);
                    return self.has_front();
                }
                break;
            };
            self.border.remove(&tile);

            if !self.matches(game, tile) {
                continue;
            }
            let n = game.map.neighbors4(tile, &mut buf);
            if !buf[..n]
                .iter()
                .any(|&nb| game.owner_at(nb) == Some(self.attacker))
            {
                continue;
            }

            let depth = if self.target.is_some() {
                let ally_base = game.site_at(tile).is_some_and(|s| {
                    matches!(s.kind, crate::SiteKind::Town | crate::SiteKind::Fort)
                });
                // Ele geçirilen kasaba ve kale ileri ikmal üssüdür.
                Some(if ally_base {
                    0
                } else {
                    self.depth_of(game, tile)
                })
            } else {
                None
            };
            let (attacker_loss, defender_loss, tick_fraction) =
                game.attack_logic(self, tile, border_size);
            budget -= tick_fraction;
            self.troops -= attacker_loss;
            if let Some(t) = self.target
                && let Some(def) = game.player_mut(t)
            {
                def.troops = (def.troops - defender_loss).max(0.0);
            }
            game.conquer(tile, self.attacker);
            if let Some(d) = depth {
                self.depth.insert(tile, d.min(u16::MAX as u32) as u16);
            }
            if self
                .focus
                .is_some_and(|f| game.owner_at(f) == Some(self.attacker))
            {
                self.focus = None;
            }

            for &nb in &buf[..n] {
                if !self.matches(game, nb) {
                    continue;
                }
                if !self.border.contains(&nb) {
                    fresh.push(nb);
                } else {
                    let mut nb_buf = [0u32; 4];
                    let m = game.map.neighbors4(nb, &mut nb_buf);
                    let mine = nb_buf[..m]
                        .iter()
                        .filter(|&&x| game.owner_at(x) == Some(self.attacker))
                        .count();
                    if mine >= 3 {
                        enclosed.push(nb);
                    }
                }
            }

            // Küçülen hedef tek seferde düşer.
            if let Some(t) = self.target
                && game
                    .player(t)
                    .is_some_and(|p| p.alive && p.tiles < game.rules.instant_conquest_tiles)
            {
                let rest: Vec<u32> = game.tiles_of(t).collect();
                for x in rest {
                    game.conquer(x, self.attacker);
                }
                return false;
            }
        }
        for t in fresh {
            if self.matches(game, t) {
                self.enqueue(game, t);
            }
        }
        for t in enclosed {
            if self.matches(game, t) && self.border.contains(&t) {
                self.push(game, t);
            }
        }
        true
    }
}
