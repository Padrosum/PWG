//! Geliştirme aracı: üretilen araziyi PPM olarak yazar.
//! `cargo run -p pbattle-map --example terrain_ppm -- <tohum> <gen> <yük> <çıktı.ppm>`
use pbattle_map::{Map, Terrain};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let seed: u64 = a.get(1).and_then(|s| s.parse().ok()).unwrap_or(2026);
    let w: u32 = a.get(2).and_then(|s| s.parse().ok()).unwrap_or(1024);
    let h: u32 = a.get(3).and_then(|s| s.parse().ok()).unwrap_or(640);
    let out = a.get(4).cloned().unwrap_or_else(|| "terrain.ppm".into());
    let map = Map::generate(seed, w, h, 0.45).unwrap();
    let mut px = format!("P6 {w} {h} 255\n").into_bytes();
    let (mut peaks, mut mountains) = (0, 0);
    for i in 0..map.len() as u32 {
        let c: [u8; 3] = match map.terrain(i) {
            Terrain::Ocean => [24, 38, 52],
            Terrain::Plains => [150, 160, 110],
            Terrain::Highland => [170, 150, 105],
            Terrain::Mountain => {
                mountains += 1;
                [120, 110, 100]
            }
            Terrain::Impassable => {
                peaks += 1;
                [40, 36, 34]
            }
        };
        px.extend_from_slice(&c);
    }
    std::fs::write(&out, px).unwrap();
    eprintln!(
        "kara {} dağ {} zirve {}",
        map.land_count(),
        mountains,
        peaks
    );
}
