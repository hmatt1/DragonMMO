//! Opponents, bites, snaps, and fire that hits somebody.

use dragon_core::glam::{DVec3, Quat, Vec3};
use flight::anatomy::{ADULT, HATCHLING, size_of};
use protocol::Command;
use protocol::combat::Bite;

use crate::play::Play;
use crate::scenarios::{AGES, PASTURES, SEA, Scenario, circle, new, seconds};
use crate::setup::Tuned;

pub const SCENARIOS: &[Scenario] = &[
    new("duel-in-the-air-adults", 60, |p, t| duel(p, t, [ADULT, ADULT], "meadow", 120.0)),
    new("duel-in-the-air-with-a-smaller-one", 60, |p, t| duel(p, t, [ADULT, 0.36 * ADULT], "plateau", 90.0)),
    new("duel-in-the-air-with-a-larger-one", 60, |p, t| duel(p, t, [0.25 * ADULT, ADULT], "cliffs", 80.0)),
    new("duel-in-the-air-hatchlings", 60, |p, t| duel(p, t, [HATCHLING, HATCHLING], "summit", 60.0)),
    new("duel-on-the-ground-hatchling", 60, |p, t| duel(p, t, [HATCHLING, HATCHLING], "meadow", 1.0)),
    new("duel-on-the-ground-adult", 60, |p, t| duel(p, t, [ADULT, 0.5 * ADULT], "plateau", 1.0)),
    new("duel-standing-still-hatchling", 90, |p, t| duel_standing(p, t, [HATCHLING, 0.5 * ADULT], "meadow")),
    new("duel-standing-still-adult", 60, |p, t| duel_standing(p, t, [ADULT, ADULT], "beach")),
    new("duel-in-the-cave", 60, duel_in_the_cave),
    new("duel-in-the-lake", 60, duel_in_the_lake),
    new("duel-fleeing-adult", 60, |p, t| duel_fleeing(p, t, [ADULT, ADULT])),
    new("duel-fleeing-hatchling", 60, |p, t| duel_fleeing(p, t, [HATCHLING, ADULT])),
    new("minds-adults", 60, |p, t| minds(p, t, [ADULT, ADULT], "meadow", 120.0)),
    new("minds-adult-and-subadult", 60, |p, t| minds(p, t, [ADULT, 0.5 * ADULT], "cliffs", 100.0)),
    new("minds-juvenile-and-adult", 60, |p, t| minds(p, t, [0.25 * ADULT, ADULT], "plateau", 80.0)),
    new("minds-hatchlings", 60, |p, t| minds(p, t, [HATCHLING, HATCHLING], "summit", 60.0)),
    new("minds-from-the-ground", 60, |p, t| minds(p, t, [0.5 * ADULT, 0.5 * ADULT], "meadow", 1.0)),
    new("minds-with-fire", 90, minds_with_fire),
    new("mind-on-and-off", 60, mind_on_and_off),
    new("opponent-sent-away", 60, opponent_sent_away),
    new("opponent-without-a-foe", 60, opponent_without_a_foe),
    new("loser-gives-up-leaves-and-heals", 240, loser_leaves),
    new("player-gives-up-and-heals", 180, player_gives_up),
    new("several-opponents", 90, several_opponents),
    new("several-opponents-and-players", 60, several_players),
    new("fight-saved-at-every-moment", 60, fight_saved),
    new("tuned-in-a-fight", 90, tuned_in_a_fight),
    new("bites-on-the-ground-hatchlings", 60, |p, t| bites_on_the_ground(p, t, [HATCHLING, HATCHLING])),
    new("bites-on-the-ground-adults", 60, |p, t| bites_on_the_ground(p, t, [ADULT, 0.5 * ADULT])),
    new("bites-at-nothing", 40, bites_at_nothing),
    new("snaps-hatchling", 50, |p, t| snaps(p, t, 0)),
    new("snaps-juvenile", 50, |p, t| snaps(p, t, 1)),
    new("snaps-adult", 50, |p, t| snaps(p, t, 3)),
    new("two-players-in-the-air", 90, |p, t| two_players(p, t, [ADULT, ADULT])),
    new("two-young-players-in-the-air", 90, |p, t| two_players(p, t, [HATCHLING, 0.25 * ADULT])),
    new("fire-hits-another-one", 60, fire_hits),
    new("fire-in-the-air", 60, fire_in_the_air),
    new("water-puts-fire-out", 40, water_puts_it_out),
    new("forty-dragons", 20, forty_dragons),
];

