//! Stratejik noktalar: haritaya oyun başında serpilen, inşa edilemeyen, yalnızca
//! toprağıyla birlikte ele geçirilen yerler. Sahipliği karenin sahibidir; ayrı
//! bir devir kaydı tutulmaz.
//!
//! Bu katman OpenFront'ta yoktur; Pbattle'ın kendi kuralıdır (bkz.
//! `docs/MECHANICS.md`, "Stratejik noktalar").

use pbattle_map::{Map, Terrain};

use crate::rng::Pcg32;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum SiteKind {
    /// Altın madeni: tick başına ek altın. Yayla ve dağlarda çıkar.
    Mine,
    /// Kale: çevresindeki saldırıları yavaşlatıp pahalılaştırır. Zirve
    /// hatlarının yanında, geçit ağızlarında durur.
    Fort,
    /// Kasaba: ordu üst sınırını yükseltir. Ovalarda kurulmuştur.
    Town,
}

impl SiteKind {
    pub const ALL: [SiteKind; 3] = [SiteKind::Mine, SiteKind::Fort, SiteKind::Town];

    pub fn name(self) -> &'static str {
        match self {
            Self::Mine => "Altın madeni",
            Self::Fort => "Kale",
            Self::Town => "Kasaba",
        }
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Site {
    pub id: u32,
    pub kind: SiteKind,
    pub tile: u32,
}

/// Haritanın kara büyüklüğüne göre her türden kaç nokta konacağı.
pub fn sites_per_kind(land: u32) -> u32 {
    (land / 45_000).clamp(3, 16)
}

fn fits(map: &Map, tile: u32, kind: SiteKind) -> bool {
    if !map.is_land(tile) || map.is_impassable(tile) || map.is_river(tile) {
        return false;
    }
    match kind {
        SiteKind::Mine => map.magnitude(tile) >= 12,
        SiteKind::Town => map.terrain(tile) == Terrain::Plains && !map.is_shoreline(tile),
        SiteKind::Fort => {
            if map.terrain(tile) != Terrain::Mountain && map.terrain(tile) != Terrain::Highland {
                return false;
            }
            // Yakında (4 kare) bir zirve olsun: kale geçidi ya da sırtı tutar.
            let x = map.x(tile) as i32;
            let y = map.y(tile) as i32;
            for dy in -4i32..=4 {
                for dx in -4i32..=4 {
                    let (nx, ny) = (x + dx, y + dy);
                    if nx < 0 || ny < 0 || nx >= map.width() as i32 || ny >= map.height() as i32 {
                        continue;
                    }
                    if map.is_impassable(map.idx(nx as u32, ny as u32)) {
                        return true;
                    }
                }
            }
            false
        }
    }
}

/// Noktaları deterministik olarak yerleştirir. Aynı tohum aynı yerleri verir.
pub fn place_sites(map: &Map, rng: &mut Pcg32, land: u32, density: f64) -> Vec<Site> {
    let per_kind = (sites_per_kind(land) as f64 * density.clamp(0.0, 3.0)).round() as u32;
    let side = map.width().max(map.height());
    let min_dist = (side / 28).clamp(18, 70) as i64;
    let min2 = min_dist * min_dist;
    let mut out: Vec<Site> = Vec::new();
    for kind in SiteKind::ALL {
        let mut placed = 0;
        for _ in 0..20_000 {
            if placed >= per_kind {
                break;
            }
            let t = rng.below(map.len() as u32);
            if !fits(map, t, kind) {
                continue;
            }
            let (x, y) = (map.x(t) as i64, map.y(t) as i64);
            let clear = out.iter().all(|s| {
                let dx = map.x(s.tile) as i64 - x;
                let dy = map.y(s.tile) as i64 - y;
                dx * dx + dy * dy >= min2
            });
            if !clear {
                continue;
            }
            out.push(Site {
                id: out.len() as u32 + 1,
                kind,
                tile: t,
            });
            placed += 1;
        }
    }
    out
}
