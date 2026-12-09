//! Ekran görüntüsü için oyun ortası kaydı: insan da yapay zekâyla oynar,
//! birkaç dakika sonra kayıt yazılır. `--load <dosya> --diplo` ile açılır.
//!
//! `cargo run --release -p pbattle-app --example showcase -- <dosya> [tohum] [dakika]`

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