/// Joins, and calls an opponent a second later.
fn call(play: &mut Play, tick: u32, [own, other]: [f32; 2], place: &str, high: f64) {
    if tick == 0 {
        play.join(1, own, play.over(place, high));
        play.steer(1, circle(0.7, 0.0), if high > 5.0 { 1.0 } else { 0.0 }, 0.0, false);
    }
    if tick == 60 {
        play.send(1, Command::Duel(Some(other)));
    }
}

/// Flies or walks at the opponent all the time and bites, dodges now and then, and breathes fire at it.
fn duel(play: &mut Play, tick: u32, masses: [f32; 2], place: &str, high: f64) {
    call(play, tick, masses, place, high);
    let Some((foe, bite)) = play.foe(1).map(|foe| (foe.id, foe.fight.bite)) else { return };
    play.attack(1, foe);
    if tick.is_multiple_of(200) || (bite == Bite::Winds && tick.is_multiple_of(7)) {
        let way = Vec3::new(play.random() - 0.5, play.random() - 0.5, play.random() - 0.5);
        play.send(1, Command::Snap(way));
    }
    play.send(1, Command::Breathe(tick % 900 > 700));
}

/// Only looks at it, and bites in the second half.
fn duel_standing(play: &mut Play, tick: u32, masses: [f32; 2], place: &str) {
    call(play, tick, masses, place, 1.0);
    let Some(foe) = play.foe(1).map(|foe| foe.pose.position) else { return };
    let to = play.to(1, foe);
    play.steer(1, to, 0.0, 0.0, false);
    if tick > 1800 {
        play.send(1, Command::Bite(to.length() < 12.0));
    }
}

/// Calls one from the nest, which waits outside, and comes out to it later.
fn duel_in_the_cave(play: &mut Play, tick: u32) {
    if tick == 0 {
        play.join(1, HATCHLING, play.place("nest") + DVec3::Y);
    }
    if tick == 60 {
        play.send(1, Command::Duel(Some(HATCHLING)));
    }
    let out = play.world.island.info.cave.out;
    if tick < 1200 {
        play.steer(1, out, 0.0, 0.0, false);
    } else if tick < 1700 {
        play.steer(1, out, 1.0, if tick > 1500 { 1.0 } else { 0.0 }, true);
    } else if let Some(foe) = play.foe(1).map(|foe| foe.id) {
        play.attack(1, foe);
    }
}

/// Nobody attacks a swimmer. In the second half it leaps out.
fn duel_in_the_lake(play: &mut Play, tick: u32) {
    if tick == 0 {
        play.join(1, 0.5 * ADULT, play.lake());
    }
    if tick == 120 {
        play.send(1, Command::Duel(Some(0.5 * ADULT)));
    }
    play.steer(1, circle(0.1 * seconds(tick), 0.1), 1.0, if tick > 1800 { 1.0 } else { 0.0 }, false);
}

/// Circles until it is close, and then flies away from it with all its strength.
fn duel_fleeing(play: &mut Play, tick: u32, masses: [f32; 2]) {
    call(play, tick, masses, "meadow", 160.0);
    let Some(foe) = play.foe(1).map(|foe| foe.pose.position) else { return };
    let to = play.to(1, foe);
    play.done |= tick > 300 && to.length() < 25.0;
    if play.done {
        play.steer(1, -to.with_y(0.0), 1.0, 0.0, true);
    } else {
        play.steer(1, circle(0.3 * seconds(tick), 0.05), 1.0, 0.0, false);
    }
}

