//! Ulusların stratejik silah kararları: SAM, silo ve fırlatma.

use pbattle_core::{Buildable, Game, NukeKind, PlayerId, UnitKind};

use crate::Profile;

/// Oyunun ilk dakikalarında kimse nükleer silaha yatırım yapmaz.
const NUCLEAR_AGE: u64 = 2_400;

/// Nükleer çağda pahalı yapılar yerine altın biriktirir: düşmanın silosu
/// varsa önce SAM, silosu yoksa silo + atom, varsa zorluğun bombası.
pub(crate) fn saving_for(game: &Game, id: PlayerId, prof: &Profile) -> f64 {
    if !game.rules.nukes || game.tick < NUCLEAR_AGE {
        return 0.0;
    }
    let Some(p) = game.player(id) else { return 0.0 };
    if p.built_cities < 2 {
        return 0.0;
    }
    if p.built_sams < wanted_sams(game, id) {
        return Buildable::SamLauncher.gold_cost(p.built_sams) * 1.2;
    }
    if prof.nukes == 0 {
        return 0.0;
    }
    if p.built_silos == 0 {
        return Buildable::MissileSilo.gold_cost(0) + NukeKind::Atom.cost();
    }
    match prof.nukes {
        1 => NukeKind::Atom.cost() * 2.0,
        _ => NukeKind::Hydrogen.cost() * 1.4,
    }
}

/// Düşmanın silosu varsa toprağa göre 1-3 SAM.
fn wanted_sams(game: &Game, id: PlayerId) -> u32 {
    let threat = game
        .units()
        .iter()
        .any(|u| u.kind == UnitKind::MissileSilo && u.owner != id && !game.allied(id, u.owner));
    if !threat {
        return 0;
    }
    let tiles = game.player(id).map_or(0, |p| p.tiles);
    (tiles / 6_000).clamp(1, 3).min(game.rules.max_sams)
}

/// Kurban kendisinden çok büyükse ya da ona saldırıyorsa.
fn urgent(game: &Game, id: PlayerId, victim: PlayerId) -> bool {
    let mine = game.player(id).map_or(0, |p| p.tiles) as f64;
    let theirs = game.player(victim).map_or(0, |p| p.tiles) as f64;
    theirs > mine * 1.5
        || game
            .attacks()
            .iter()
            .any(|a| a.attacker == victim && a.target == Some(id))
}

pub(crate) fn think(game: &mut Game, id: PlayerId, prof: &Profile) {
    if !game.rules.nukes || game.tick < NUCLEAR_AGE {
        return;
    }
    let Some(p) = game.player(id) else { return };
    let (gold, cities, silos, sams) = (p.gold, p.built_cities, p.built_silos, p.built_sams);
    let sam_cost = Buildable::SamLauncher.gold_cost(sams);
    if sams < wanted_sams(game, id)
        && cities >= 2
        && gold >= sam_cost * 1.2
        && let Some(t) = game.auto_build_tile(id, Buildable::SamLauncher)
    {
        let _ = game.build_at(id, Buildable::SamLauncher, t);
        return;
    }
    if prof.nukes == 0 {
        return;
    }
    let silo_cost = Buildable::MissileSilo.gold_cost(silos);
    if silos == 0
        && cities >= 2
        && gold >= silo_cost + NukeKind::Atom.cost()
        && let Some(t) = game.auto_build_tile(id, Buildable::MissileSilo)
    {
        let _ = game.build_at(id, Buildable::MissileSilo, t);
        return;
    }
    if game.ready_silos(id) == 0 {
        return;
    }
    let gold = game.player(id).map_or(0.0, |p| p.gold);
    let Some(victim) = pick_victim(game, id, prof) else {
        return;
    };
    let kind = if prof.nukes >= 3 && gold >= NukeKind::Mirv.cost() * 1.2 {
        NukeKind::Mirv
    } else if prof.nukes >= 2 && gold >= NukeKind::Hydrogen.cost() * 1.4 {
        NukeKind::Hydrogen
    } else if gold >= NukeKind::Atom.cost() * 2.0 && (prof.nukes == 1 || urgent(game, id, victim)) {
        // Zor ve üstü hidrojen için biriktirir; atomu yalnız acil durumda atar.
        NukeKind::Atom
    } else {
        return;
    };
    if let Some(t) = pick_target(game, id, victim, kind) {
        let _ = game.launch_nuke(id, kind, t);
    }
}

/// En tehlikeli düşman: toprağı en büyük olan, insan çarpanıyla.
fn pick_victim(game: &Game, id: PlayerId, prof: &Profile) -> Option<PlayerId> {
    let mine = game.player(id)?.tiles as f64;
    game.players()
        .iter()
        .filter(|p| {
            p.alive
                && p.id != id
                && p.kind != pbattle_core::PlayerKind::Bot
                && !game.allied(id, p.id)
                && !p.is_immune(game.tick)
        })
        .map(|p| {
            let bias = if p.kind == pbattle_core::PlayerKind::Human {
                1.0 / prof.human_bias
            } else {
                1.0
            };
            (p.id, p.tiles as f64 * bias)
        })
        .filter(|&(_, s)| s >= mine * 0.8)
        .max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)))
        .map(|(p, _)| p)
}

/// Kurbanın SAM menzili dışındaki şehirleri; yoksa toprağından bir kare.
/// Patlama kendi toprağına taşmamalı.
fn pick_target(game: &Game, id: PlayerId, victim: PlayerId, kind: NukeKind) -> Option<u32> {
    let w = game.map.width();
    let range2 = game.rules.sam_range * game.rules.sam_range;
    let covered = |t: u32| {
        kind.interceptable()
            && game.units().iter().any(|u| {
                u.kind == UnitKind::SamLauncher
                    && !u.is_under_construction()
                    && !game.allied(u.owner, id)
                    && u.owner != id
                    && {
                        let dx = (u.tile % w) as f32 - (t % w) as f32;
                        let dy = (u.tile / w) as f32 - (t / w) as f32;
                        dx * dx + dy * dy <= range2
                    }
            })
    };
    let (_, outer) = if kind == NukeKind::Mirv {
        (0.0, 8.0)
    } else {
        kind.radii()
    };
    let spills = |t: u32| {
        let r = outer as i64 + 2;
        let (cx, cy) = ((t % w) as i64, (t / w) as i64);
        // Seyrek örnekleme yeterli.
        (-r..=r).step_by(3).any(|dy| {
            (-r..=r).step_by(3).any(|dx| {
                let (x, y) = (cx + dx, cy + dy);
                x >= 0
                    && y >= 0
                    && (x as u32) < w
                    && (y as u32) < game.map.height()
                    && dx * dx + dy * dy <= r * r
                    && game.owner_at(game.map.idx(x as u32, y as u32)) == Some(id)
            })
        })
    };
    let mut cities: Vec<u32> = game
        .units()
        .iter()
        .filter(|u| u.owner == victim && u.kind == UnitKind::City)
        .map(|u| u.tile)
        .collect();
    cities.sort_unstable();
    if let Some(t) = cities.into_iter().find(|&t| !covered(t) && !spills(t)) {
        return Some(t);
    }
    // Şehir yoksa toprağının içinden seyrek bir aday.
    let tiles: Vec<u32> = game.tiles_of(victim).step_by(97).take(60).collect();
    tiles.into_iter().find(|&t| !covered(t) && !spills(t))
}
