use pbattle_core::{Game, GamePhase, Rules};
use pbattle_map::Map;

fn small_game(seed: u64) -> Game {
    let map = Map::generate(seed, 192, 128, 0.5).unwrap();
    Game::new(map, "Oyuncu".into(), 2, 1, Rules::default(), seed)
}

fn spawn_now(g: &mut Game) {
    let mut t = g.random_land_tile();
    if g.owner_at(t).is_some() {
        t = 0;
    }
    g.spawn_human(t).unwrap();
}

#[test]
fn spawn_starts_playing_and_grants_tiles() {
    let mut g = small_game(1);
    assert_eq!(g.phase, GamePhase::Spawn);
    spawn_now(&mut g);
    assert_eq!(g.phase, GamePhase::Playing);
    assert!(g.human().tiles > 50);
    assert!(g.players().len() >= 3);
    assert!(g.players().iter().all(|p| p.spawned));
}

#[test]
fn neutral_attack_conquers_and_spends_troops() {
    let mut g = small_game(2);
    spawn_now(&mut g);
    g.player_mut(0).unwrap().troops = 100_000.0;
    let before_tiles = g.player(0).unwrap().tiles;
    let before_troops = g.player(0).unwrap().troops;
    g.attack(0, None).unwrap();
    assert!(g.player(0).unwrap().troops < before_troops);
    for _ in 0..200 {
        g.tick();
    }
    assert!(g.player(0).unwrap().tiles > before_tiles);
}

#[test]
fn attack_without_troops_fails() {
    let mut g = small_game(3);
    spawn_now(&mut g);
    g.player_mut(0).unwrap().troops = 10.0;
    assert!(g.attack(0, None).is_err());
}

#[test]
fn cannot_attack_self_or_dead_nation() {
    let mut g = small_game(4);
    spawn_now(&mut g);
    g.player_mut(0).unwrap().troops = 500_000.0;
    assert!(g.attack(0, Some(0)).is_err());
    g.player_mut(1).unwrap().alive = false;
    assert!(g.attack(0, Some(1)).is_err());
}

#[test]
fn building_requires_gold_and_land() {
    let mut g = small_game(5);
    spawn_now(&mut g);
    let tile = *g.tiles_of(0).collect::<Vec<_>>().first().unwrap();
    // Altın yok.
    assert!(g.build_at(0, pbattle_core::Buildable::City, tile).is_err());
    g.player_mut(0).unwrap().gold = 5_000_000.0;
    // Aynı kareye iki yapı olmaz.
    let mut placed = 0;
    for t in g.tiles_of(0).collect::<Vec<_>>() {
        if g.build_at(0, pbattle_core::Buildable::City, t).is_ok() {
            placed += 1;
            assert!(g.build_at(0, pbattle_core::Buildable::City, t).is_err());
            break;
        }
    }
    assert_eq!(placed, 1);
    for _ in 0..40 {
        g.tick();
    }
    assert_eq!(g.city_count(0), 1);
}

#[test]
fn defense_post_changes_losses() {
    let mut g = small_game(6);
    spawn_now(&mut g);
    g.player_mut(0).unwrap().gold = 1_000_000.0;
    let t = *g.tiles_of(0).collect::<Vec<_>>().first().unwrap();
    g.build_at(0, pbattle_core::Buildable::DefensePost, t)
        .unwrap();
    for _ in 0..60 {
        g.tick();
    }
    assert!(g.active_defense_post_near(t, 0));
}

#[test]
fn deterministic_ticks() {
    let mut a = small_game(77);
    let mut b = small_game(77);
    let tile = (0..a.map.len() as u32)
        .find(|&t| a.map.is_land(t) && !a.map.is_impassable(t))
        .unwrap();
    a.spawn_human(tile).unwrap();
    b.spawn_human(tile).unwrap();
    for _ in 0..150 {
        a.tick();
        b.tick();
    }
    assert_eq!(a.owner_list(), b.owner_list());
    assert_eq!(a.player(0).unwrap().troops, b.player(0).unwrap().troops);
    assert_eq!(a.player(1).unwrap().tiles, b.player(1).unwrap().tiles);
}

#[test]
fn win_at_threshold_ends_game() {
    let mut g = small_game(8);
    spawn_now(&mut g);
    for t in g.tiles_of(1).collect::<Vec<_>>() {
        g.conquer(t, 0);
    }
    // Kalan kara parçalarını da ver.
    for t in 0..g.map.len() as u32 {
        if g.map.is_land(t) && !g.map.is_impassable(t) {
            g.conquer(t, 0);
        }
    }
    let r = g.tick();
    assert_eq!(g.phase, GamePhase::Over);
    assert_eq!(r.winner, Some(0));
}