fn minds(play: &mut Play, tick: u32, masses: [f32; 2], place: &str, high: f64) {
    call(play, tick, masses, place, high);
    if tick == 60 {
        play.send(1, Command::Auto(true));
    }
}

fn minds_with_fire(play: &mut Play, tick: u32) {
    minds(play, tick, [0.5 * ADULT, 0.5 * ADULT], "plateau", 120.0);
    play.send(1, Command::Breathe(tick % 300 > 150));
}

/// Without an opponent it glides around first.
fn mind_on_and_off(play: &mut Play, tick: u32) {
    call(play, tick, [ADULT, ADULT], "cliffs", 90.0);
    match tick {
        10 | 1200 | 2400 | 2401 => play.send(1, Command::Auto(true)),
        50 | 900 | 1800 => play.send(1, Command::Auto(false)),
        3000 => [Command::Auto(false), Command::Auto(true)].into_iter().for_each(|one| play.send(1, one)),
        _ => {}
    }
}

/// Opponents come and are sent away again, in all the ways there are.
fn opponent_sent_away(play: &mut Play, tick: u32) {
    call(play, tick, [ADULT, ADULT], "meadow", 100.0);
    match tick {
        900 | 1500 | 2400 => play.send(1, Command::Duel(None)),
        1200 => [None, Some(HATCHLING)].into_iter().for_each(|one| play.send(1, Command::Duel(one))),
        1800 => play.send(1, Command::Duel(Some(0.7 * ADULT))),
        2100 => play.send(1, Command::Duel(Some(0.3 * ADULT))),
        2700 => play.send(1, Command::Duel(Some(ADULT))),
        3000 => play.send(1, Command::Duel(Some(f32::NAN))),
        3100 => play.send(1, Command::Duel(Some(-5.0))),
        3200 => play.send(1, Command::Duel(Some(1e9))),
        _ => {}
    }
    play.steer(1, circle(0.2 * seconds(tick), 0.05), 1.0, 0.0, false);
}

/// Its player leaves, and somebody else comes later.
fn opponent_without_a_foe(play: &mut Play, tick: u32) {
    call(play, tick, [ADULT, 0.5 * ADULT], "plateau", 60.0);
    match tick {
        1200 => play.send(1, Command::Leave),
        2100 => play.join(2, ADULT, play.over("plateau", 80.0)),
        2700 => play.send(2, Command::Duel(None)),
        _ => {}
    }
}

/// A mind fights for the player, with fire, until the opponent has had enough. That one flies away for good. The
/// winner only waits in the air then, and heals.
fn loser_leaves(play: &mut Play, tick: u32) {
    call(play, tick, [ADULT, 0.36 * ADULT], "meadow", 140.0);
    if tick == 60 {
        play.send(1, Command::Auto(true));
    }
    if play.done
        && let Some(steer) = play.me(1).map(|me| me.waits(Vec3::X))
    {
        play.send(1, Command::Steer(steer));
    }
    let foe = play.now.dragons.iter().find(|dragon| dragon.player.is_none());
    let Some((beaten, foe)) = foe.map(|foe| (foe.fight.beaten, foe.pose.position)) else { return };
    let near = play.to(1, foe).length() < 45.0;
    play.send(1, Command::Breathe(near && !beaten));
    if beaten && !play.done {
        play.done = true;
        play.send(1, Command::Auto(false));
        play.send(1, Command::Bite(false));
    }
}

/// Stands there until it gives up. The opponent waits until it can fight again, and is sent away then.
fn player_gives_up(play: &mut Play, tick: u32) {
    call(play, tick, [HATCHLING, ADULT], "meadow", 1.0);
    play.steer(1, Vec3::Z, 0.0, 0.0, false);
    let beaten = play.me(1).is_some_and(|me| me.fight.beaten);
    if play.done && !beaten && tick.is_multiple_of(600) {
        play.send(1, Command::Duel(None));
    }
    play.done |= beaten;
}

