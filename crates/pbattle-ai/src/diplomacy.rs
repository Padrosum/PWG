//! Ulusların diplomasi kararları: teklife cevap, uzatma, tehdit altında
//! müttefik arama, ambargo, müttefike yardım ve (zorluğa bağlı) ihanet.

use pbattle_core::{Game, PlayerId, PlayerKind};

use crate::Profile;

/// `me`, `other` ile ittifak ister mi: tutum, güç dengesi, ortak düşman,
/// mevcut müttefik sayısı ve öndeki ulusa yardım etmeme. Sonuç >0 ise evet.
pub fn alliance_score(
    game: &Game,
    me: PlayerId,
    other: PlayerId,
    prof: &Profile,
    renewal: bool,
) -> f64 {
    let (Some(a), Some(b)) = (game.player(me), game.player(other)) else {
        return -1.0;
    };
    if b.kind == PlayerKind::Bot || !b.alive {
        return -1.0;
    }
    let d = game.diplomacy();
    let mut score = d.opinion(me, other) as f64 / 100.0;
    // Güçlüyle dost olmak güvenlidir; zayıfı ise yutmak daha kârlı.
    let ratio = b.troops / a.troops.max(1.0);
    score += ((ratio - 1.0) * 0.25).clamp(-0.25, 0.3);
    // Ortak düşman: ikimize birden saldıran üçüncü biri.
    let attackers_of = |p: PlayerId| {
        game.attacks()
            .iter()
            .filter(move |x| x.target == Some(p))
            .map(|x| x.attacker)
    };
    if attackers_of(me).any(|x| x != other && attackers_of(other).any(|y| y == x)) {
        score += 0.3;
    }
    // Şu an ona saldırıyorsam ve kazanıyorsam bırakmam.
    if game
        .attacks()
        .iter()
        .any(|x| x.attacker == me && x.target == Some(other))
    {
        score -= 0.35;
    }
    score -= d.allies_of(me).count() as f64 * 0.15;
    if game.is_traitor(other) {
        score -= 0.6;
    }
    if other == game.human {
        // Zor uluslar insana karşı birleşir, kolaylar ona yakın durur.
        score -= 1.0 - prof.human_bias;
    }
    // Kazanmaya yakın olana yardım edilmez.
    let land = game.land_tiles().max(1) as f64;
    let lead = b.tiles as f64 / land / game.rules.win_land_ratio.max(0.01);
    if lead > 0.45 {
        score -= (lead - 0.45) * 2.0;
    }
    if renewal {
        score += 0.2;
    }
    score
}

pub fn think(game: &mut Game, id: PlayerId, prof: &Profile) {
    let Some(me) = game.player(id) else { return };
    let (troops, gold) = (me.troops, me.gold);
    let cap = game.max_troops(id);

    // 1. Gelen tekliflere cevap. Biraz zar: aynı durumda hep aynı cevap
    // verilmesin.
    let incoming: Vec<(PlayerId, bool)> = game
        .diplomacy()
        .requests_to(id)
        .map(|r| (r.from, r.renewal))
        .collect();
    for (from, renewal) in incoming {
        let noise = (game.rng.below(31) as f64 - 15.0) / 100.0;
        let yes = alliance_score(game, id, from, prof, renewal) + noise > 0.0;
        let _ = game.answer_alliance(id, from, yes);
    }

    let allies: Vec<PlayerId> = game.diplomacy().allies_of(id).collect();

    // 2. Biten ittifakı, hâlâ istiyorsa uzat.
    for &ally in &allies {
        let Some(al) = game.diplomacy().alliance(id, ally) else {
            continue;
        };
        let left = al.until.saturating_sub(game.tick);
        if left <= game.rules.alliance_renew_ticks
            && alliance_score(game, id, ally, prof, true) > 0.0
        {
            let _ = game.propose_alliance(id, ally);
        }
    }

    // 3. Güçlü bir saldırgan varsa komşulardan müttefik ara.
    let threat = game
        .attacks()
        .iter()
        .filter(|a| a.target == Some(id))
        .filter_map(|a| game.player(a.attacker))
        .filter(|p| p.troops > troops * 0.9)
        .map(|p| p.id)
        .next();
    let lonely = allies.is_empty() && game.rng.below(100) < 6;
    if (threat.is_some() || lonely) && allies.len() < game.rules.max_alliances as usize {
        let mut best: Option<(f64, PlayerId)> = None;
        let mut seen = Vec::new();
        for (other, _) in game.enemy_contacts(id) {
            if seen.contains(&other) || Some(other) == threat || game.allied(id, other) {
                continue;
            }
            seen.push(other);
            if game.diplomacy().request(id, other).is_some()
                || game.tick < game.diplomacy().cooldown(id, other)
            {
                continue;
            }
            let s = alliance_score(game, id, other, prof, false);
            if s > -0.1 && best.is_none_or(|(b, _)| s > b) {
                best = Some((s, other));
            }
        }
        if let Some((_, other)) = best {
            let _ = game.propose_alliance(id, other);
        }
    }

    // 4. Ambargo tutuma göre: çok kızınca ticareti keser, yatışınca açar.
    let n = game.players().len() as PlayerId;
    for other in 0..n {
        if other == id || !game.player(other).is_some_and(|p| p.alive) {
            continue;
        }
        let o = game.diplomacy().opinion(id, other);
        let on = game.diplomacy().embargoes(id, other);
        if !on && o < -45.0 {
            let _ = game.set_embargo(id, other, true);
        } else if on && o > -15.0 {
            let _ = game.set_embargo(id, other, false);
        }
    }

    // 5. Saldırı altındaki müttefike yardım.
    for &ally in &allies {
        let Some((ally_troops, ally_gold)) = game.player(ally).map(|a| (a.troops, a.gold)) else {
            continue;
        };
        let besieged = game.attacks().iter().any(|x| x.target == Some(ally));
        if !besieged || game.diplomacy().opinion(id, ally) < 15.0 {
            continue;
        }
        let ally_cap = game.max_troops(ally);
        if ally_troops < ally_cap * 0.35 && troops > cap * 0.6 {
            let _ = game.donate(id, ally, 0.0, troops * 0.1);
        }
        if gold > 1_500_000.0 && ally_gold < 100_000.0 {
            let _ = game.donate(id, ally, 150_000.0, 0.0);
        }
    }

    // 6. İhanet: zayıflamış, sevilmeyen, sınırdaş müttefike sırttan vurma.
    if prof.treachery <= 0.0 {
        return;
    }
    let contacts: Vec<PlayerId> = game
        .enemy_contacts(id)
        .into_iter()
        .map(|(o, _)| o)
        .collect();
    for &ally in &allies {
        let Some(al) = game.diplomacy().alliance(id, ally) else {
            continue;
        };
        if game.tick < al.since + 600 || !contacts.contains(&ally) {
            continue;
        }
        let Some(a) = game.player(ally) else { continue };
        let weak = a.troops < troops * prof.treachery;
        // Zalim uluslar dostluğu daha kolay çiğner.
        let cold = (game.diplomacy().opinion(id, ally) as f64) < 35.0 + prof.treachery * 60.0;
        if weak && cold && troops > cap * 0.2 && game.rng.below(100) < 12 {
            if game.betray(id, ally).is_ok() {
                let _ = game.attack_toward(id, Some(ally), prof.ratio + 0.15, None);
            }
            return;
        }
    }
}
