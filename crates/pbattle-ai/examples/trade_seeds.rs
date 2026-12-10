//! Birkaç tohumda ittifak ve ticaret sayısı (denge karşılaştırması için).
use pbattle_core::{Difficulty, DiploEvent, Game, GamePhase, Rules};
use pbattle_map::Map;
fn main() {
    let mut total = 0;
    for seed in 20..30u64 {
        let map = Map::generate(seed, 512, 320, 0.42).unwrap();
        let rules = Rules {
            difficulty: Difficulty::Hard,
            ..Rules::default()
        };
        let mut g = Game::new(map, "Oyuncu".into(), 8, 3, rules, seed);
        let t = g.random_land_tile();
        g.spawn_human(t).unwrap();
        let (mut formed, mut trades) = (0, 0);
        for _ in 0..3000 {
            g.tick();
            pbattle_ai::think(&mut g);
            for e in g.take_events() {
                match e {
                    DiploEvent::Formed { .. } => formed += 1,
                    DiploEvent::TradeArrived { .. } => trades += 1,
                    _ => {}
                }
            }
            if g.phase == GamePhase::Over {
                break;
            }
        }
        let ports: u32 = g.players().iter().map(|p| g.port_count(p.id)).sum();
        println!("tohum {seed}: ittifak {formed}, ticaret {trades}, liman {ports}");
        total += trades;
    }
    println!("toplam ticaret {total}");
}