/// Two of them come in the same tick.
fn several_opponents(play: &mut Play, tick: u32) {
    call(play, tick, [ADULT, 0.5 * ADULT], "meadow", 130.0);
    match tick {
        120 => play.send(1, Command::Duel(Some(HATCHLING))),
        400 => [0.36 * ADULT, ADULT].into_iter().for_each(|mass| play.send(1, Command::Duel(Some(mass)))),
        4800 => play.send(1, Command::Duel(None)),
        _ => {}
    }
    if let Some(foe) = play.foe(1).map(|foe| foe.id) {
        play.attack(1, foe);
    }
}

/// Three players, one of them a mind, and an opponent for each.
fn several_players(play: &mut Play, tick: u32) {
    for player in 1..=3 {
        if tick == 0 {
            let at = play.over("plateau", 90.0) + DVec3::X * (40.0 * f64::from(player));
            play.join(player, AGES[player as usize], at);
        }
        if tick == 60 {
            play.send(player, Command::Duel(Some(AGES[4 - player as usize])));
        }
    }
    if tick == 60 {
        play.send(3, Command::Auto(true));
    }
    for player in 1..=2 {
        if let Some(foe) = play.foe(player).map(|foe| foe.id) {
            play.attack(player, foe);
        }
    }
}

/// Goes on from a save whenever something begins: a bite, a snap, a hit or a fall.
fn fight_saved(play: &mut Play, tick: u32) {
    minds(play, tick, [0.5 * ADULT, ADULT], "meadow", 60.0);
    let new = play.now.dragons.iter().any(|dragon| {
        let (fight, blow) = (&dragon.fight, dragon.fight.blow.map_or(0, |blow| blow.count));
        let winds = fight.bite == Bite::Winds && tick.is_multiple_of(5);
        fight.bite == Bite::Lunges || winds || fight.rested < 0.1 || dragon.tumbles || (blow > 0 && fight.ready < 0.1)
    });
    if new && tick.is_multiple_of(3) {
        play.reload();
    }
}

fn tuned_in_a_fight(play: &mut Play, tick: u32) {
    minds(play, tick, [ADULT, ADULT], "meadow", 120.0);
    play.send(1, Command::Breathe(tick % 600 > 450));
    match tick {
        1200 => play.tune(Tuned::Fierce),
        3000 => play.tune(Tuned::Changed),
        3900 => play.tune(Tuned::Usual),
        _ => {}
    }
}

/// Two stand in front of each other: too far away at first, and closer each time. They turn to each other before they
/// bite. The first one bites all the time and looks past the other one in the end, and the second one bites now and then.
fn bites_on_the_ground(play: &mut Play, tick: u32, masses: [f32; 2]) {
    let size = f64::from(size_of(masses[0].max(masses[1])));
    let part = tick % 900;
    if part == 0 {
        let far = [16.0, 7.5, 6.0, 5.0][tick as usize / 900 % 4] * size;
        let middle = play.place("meadow");
        for (player, off) in [(1, -0.5 * far), (2, 0.5 * far)] {
            let at = play.above(middle.x + off, middle.z, 1.0);
            if tick == 0 {
                play.join(player, masses[player as usize - 1], at);
            } else {
                play.send(player, Command::Move(at));
            }
        }
    }
    for (player, other) in [(1, 2), (2, 1)] {
        let Some(at) = play.me(other).map(|other| other.pose.position) else { continue };
        let aside = if player == 1 && part > 700 { 1.2 } else { 0.0 };
        let aim = Quat::from_rotation_y(aside) * play.to(player, at);
        play.steer(player, aim, if part < 150 { 0.1 } else { 0.0 }, 0.0, false);
        play.send(player, Command::Bite(part > 150 && (player == 1 || tick % 200 < 5)));
    }
}

