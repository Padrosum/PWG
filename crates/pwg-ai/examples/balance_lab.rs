//! Denge ölçümü: insanın yerine sabit bir referans oyuncu (Normal profil)
//! koyup her zorlukta birçok tohumla oyunu sonuna kadar oynatır.
//!
//! `cargo run --release -p pwg-ai --example balance_lab -- [tohum sayısı] [dakika sınırı]`
//!
//! Menü varsayılanları: orta harita (1024 × 640), 8 ulus, 3 kabile.
//! Sağlam bir dengede referans oyuncunun sonucu zorluk arttıkça kötüleşir,
//! oyunlar sınır içinde biter ve tek bir zorlukta herkes aynı sonuca varmaz.

use std::sync::mpsc;

use pwg_ai::Profile;
use pwg_core::{Difficulty, Game, GamePhase, PlayerKind, Rules};
use pwg_map::Map;

#[derive(Default, Clone, Copy)]
struct Outcome {
    won: bool,
    alive: bool,
    /// Kara payı (%), 5. dakikada ve sonda.
    share5: f64,
    share_end: f64,
    rank_end: usize,
    minutes: f64,
    over: bool,
    tribe_won: bool,
    nukes: u32,
}

fn play(seed: u64, d: Difficulty, cap_min: u32) -> Outcome {
    let map = Map::generate(seed, 1024, 640, 0.42).unwrap();
    let rules = Rules {
        difficulty: d,
        ..Rules::default()
    };
    let mut g = Game::new(map, "Referans".into(), 8, 3, rules, seed);
    let t = g.random_land_tile();
    g.spawn_human(t).unwrap();
    let me = g.human().id;
    let prof = Profile::for_difficulty(Difficulty::Normal);
    let mut o = Outcome::default();
    let land = g.land_tiles().max(1) as f64;
    for i in 0..cap_min * 600 {
        g.tick();
        pwg_ai::think(&mut g);
        pwg_ai::think_for(&mut g, me, &prof);
        for e in g.take_events() {
            if matches!(e, pwg_core::DiploEvent::NukeLaunched { .. }) {
                o.nukes += 1;
            }
        }
        if i == 3000 {
            o.share5 = g.player(me).unwrap().tiles as f64 / land * 100.0;
        }
        if g.phase == GamePhase::Over {
            o.over = true;
            break;
        }
    }
    let p = g.player(me).unwrap();
    o.alive = p.alive;
    o.won = g.winners().contains(&me);
    o.tribe_won = g
        .winner()
        .and_then(|w| g.player(w))
        .is_some_and(|w| w.kind == PlayerKind::Bot);
    o.share_end = p.tiles as f64 / land * 100.0;
    let mut tiles: Vec<u32> = g.players().iter().map(|p| p.tiles).collect();
    tiles.sort_unstable_by(|a, b| b.cmp(a));
    o.rank_end = tiles.iter().position(|&t| t == p.tiles).unwrap() + 1;
    o.minutes = g.tick as f64 / 600.0;
    o
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let n: u64 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(12);
    let cap: u32 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(40);
    let diffs = [
        ("Kolay", Difficulty::Easy),
        ("Normal", Difficulty::Normal),
        ("Zor", Difficulty::Hard),
        ("Acımasız", Difficulty::Brutal),
    ];
    let (tx, rx) = mpsc::channel();
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let jobs: Vec<(usize, u64)> = (0..diffs.len())
        .flat_map(|d| (0..n).map(move |s| (d, 100 + s)))
        .collect();
    let jobs = std::sync::Arc::new(std::sync::Mutex::new(jobs));
    for _ in 0..threads {
        let (tx, jobs) = (tx.clone(), jobs.clone());
        std::thread::spawn(move || {
            // Kilit bu satırın sonunda bırakılır; oyun kilitsiz oynanır.
            loop {
                let Some((d, seed)) = jobs.lock().unwrap().pop() else {
                    break;
                };
                tx.send((d, seed, play(seed, diffs[d].1, cap))).unwrap();
            }
        });
    }
    drop(tx);
    let mut res: Vec<Vec<(u64, Outcome)>> = vec![Vec::new(); diffs.len()];
    for (d, seed, o) in rx {
        res[d].push((seed, o));
    }
    // PWG_LAB_SEEDS=1: tohum başına sonuç (determinizm karşılaştırması için).
    if std::env::var_os("PWG_LAB_SEEDS").is_some() {
        for (d, rows) in res.iter_mut().enumerate() {
            rows.sort_by_key(|r| r.0);
            for (seed, o) in rows.iter() {
                eprintln!(
                    "{} {seed} {} {:.3} {:.2}",
                    diffs[d].0, o.won, o.share_end, o.minutes
                );
            }
        }
    }
    println!(
        "{:<9} {:>6} {:>6} {:>8} {:>8} {:>6} {:>7} {:>7} {:>6} {:>6}",
        "zorluk",
        "kazan",
        "yaşar",
        "pay@5",
        "pay son",
        "sıra",
        "süre dk",
        "bitti",
        "kabile",
        "nükl."
    );
    for (d, rows) in res.iter().enumerate() {
        let k = rows.len() as f64;
        let f = |g: &dyn Fn(&Outcome) -> f64| rows.iter().map(|(_, o)| g(o)).sum::<f64>() / k;
        println!(
            "{:<9} {:>5.0}% {:>5.0}% {:>7.1}% {:>7.1}% {:>6.1} {:>7.1} {:>6.0}% {:>5.0}% {:>6.1}",
            diffs[d].0,
            f(&|o| o.won as u8 as f64) * 100.0,
            f(&|o| o.alive as u8 as f64) * 100.0,
            f(&|o| o.share5),
            f(&|o| o.share_end),
            f(&|o| o.rank_end as f64),
            f(&|o| o.minutes),
            f(&|o| o.over as u8 as f64) * 100.0,
            f(&|o| o.tribe_won as u8 as f64) * 100.0,
            f(&|o| o.nukes as f64),
        );
    }
}
