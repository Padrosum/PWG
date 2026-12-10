//! Performans bütçesi ölçümü: büyük haritada tick ve yapay zekâ süresi.
//!
//! `cargo run --release -p pbattle-ai --example perf -- [genişlik] [yükseklik] [tick]`
//!
//! Varsayılan 2048 × 1024 (2,1M kare), 23 ulus, 8 kabile, 3000 tick (5 dk).
//! Oyun 10 Hz'de ilerler; 3× hızda bir tick için bütçe 33 ms, çizimle
//! birlikte 60 FPS için bir karede en çok ~8 ms simülasyon kalır.

use std::time::{Duration, Instant};

use pbattle_core::{Game, GamePhase, Rules};
use pbattle_map::Map;

fn pct(v: &mut [Duration], p: f64) -> f64 {
    v.sort_unstable();
    let i = ((v.len() as f64 - 1.0) * p).round() as usize;
    v[i].as_secs_f64() * 1000.0
}

fn main() {
    let args: Vec<u32> = std::env::args()
        .skip(1)
        .filter_map(|a| a.parse().ok())
        .collect();
    let w = args.first().copied().unwrap_or(2048);
    let h = args.get(1).copied().unwrap_or(1024);
    let ticks = args.get(2).copied().unwrap_or(3000);

    let t0 = Instant::now();
    let map = Map::generate(2026, w, h, 0.42).unwrap();
    let made = t0.elapsed();
    let t0 = Instant::now();
    let mut g = Game::new(map, "Ölçüm".into(), 23, 8, Rules::default(), 2026);
    let new = t0.elapsed();
    println!(
        "harita {w}×{h} ({:.2}M kare): üretim {:.0} ms, oyun kurulumu {:.0} ms",
        (w * h) as f64 / 1e6,
        made.as_secs_f64() * 1000.0,
        new.as_secs_f64() * 1000.0
    );

    let mut sim = Vec::new();
    let mut ai = Vec::new();
    let mut total = Vec::new();
    let mut windows: Vec<(u64, f64, f64)> = Vec::new();
    let (mut ws, mut wa) = (0.0, 0.0);
    for i in 0..ticks {
        let a = Instant::now();
        g.tick();
        let b = Instant::now();
        pbattle_ai::think(&mut g);
        let c = Instant::now();
        sim.push(b - a);
        ai.push(c - b);
        total.push(c - a);
        ws += (b - a).as_secs_f64() * 1000.0;
        wa += (c - b).as_secs_f64() * 1000.0;
        if (i + 1) % 300 == 0 {
            windows.push((g.tick, ws / 300.0, wa / 300.0));
            ws = 0.0;
            wa = 0.0;
        }
        if (c - a) > Duration::from_millis(10) && std::env::var_os("PERF_SPIKES").is_some() {
            println!(
                "  sıçrama tick {:>5} (mod 10 = {}, mod 30 = {}): sim {:.1} ms, yz {:.1} ms",
                g.tick,
                g.tick % 10,
                g.tick % 30,
                (b - a).as_secs_f64() * 1000.0,
                (c - b).as_secs_f64() * 1000.0
            );
        }
        if g.phase == GamePhase::Over {
            println!("oyun {} tick'te bitti", g.tick);
            break;
        }
    }
    let n = total.len();
    let sum: f64 = total.iter().map(|d| d.as_secs_f64()).sum::<f64>() * 1000.0;
    println!("{n} tick, ortalama {:.2} ms/tick", sum / n as f64);
    println!(
        "simülasyon  p50 {:.2}  p95 {:.2}  p99 {:.2}  en çok {:.2} ms",
        pct(&mut sim.clone(), 0.5),
        pct(&mut sim.clone(), 0.95),
        pct(&mut sim.clone(), 0.99),
        pct(&mut sim, 1.0)
    );
    println!(
        "yapay zekâ  p50 {:.2}  p95 {:.2}  p99 {:.2}  en çok {:.2} ms",
        pct(&mut ai.clone(), 0.5),
        pct(&mut ai.clone(), 0.95),
        pct(&mut ai.clone(), 0.99),
        pct(&mut ai, 1.0)
    );
    println!(
        "toplam      p50 {:.2}  p95 {:.2}  p99 {:.2}  en çok {:.2} ms",
        pct(&mut total.clone(), 0.5),
        pct(&mut total.clone(), 0.95),
        pct(&mut total.clone(), 0.99),
        pct(&mut total, 1.0)
    );
    println!("30 sn'lik pencereler (tick, simülasyon ms, yapay zekâ ms):");
    for (t, s, a) in windows {
        println!("  {t:>5}  {s:>6.2}  {a:>6.2}");
    }
    let stats = g.stats();
    println!(
        "son durum: kara %{:.0} dolu, {} yaşayan oyuncu, {} gemi",
        stats.owned_tiles as f64 / stats.land_tiles.max(1) as f64 * 100.0,
        g.players().iter().filter(|p| p.alive).count(),
        g.ships().len()
    );
}
