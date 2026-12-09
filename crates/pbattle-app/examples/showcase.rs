//! Ekran görüntüsü için oyun ortası kaydı: insan da yapay zekâyla oynar,
//! birkaç dakika sonra kayıt yazılır. `--load <dosya> --diplo` ile açılır.
//!
//! `cargo run --release -p pbattle-app --example showcase -- <dosya> [tohum] [dakika] [nukleer]`
//! `nukleer`: insan iki silo kurar; biri patlamış, biri uçan bomba bırakır.

use pbattle_core::{Difficulty, Game, GamePhase, PlayerKind, Rules};
use pbattle_map::{GenOptions, Map};

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let out = args
        .get(1)
        .cloned()
        .unwrap_or_else(|| "showcase.ron".into());
    let seed: u64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(2026);
    let minutes: u64 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(4);
    let opts = GenOptions {
        land_ratio: 0.42,
        ..GenOptions::default()
    };
    let map = Map::generate_with(seed, 1024, 640, &opts)?;
    let rules = Rules {
        difficulty: Difficulty::Normal,
        ..Rules::default()
    };
    let mut g = Game::new(map, "Komutan".into(), 10, 3, rules, seed);
    let t = g.random_land_tile();
    g.spawn_human(t)?;
    // İnsan da yapay zekâyla oynasın; kayıttan önce geri alınır.
    g.player_mut(0).unwrap().kind = PlayerKind::Nation;
    for _ in 0..minutes * 600 {
        g.tick();
        pbattle_ai::think(&mut g);
        g.take_events();
        if g.phase == GamePhase::Over {
            break;
        }
    }
    g.player_mut(0).unwrap().kind = PlayerKind::Human;
    // Diplomasi kartında görünsün: müttefiki yoksa sınırdaş bir ulusla kur.
    if g.diplomacy().allies_of(0).next().is_none()
        && let Some(o) = g
            .enemy_contacts(0)
            .into_iter()
            .map(|(o, _)| o)
            .find(|&o| g.player(o).is_some_and(|p| p.kind == PlayerKind::Nation))
    {
        let _ = g.propose_alliance(0, o);
        let _ = g.answer_alliance(o, 0, true);
    }
    if args.get(4).is_some_and(|a| a == "nukleer") {
        nuclear_scene(&mut g);
    }
    let me = g.player(0).unwrap();
    println!(
        "{}: {} kare, {} asker, müttefik {:?}, ticaret gemisi {}",
        out,
        me.tiles,
        me.troops as u64,
        g.diplomacy().allies_of(0).collect::<Vec<_>>(),
        g.ships().iter().filter(|s| s.is_trade()).count()
    );
    std::fs::write(&out, ron::ser::to_string(&g)?)?;
    Ok(())
}

/// Patlamış bir atom (serpinti) ve yolda bir hidrojen bombası.
fn nuclear_scene(g: &mut Game) {
    use pbattle_core::{Buildable, NukeKind};
    g.player_mut(0).unwrap().gold = 20_000_000.0;
    for _ in 0..2 {
        if let Some(t) = g.auto_build_tile(0, Buildable::MissileSilo) {
            let _ = g.build_at(0, Buildable::MissileSilo, t);
        }
    }
    for _ in 0..g.rules.silo_build_ticks + 2 {
        g.tick();
        g.take_events();
    }
    // En büyük düşmanın iki şehri ya da toprağı.
    let victim = g
        .players()
        .iter()
        .filter(|p| p.alive && p.id != 0 && p.kind == PlayerKind::Nation && !g.allied(0, p.id))
        .max_by_key(|p| p.tiles)
        .map(|p| p.id)
        .unwrap();
    // Atom: insanın merkezine en yakın düşman karesi (açılışta ekranda görünsün).
    let (mut sx, mut sy, mut n) = (0u64, 0u64, 0u64);
    for t in g.tiles_of(0) {
        sx += g.map.x(t) as u64;
        sy += g.map.y(t) as u64;
        n += 1;
    }
    let (cx, cy) = ((sx / n.max(1)) as i64, (sy / n.max(1)) as i64);
    let near = (0..g.map.len() as u32)
        .filter(|&t| g.owner_at(t).is_some_and(|o| o != 0 && !g.allied(0, o)))
        .min_by_key(|&t| {
            let dx = g.map.x(t) as i64 - cx;
            let dy = g.map.y(t) as i64 - cy;
            dx * dx + dy * dy
        })
        .unwrap();
    let far = g
        .tiles_of(victim)
        .nth(g.player(victim).unwrap().tiles as usize / 2)
        .unwrap();
    let targets = [near, far];
    g.launch_nuke(0, NukeKind::Atom, targets[0]).unwrap();
    while !g.nukes().is_empty() {
        g.tick();
        g.take_events();
    }
    for _ in 0..g.rules.silo_cooldown_ticks {
        g.tick();
        g.take_events();
    }
    g.launch_nuke(0, NukeKind::Hydrogen, targets[1]).unwrap();
    for _ in 0..25 {
        g.tick();
        g.take_events();
    }
    println!(
        "serpinti {} kare, uçan {}",
        g.fallout_bytes().iter().filter(|&&b| b > 0).count(),
        g.nukes().len()
    );
}
