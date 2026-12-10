//! Deniz yolu sonuçlarının özeti: aynı tohumla 2000 rota, karma ve süre.
use std::hash::{Hash, Hasher};
fn main() {
    let map = pbattle_map::Map::generate(2026, 2048, 1024, 0.42).unwrap();
    let nav = map.sea_nav();
    let water: Vec<u32> = (0..map.len() as u32)
        .filter(|&t| nav.is_navigable_water(&map, t))
        .collect();
    let mut x: u64 = 88172645463325252;
    let mut next = || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x
    };
    let mut h = std::collections::hash_map::DefaultHasher::new();
    let t0 = std::time::Instant::now();
    let mut found = 0;
    let mut same_fail = 0;
    for _ in 0..2000 {
        let a = water[(next() % water.len() as u64) as usize];
        let b = water[(next() % water.len() as u64) as usize];
        let p = nav.find_path(&map, a, b);
        found += p.is_some() as u32;
        if p.is_none() && nav.water_component(a) == nav.water_component(b) {
            same_fail += 1;
        }
        p.hash(&mut h);
    }
    println!(
        "{} rota bulundu ({} aynı suda bulunamadı), karma {:x}, {:.1} ms",
        found,
        same_fail,
        h.finish(),
        t0.elapsed().as_secs_f64() * 1000.0
    );
}
