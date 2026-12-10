//! Yapay zekâyla uçtan uca oyun: harita dolmalı, cepheler dallanmamalı.

use pwg_core::{Game, GamePhase, Rules};
use pwg_map::Map;

fn run(seed: u64, ticks: u32) -> Game {
    let map = Map::generate(seed, 512, 320, 0.42).unwrap();
    let mut g = Game::new(map, "Oyuncu".into(), 8, 3, Rules::default(), seed);
    let t = g.random_land_tile();
    g.spawn_human(t).unwrap();
    for _ in 0..ticks {
        g.tick();
        pwg_ai::think(&mut g);
        if g.phase == GamePhase::Over {
            break;
        }
    }
    g
}

#[test]
fn nations_expand_and_fill_the_map() {
    let g = run(11, 1800); // 3 dakika
    let stats = g.stats();
    let owned = stats.owned_tiles as f64 / stats.land_tiles as f64;
    assert!(
        owned > 0.5,
        "3 dakikada kara yalnızca %{:.0} doldu",
        owned * 100.0
    );
    let grown = g.players().iter().filter(|p| p.tiles > 2_000).count();
    assert!(grown >= 4, "yalnızca {grown} ulus büyüdü");
}

#[test]
fn fronts_stay_compact() {
    let g = run(12, 600);
    // Dallanan cephede sınır karesi oranı çok yüksek olur.
    for p in g.players().iter().filter(|p| p.alive && p.tiles > 3_000) {
        let border = g.border_tiles_of(p.id).count() as f64;
        let ratio = border / p.tiles as f64;
        assert!(ratio < 0.25, "{} için sınır oranı {ratio:.2}", p.name);
    }
}

#[test]
fn ai_game_is_deterministic() {
    let a = run(13, 400);
    let b = run(13, 400);
    assert_eq!(a.owner_list(), b.owner_list());
    assert_eq!(a.ships().len(), b.ships().len());
}

#[test]
fn ai_builds_ports_warships_and_invades_across_sea() {
    // İki ayrı ada: batı adasında yapay zekâ, doğu adası boş.
    let w = 128u32;
    let h = 80u32;
    let mut data = vec![pwg_map::OCEAN_BIT | 6; (w * h) as usize];
    for y in 12..68 {
        for x in 10..46 {
            data[(y * w + x) as usize] = pwg_map::LAND_BIT | 4;
        }
        for x in 82..118 {
            data[(y * w + x) as usize] = pwg_map::LAND_BIT | 4;
        }
    }
    let map = Map::from_terrain(w, h, data).unwrap();
    // Zafer eşiği kapalı: yapay zekâ adayı hızla alıp oyunu erken bitirmesin.
    let rules = Rules {
        win_land_ratio: 2.0,
        ..Rules::default()
    };
    let mut g = Game::new(map, "Oyuncu".into(), 1, 0, rules, 77);
    // İnsan oyuncu batı adasının kuzeyinde, AI güneyinde olsun; sonra AI'a batı adasını ve altın verelim.
    g.spawn_human(g.map.idx(18, 18)).unwrap();
    for y in 26..68 {
        for x in 10..46 {
            g.conquer(g.map.idx(x, y), 1);
        }
    }
    // İnsan oyuncuyu uzak tutmak için doğu adasının küçük köşesine değil, AI'a liman ve çıkarma alanı bırak.
    g.player_mut(1).unwrap().gold = 3_000_000.0;
    g.player_mut(1).unwrap().troops = 120_000.0;
    g.player_mut(1).unwrap().built_cities = 1;
    // Test deniz davranışını ölçer: insan oyuncu elenip oyunu erken bitirmesin.
    g.player_mut(0).unwrap().immunity_until = u64::MAX;

    let mut saw_warship = false;
    let mut saw_port = false;
    for _ in 0..300 {
        g.tick();
        pwg_ai::think(&mut g);
        if g.port_count(1) > 0 {
            saw_port = true;
        }
        if g.warship_count(1) > 0 {
            saw_warship = true;
        }
    }

    assert!(saw_port, "AI liman kurmalı");
    assert!(saw_warship, "AI limandan savaş gemisi çıkarmalı");
    let east_by_ai = (12..68)
        .flat_map(|y| (82..118).map(move |x| (x, y)))
        .filter(|&(x, y)| g.owner_at(g.map.idx(x, y)) == Some(1))
        .count();
    assert!(east_by_ai > 0, "AI deniz taşıtıyla doğu adasına çıkmalı");
}

fn run_at(seed: u64, ticks: u32, difficulty: pwg_core::Difficulty) -> Game {
    let map = Map::generate(seed, 512, 320, 0.42).unwrap();
    let rules = Rules {
        difficulty,
        win_land_ratio: 2.0,
        ..Rules::default()
    };
    let mut g = Game::new(map, "Oyuncu".into(), 8, 3, rules, seed);
    let t = g.random_land_tile();
    g.spawn_human(t).unwrap();
    for _ in 0..ticks {
        g.tick();
        pwg_ai::think(&mut g);
    }
    g
}