/// On the ground, in the air and in the water, with long presses, short ones, and some that are shorter than a tick.
fn bites_at_nothing(play: &mut Play, tick: u32) {
    match tick {
        0 => play.join(1, 0.5 * ADULT, play.over("meadow", 1.0)),
        800 => play.send(1, Command::Move(play.over("cliffs", 200.0))),
        1600 => play.send(1, Command::Move(SEA)),
        _ => {}
    }
    let t = seconds(tick);
    play.steer(1, circle(0.5 * t, 0.4 * (2.0 * t).sin()), if tick % 800 > 400 { 1.0 } else { 0.0 }, 0.0, false);
    play.send(1, Command::Bite(tick % 400 < 200 || tick % 400 == 300));
    if tick % 400 == 350 {
        [true, false].into_iter().for_each(|on| play.send(1, Command::Bite(on)));
    }
}

/// To all sides, too often, and with nonsense, in the air, on the ground and in the water.
fn snaps(play: &mut Play, tick: u32, age: usize) {
    const WAYS: [Vec3; 9] = [
        Vec3::X,
        Vec3::NEG_X,
        Vec3::Y,
        Vec3::NEG_Y,
        Vec3::Z,
        Vec3::NEG_Z,
        Vec3::new(1.0, 1.0, 0.3),
        Vec3::ZERO,
        Vec3::new(f32::NAN, 0.0, 0.0),
    ];
    match tick {
        0 => play.join(1, AGES[age], play.over("cliffs", 200.0)),
        2160 => play.send(1, Command::Move(play.over("meadow", 1.0))),
        2580 => play.send(1, Command::Move(SEA)),
        _ => {}
    }
    if tick % 240 == 100 || tick % 240 == 130 {
        play.send(1, Command::Snap(WAYS[tick as usize / 240 % WAYS.len()]));
    }
    play.steer(1, circle(0.1 * seconds(tick), 0.0), if tick < 2160 { 1.0 } else { 0.0 }, 0.0, false);
}

/// One flies in slow circles and the other one attacks it, and they take turns. Whoever is attacked snaps at times when
/// the other one winds up. In the end both attack.
fn two_players(play: &mut Play, tick: u32, masses: [f32; 2]) {
    if tick == 0 {
        let at = play.over("meadow", 150.0);
        let back = play.world.island.info.cave.out.as_dvec3() * -20.0;
        play.join(1, masses[0], at + back);
        play.join(2, masses[1], at);
    }
    let part = tick / 900;
    for (player, other) in [(1, 2), (2, 1)] {
        let Some((id, bite)) = play.me(other).map(|other| (other.id, other.fight.bite)) else { continue };
        if part > 3 || part % 2 == player - 1 {
            play.attack(player, id);
        } else {
            play.steer(player, circle(0.2 * seconds(tick) - 1.3, 0.05), 0.7, 0.0, false);
            play.send(player, Command::Bite(false));
        }
        if bite == Bite::Winds && tick % 400 < 100 {
            let side = if play.random() > 0.5 { Vec3::X } else { Vec3::new(0.0, 1.0, 1.0) };
            play.send(player, Command::Snap(side));
        }
        play.send(player, Command::Breathe((tick + 300 * player) % 900 > 780));
    }
}

/// One stands in the fire of another one, and a third one gets some of it. First that is short, so it burns on after
/// that. In the end it runs away.
fn fire_hits(play: &mut Play, tick: u32) {
    let at = play.place("meadow");
    if tick == 0 {
        play.join(1, ADULT, play.above(at.x, at.z, 1.0));
        play.join(2, HATCHLING, play.above(at.x + 20.0, at.z, 1.0));
        play.join(3, 0.5 * ADULT, play.above(at.x + 26.0, at.z + 5.0, 1.0));
    }
    let other = play.me(2).map_or(at, |other| other.pose.position);
    play.steer(1, play.to(1, other), if tick < 120 { 0.1 } else { 0.0 }, 0.0, false);
    play.send(1, Command::Breathe((200..260).contains(&tick) || (900..2400).contains(&tick)));
    play.steer(2, Vec3::X, if tick > 2000 { 1.0 } else { 0.0 }, 0.0, true);
}

