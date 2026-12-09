//! Diplomasi ve ekonomi ölçümü: yapay zekâ oyununda olay sayıları ve gelir.
//! `cargo run --release -p pbattle-ai --example diplo_lab -- [tohum] [dakika] [zorluk 0-3] [takım 0-4] [genişlik]`

use pbattle_core::{Difficulty, DiploEvent, Game, GamePhase, Rules};
use pbattle_map::Map;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let seed: u64 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(11);
    let minutes: u32 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(5);
    let difficulty = match args.get(3).map(String::as_str) {
        Some("0") => Difficulty::Easy,
        Some("2") => Difficulty::Hard,
        Some("3") => Difficulty::Brutal,
        _ => Difficulty::Normal,
    };
    let width: u32 = args.get(5).and_then(|s| s.parse().ok()).unwrap_or(512);
    let map = Map::generate(seed, width, width * 5 / 8, 0.42).unwrap();
    let teams: u8 = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(0);
    let rules = Rules {
        difficulty,
        teams,
        ..Rules::default()
    };
    let mut g = Game::new(map, "Oyuncu".into(), 8, 3, rules, seed);
    let t = g.random_land_tile();
    g.spawn_human(t).unwrap();
    let (
        mut req,
        mut formed,
        mut renew,
        mut rej,
        mut exp,
        mut betray,
        mut emb,
        mut gifts,
        mut trades,
        mut sunk,
    ) = (0, 0, 0, 0, 0, 0, 0, 0, 0, 0);
    let mut trade_gold = 0.0;
    let (mut launched, mut intercepted, mut hits, mut nuked_tiles) = (0, 0, 0, 0u32);
    let ticks = minutes * 600;
    for i in 0..ticks {
        g.tick();
        pbattle_ai::think(&mut g);
        for e in g.take_events() {
            match e {
                DiploEvent::Requested { .. } => req += 1,
                DiploEvent::Formed { renewal, .. } => {
                    if renewal {
                        renew += 1
                    } else {
                        formed += 1
                    }
                }
                DiploEvent::Rejected { .. } => rej += 1,
                DiploEvent::Expired { .. } => exp += 1,
                DiploEvent::Betrayed { .. } => betray += 1,
                DiploEvent::Embargo { active: true, .. } => emb += 1,
                DiploEvent::Embargo { .. } => {}
                DiploEvent::Gift { .. } => gifts += 1,
                DiploEvent::TradeArrived { gold, .. } => {
                    trades += 1;
                    trade_gold += gold
                }
                DiploEvent::TradeSunk { .. } => sunk += 1,
                DiploEvent::NukeLaunched { owner, kind, .. } => {
                    println!(
                        "  {} sn: {} fırlattı: {}",
                        g.tick / 10,
                        g.player(owner).unwrap().name,
                        kind.name()
                    );
                    launched += 1
                }
                DiploEvent::NukeIntercepted { .. } => intercepted += 1,
                DiploEvent::NukeHit { tiles, .. } => {
                    hits += 1;
                    nuked_tiles += tiles
                }
            }
        }
        if (i + 1) % 600 == 0 {
            let alive = g.players().iter().filter(|p| p.alive).count();
            println!(
                "{} dk: canlı {alive}, ittifak {}, ticaret gemisi {}",
                (i + 1) / 600,
                g.diplomacy().alliances.len(),
                g.ships().iter().filter(|s| s.is_trade()).count()
            );
        }
        if g.phase == GamePhase::Over {
            let names: Vec<String> = g
                .winners()
                .iter()
                .filter_map(|&p| g.player(p))
                .map(|p| format!("{} ({:?})", p.name, p.team))
                .collect();
            println!("oyun bitti: {} tick, kazanan {}", g.tick, names.join(", "));
            break;
        }
    }
    println!(
        "teklif {req}, kuruldu {formed}, uzatma {renew}, ret {rej}, süre doldu {exp}, ihanet {betray}, ambargo {emb}, bağış {gifts}"
    );
    println!(
        "nükleer: {launched} fırlatma, {intercepted} önleme, {hits} isabet, {nuked_tiles} kare silindi"
    );
    println!(
        "ticaret: {trades} sefer, sefer başı {:.0} altın; batırılan {sunk}",
        trade_gold / trades.max(1) as f64
    );
    let mut ps: Vec<_> = g.players().iter().filter(|p| p.alive).collect();
    ps.sort_by_key(|p| std::cmp::Reverse(p.tiles));
    for p in ps.iter().take(6) {
        let inc = g.income(p.id);
        println!(
            "{:<12} kare {:>6} altın {:>9.0} gelir/tick taban {:.0} toprak {:.0} liman {:.0} maden {:.0} nehir {:.0} ticaret {:.0} (toplam ticaret {:.0})",
            p.name,
            p.tiles,
            p.gold,
            inc.base,
            inc.land,
            inc.ports,
            inc.mines,
            inc.rivers,
            inc.trade,
            p.trade_total
        );
    }
}
