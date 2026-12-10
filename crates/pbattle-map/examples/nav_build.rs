//! Deniz bilgisinin (SeaNav) kurulum süresi.
fn main() {
    let map = pbattle_map::Map::generate(2026, 2048, 1024, 0.42).unwrap();
    let t = std::time::Instant::now();
    let _ = map.sea_nav();
    println!(
        "SeaNav kurulumu {:.1} ms",
        t.elapsed().as_secs_f64() * 1000.0
    );
}