#[test]
fn harder_difficulty_plays_harder() {
    use pwg_core::{Difficulty, PlayerKind};
    // Hiç oynamayan bir insan oyuncu ve üç tohum: zorluk arttıkça en büyük
    // ulus daha çok toprak toplamalı, boş duran insan daha az toprakla kalmalı.
    // Ölçülen (8 Aralık 2026): en büyük ulus kolay 45k, normal 59k, zor 67k,
    // acımasız 80k kare; insan yalnız acımasızda silinir.
    let mut summary = Vec::new();
    for d in Difficulty::ALL {
        let mut human = 0u32;
        let mut biggest = 0u32;
        for seed in [21, 22, 23] {
            let g = run_at(seed, 1500, d);
            human += g
                .player(g.human)
                .map_or(0, |p| if p.alive { p.tiles } else { 0 });
            biggest += g
                .players()
                .iter()
                .filter(|p| p.kind == PlayerKind::Nation)
                .map(|p| p.tiles)
                .max()
                .unwrap_or(0);
        }
        summary.push((d, human, biggest));
    }
    eprintln!("{summary:?}");
    let (_, easy_human, easy_big) = summary[0];
    let (_, brutal_human, brutal_big) = summary[3];
    assert!(brutal_big > easy_big, "{summary:?}");
    assert!(brutal_human <= easy_human, "{summary:?}");
}

#[test]
fn nations_ally_and_trade() {
    use pwg_core::{Difficulty, DiploEvent};
    // Zor: ihanet de görülebilsin. Tek tohum kırılgan: kural ya da denge
    // değişince oyunlar ayrışır ve tek oyunun ticareti 0 ile 25 arasında
    // oynar (`examples/trade_seeds`). Bu yüzden beş tohumun toplamına bakılır.
    let (mut formed, mut trades) = (0, 0);
    for seed in 20..25u64 {
        let map = Map::generate(seed, 512, 320, 0.42).unwrap();
        let rules = Rules {
            difficulty: Difficulty::Hard,
            ..Rules::default()
        };
        let mut g = Game::new(map, "Oyuncu".into(), 8, 3, rules, seed);
        let t = g.random_land_tile();
        g.spawn_human(t).unwrap();
        for _ in 0..3000 {
            g.tick();
            pwg_ai::think(&mut g);
            for e in g.take_events() {
                match e {
                    DiploEvent::Formed { .. } => formed += 1,
                    DiploEvent::TradeArrived { .. } => trades += 1,
                    _ => {}
                }
            }
            // Müttefikler birbirine asla saldırmaz.
            for a in g.attacks() {
                if let Some(t) = a.target {
                    assert!(!g.allied(a.attacker, t), "müttefike saldırı");
                }
            }
            if g.phase == GamePhase::Over {
                break;
            }
        }
    }
    assert!(formed >= 5, "beş oyunda yalnız {formed} ittifak kuruldu");
    assert!(
        trades >= 20,
        "beş oyunda yalnız {trades} ticaret seferi vardı"
    );
}

#[test]
fn replay_reproduces_a_played_game() {
    use pwg_core::{Buildable, Command, Replay};
    let map = Map::generate(21, 384, 256, 0.42).unwrap();
    let mut g = Game::new(map, "Oyuncu".into(), 6, 2, Rules::default(), 21);
    let mut rec = Replay::new(g.clone());
    // Oyuncunun eylemleri: doğ, sonra aralıklarla saldır ve şehir kur.
    let try_cmd = |g: &mut Game, rec: &mut Replay, cmd: Command| {
        if g.apply(&cmd).is_ok() {
            rec.record(g.tick, cmd);
        }
    };
    let spawn = (0..g.map.len() as u32)
        .find(|&t| g.is_conquerable(t) && g.owner_at(t).is_none())
        .unwrap();
    try_cmd(&mut g, &mut rec, Command::Spawn { tile: spawn });
    for i in 0..900u32 {
        g.tick();
        pwg_ai::think(&mut g);
        if i % 60 == 10 {
            let ratio = 0.2 + (i % 3) as f64 * 0.1;
            try_cmd(
                &mut g,
                &mut rec,
                Command::Attack {
                    target: None,
                    ratio,
                    focus: None,
                },
            );
        }
        let city = g.tiles_of(g.human).nth(i as usize % 7);
        if i % 150 == 70
            && let Some(t) = city
        {
            try_cmd(
                &mut g,
                &mut rec,
                Command::Build {
                    what: Buildable::City,
                    tile: t,
                },
            );
        }
        if g.phase == GamePhase::Over {
            break;
        }
    }
    assert!(
        rec.commands.len() >= 5,
        "yalnız {} komut",
        rec.commands.len()
    );

    // Kayıt dosyasından geçir, sonra baştan oynat.
    let text = ron::to_string(&rec).unwrap();
    let back: Replay = ron::from_str(&text).unwrap();
    let mut cur = back.cursor();
    let mut r = back.start.clone();
    while r.tick < g.tick {
        assert!(
            cur.apply_pending(&mut r),
            "tekrar {}. tick'te ayrıştı",
            r.tick
        );
        r.tick();
        pwg_ai::think(&mut r);
    }
    assert!(cur.done());
    assert_eq!(r.owner_list(), g.owner_list());
    for (a, b) in r.players().iter().zip(g.players()) {
        assert_eq!(a.tiles, b.tiles, "{}", a.name);
        assert_eq!(a.troops.to_bits(), b.troops.to_bits(), "{}", a.name);
    }
}