fn fire_in_the_air(play: &mut Play, tick: u32) {
    if tick == 0 {
        let at = play.over("plateau", 120.0);
        play.join(1, ADULT, at);
        play.join(2, 0.5 * ADULT, at + play.world.island.info.cave.out.as_dvec3() * 35.0);
    }
    let Some(at) = play.me(2).map(|other| other.pose.position + (other.velocity * 0.3).as_dvec3()) else { return };
    let to = play.to(1, at);
    play.steer(1, to, 1.0, 0.0, to.length() > 40.0);
    play.send(1, Command::Breathe(to.length() < 45.0));
    play.steer(2, circle(0.25 * seconds(tick), 0.0), 0.8, 0.0, false);
}

/// Whoever burns gets into the lake: first it runs there, and the second time it is there at once.
fn water_puts_it_out(play: &mut Play, tick: u32) {
    if tick == 0 {
        (play.goal, play.way) = play.shore(2, 4.0);
        // Beside it on the shore, or the fire would go over its head.
        let beside = play.goal + play.way.cross(Vec3::Y).as_dvec3() * 22.0;
        play.join(1, ADULT, play.above(beside.x, beside.z, 1.0));
        play.join(2, HATCHLING, play.goal);
    }
    if tick == 1200 {
        play.send(2, Command::Move(play.goal));
        play.done = false;
    }
    let burns = play.me(2).is_some_and(|me| me.fight.burns);
    play.done |= burns && tick != 1200;
    let other = play.me(2).map_or(play.goal, |other| other.pose.position);
    play.steer(1, play.to(1, other), if tick < 180 { 0.1 } else { 0.0 }, 0.0, false);
    let fires = (200..1000).contains(&tick) || (1300..2000).contains(&tick);
    play.send(1, Command::Breathe(fires && !play.done));
    if burns && tick > 1200 {
        play.send(2, Command::Move(play.lake()));
    }
    play.steer(2, play.way, if play.done { 1.0 } else { 0.0 }, 0.0, true);
}

/// All in one place: some fly, some stand, and all of them bite, snap, breathe and hunt. A few are minds, and a few
/// have opponents.
fn forty_dragons(play: &mut Play, tick: u32) {
    let (x, z) = PASTURES[1];
    for player in 1..=40 {
        let turn = player as f32 * 2.4;
        if tick == 0 {
            let far = 12.0 * f64::from(player).sqrt();
            let high = if player % 3 == 0 { 1.0 } else { 45.0 };
            let at = play.above(x + far * f64::from(turn.sin()), z + far * f64::from(turn.cos()), high);
            play.join(player, AGES[player as usize % 4], at);
        }
        if tick == 60 && player % 10 == 0 {
            play.send(player, Command::Auto(true));
        }
        if tick == 120 && player % 13 == 0 {
            play.send(player, Command::Duel(Some(AGES[player as usize % 4])));
        }
        let part = (tick + 41 * player) % 300;
        let up = if player % 3 != 0 && play.high(player) < 20.0 { 1.0 } else { 0.0 };
        let to = play.to(player, play.above(x, z, 40.0)).normalize_or(Vec3::X);
        let aim = to + circle(turn + 0.5 * seconds(tick), 0.0);
        play.steer(player, aim, if player % 6 == 0 { 0.0 } else { 1.0 }, up, part < 60);
        play.send(player, Command::Bite(part > 200));
        play.send(player, Command::Breathe((60..120).contains(&part)));
        if part == 150 {
            play.send(player, Command::Snap(circle(turn, 0.3)));
        }
        if part == 180 || part == 280 {
            play.send(player, Command::Hunt(part == 180));
        }
    }
}
