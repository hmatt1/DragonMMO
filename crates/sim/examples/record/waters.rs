//! Dragons that drink, and trout.

use std::ops::Range;

use dragon_core::glam::{DVec3, Quat, Vec3};
use flight::Style;
use flight::anatomy::{ADULT, HATCHLING};
use protocol::{Command, Mode};

use crate::play::Play;
use crate::scenarios::{AGES, Scenario, circle, new, seconds};
use crate::setup::Tuned;

pub const SCENARIOS: &[Scenario] = &[
    new("drink-hatchling", 70, |p, t| drink(p, t, 0, 0, 5.0)),
    new("drink-juvenile", 70, |p, t| drink(p, t, 1, 2, 4.0)),
    new("drink-subadult", 70, |p, t| drink(p, t, 2, 4, 6.0)),
    new("drink-adult", 70, |p, t| drink(p, t, 3, 6, 5.0)),
    new("drink-wading-hatchling", 70, |p, t| drink(p, t, 0, 1, -1.0)),
    new("drink-wading-adult", 70, |p, t| drink(p, t, 3, 3, -1.5)),
    new("drink-swimming-hatchling", 60, |p, t| drink_swimming(p, t, 0)),
    new("drink-swimming-adult", 60, |p, t| drink_swimming(p, t, 3)),
    new("drink-at-a-river", 60, drink_at_a_river),
    new("drink-and-leap", 40, |p, t| drink_interrupted(p, t, Breaks::Leaps)),
    new("drink-and-breathe-fire", 40, |p, t| drink_interrupted(p, t, Breaks::Breathes)),
    new("drink-and-bite", 40, |p, t| drink_interrupted(p, t, Breaks::Bites)),
    new("drink-and-get-bitten", 60, drink_and_get_bitten),
    new("drink-and-get-burned", 40, drink_and_get_burned),
    new("drink-on-reflexes", 30, drink_on_reflexes),
    new("drink-or-sheep", 80, drink_or_sheep),
    new("drink-saved-all-the-time", 40, drink_saved),
    new("trout-at-dawn", 180, |p, t| trout_alone(p, t, 5.0)),
    new("trout-at-noon", 180, |p, t| trout_alone(p, t, 12.0)),
    new("trout-in-the-evening", 180, |p, t| trout_alone(p, t, 18.7)),
    new("trout-at-night", 180, |p, t| trout_alone(p, t, 0.5)),
    new("trout-and-one-that-flies-past", 90, trout_fly_past),
    new("trout-and-an-adult-that-stays", 180, |p, t| trout_and_guest(p, t, 0..17, ADULT)),
    new("trout-and-a-hatchling-that-stays", 180, |p, t| trout_and_guest(p, t, 17..30, HATCHLING)),
    new("trout-in-a-river-and-one-that-stays", 180, |p, t| trout_and_guest(p, t, 62..73, ADULT)),
    new("trout-and-one-that-dives-in", 90, trout_dive_in),
    new("trout-saved-while-they-flee", 40, trout_saved),
];

/// Comes to the shore thirsty.
fn thirsty(play: &mut Play, tick: u32, age: usize, shore: usize, away: f64) {
    if tick == 0 {
        play.begin(Tuned::Thirsty);
        (play.goal, play.way) = play.shore(shore, away);
        play.join(1, AGES[age], play.goal);
    }
    play.steer(1, play.way, 0.0, 0.0, false);
}

/// A short press, a longer one that ends with a few steps, and then until nothing more goes in.
fn drink(play: &mut Play, tick: u32, age: usize, shore: usize, away: f64) {
    thirsty(play, tick, age, shore, away);
    match tick {
        90 | 900 | 1500 => play.send(1, Command::Hunt(true)),
        95 | 1440 | 3900 => play.send(1, Command::Hunt(false)),
        1380 => play.send(1, Command::Move(play.goal)),
        1020..1140 => play.steer(1, -play.way, 1.0, 0.0, false),
        _ => {}
    }
}

/// On the spot, on its way, and while it leaps out in the end.
fn drink_swimming(play: &mut Play, tick: u32, age: usize) {
    if tick == 0 {
        play.begin(Tuned::Thirsty);
        play.join(1, AGES[age], play.lake());
    }
    let ahead = if (600..900).contains(&tick) || tick > 3300 { 1.0 } else { 0.0 };
    play.steer(1, circle(0.05 * seconds(tick), 0.0), ahead, if tick > 3400 { 1.0 } else { 0.0 }, false);
    match tick {
        300 | 580 | 1200 | 3200 => play.send(1, Command::Hunt(true)),
        305 | 1000 | 3000 => play.send(1, Command::Hunt(false)),
        _ => {}
    }
}

/// Where the trout of the river beside the meadow are.
fn drink_at_a_river(play: &mut Play, tick: u32) {
    if tick == 0 {
        play.begin(Tuned::Thirsty);
        (play.goal, play.way) = play.bank(62..73, 2.5);
        play.join(1, 0.5 * ADULT, play.goal);
    }
    play.steer(1, play.way, 0.0, 0.0, false);
    match tick {
        120 => play.send(1, Command::Hunt(true)),
        3000 => play.send(1, Command::Hunt(false)),
        _ => {}
    }
}

#[derive(Clone, Copy)]
enum Breaks {
    Leaps,
    Breathes,
    Bites,
}

/// Does something else in the middle of a gulp, twice. The key stays down.
fn drink_interrupted(play: &mut Play, tick: u32, breaks: Breaks) {
    thirsty(play, tick, 1, 2, 4.0);
    match tick {
        90 => play.send(1, Command::Hunt(true)),
        1440 => {
            play.send(1, Command::Hunt(false));
            play.send(1, Command::Move(play.goal));
        }
        1500 => {
            play.send(1, Command::Hunt(true));
            play.done = false;
        }
        _ => {}
    }
    if !play.done && play.me(1).is_some_and(|me| me.pose.gulps[1] > 0.5) {
        (play.done, play.since) = (true, tick);
    }
    if play.done {
        let since = tick - play.since;
        match breaks {
            Breaks::Leaps if since < 60 => play.steer(1, -play.way, 1.0, 1.0, true),
            Breaks::Leaps => {}
            Breaks::Breathes => play.send(1, Command::Breathe(since < 40)),
            Breaks::Bites => play.send(1, Command::Bite(since < 5)),
        }
    }
}

/// It has an opponent, and only drinks while that one comes close, so it stays thirsty until it is bitten.
fn drink_and_get_bitten(play: &mut Play, tick: u32) {
    thirsty(play, tick, 3, 2, 4.0);
    if tick == 60 {
        play.send(1, Command::Duel(Some(ADULT)));
    }
    let near = play.foe(1).is_some_and(|foe| play.to(1, foe.pose.position).length() < 50.0);
    // The same press doesn't go on after a bite.
    play.send(1, Command::Hunt(tick > 420 && near && !tick.is_multiple_of(60)));
}

fn drink_and_get_burned(play: &mut Play, tick: u32) {
    thirsty(play, tick, 0, 2, 4.0);
    if tick == 0 {
        // Beside it on the shore, or the fire would go over its head.
        let beside = play.goal + play.way.cross(Vec3::Y).as_dvec3() * 18.0;
        play.join(2, ADULT, play.above(beside.x, beside.z, 1.0));
    }
    if tick == 180 {
        play.send(1, Command::Hunt(true));
    }
    play.done |= play.me(1).is_some_and(|me| me.pose.gulps[1] > 0.5);
    let other = play.me(1).map_or(play.goal, |other| other.pose.position);
    play.steer(2, play.to(2, other), if tick < 180 { 0.1 } else { 0.0 }, 0.0, false);
    play.send(2, Command::Breathe(play.done && tick < 900));
}

/// Whoever moves on reflexes doesn't drink, until it moves on poses again.
fn drink_on_reflexes(play: &mut Play, tick: u32) {
    thirsty(play, tick, 2, 2, 4.0);
    match tick {
        30 | 1300 => play.send(1, Command::SetStyle(Style::Reflexes)),
        600 => play.send(1, Command::SetStyle(Style::Poses)),
        90 | 700 => play.send(1, Command::Hunt(true)),
        500 => play.send(1, Command::Hunt(false)),
        _ => {}
    }
}

/// A flock behind it and the lake in front of it. It looks at one, then at the other, between them, and all around.
fn drink_or_sheep(play: &mut Play, tick: u32) {
    if tick == 0 {
        (play.goal, play.way) = play.shore(2, 5.0);
        let flock = play.goal - play.way.as_dvec3() * 14.0;
        play.begin(Tuned::ThirstyShepherd(flock.x, flock.z));
        play.join(1, ADULT, play.goal);
    }
    let sheep = play.nearest(1).map_or(play.goal, |sheep| sheep.middle());
    let to = play.to(1, sheep).normalize_or(play.way);
    let aim = match tick / 600 % 4 {
        0 => play.way,
        1 => to,
        2 => play.way.lerp(to, 0.5),
        _ => Quat::from_rotation_y(0.4 * seconds(tick)) * play.way,
    };
    play.steer(1, aim, 0.0, 0.0, false);
    match tick % 600 {
        1 if tick > 600 => play.send(1, Command::Move(play.goal)),
        60 => play.send(1, Command::Hunt(true)),
        // Before it is full, so it is still thirsty the next time.
        230 => play.send(1, Command::Hunt(false)),
        _ => {}
    }
}

fn drink_saved(play: &mut Play, tick: u32) {
    thirsty(play, tick, 1, 2, 4.0);
    if tick == 90 {
        play.send(1, Command::Hunt(true));
    }
    if tick > 90 && tick.is_multiple_of(23) {
        play.reload();
    }
}

/// Nobody is near. Only somebody in the nest.
fn trout_alone(play: &mut Play, tick: u32, hour: f32) {
    if tick == 0 {
        play.join(1, HATCHLING, play.place("nest") + DVec3::Y);
        play.send(1, Command::SetHour(hour));
    }
}

/// Again and again low over a shoal, and faster later. Past them it flies on for a while.
fn trout_fly_past(play: &mut Play, tick: u32) {
    if tick == 0 {
        play.goal = play.now.trout[0].position;
        play.join(1, ADULT, play.goal + DVec3::new(150.0, 40.0, 0.0));
        play.send(1, Command::SetHour(19.0));
    }
    // From far away it comes down to them, or it would fly into a hill.
    let far = play.to(1, play.goal).with_y(0.0).length();
    let to = play.to(1, play.goal + DVec3::Y * f64::from(12.0 + 0.15 * (far - 60.0).max(0.0)));
    let way = play.me(1).map_or(Vec3::X, |me| me.velocity.with_y(0.0).normalize_or(Vec3::X));
    play.done = far < if play.done { 200.0 } else { 18.0 };
    let flies = play.me(1).is_none_or(|me| me.pose.mode == Mode::Air);
    play.steer(1, if play.done { way.with_y(0.35) } else { to }, 1.0, if flies { 0.0 } else { 1.0 }, tick > 2700);
}

/// Lands beside a shoal and stays still, so they get used to it. Then it moves again, and leaves.
fn trout_and_guest(play: &mut Play, tick: u32, shoal: Range<usize>, mass: f32) {
    if tick == 300 {
        (play.goal, play.way) = play.bank(shoal, 2.0);
        play.join(1, mass, play.goal);
    }
    play.steer(1, play.way, if (6000..6400).contains(&tick) { 1.0 } else { 0.0 }, 0.0, tick > 6200);
    if tick == 9000 {
        play.send(1, Command::Leave);
    }
}

/// Dives into the middle of them, swims after one, and leaps out.
fn trout_dive_in(play: &mut Play, tick: u32) {
    if tick == 0 {
        play.goal = play.now.trout[20].position;
    }
    if tick == 120 {
        play.join(1, 0.5 * ADULT, play.goal + DVec3::new(90.0, 60.0, 0.0));
    }
    if tick < 1200 {
        play.done |= play.me(1).is_some_and(|me| me.pose.mode == Mode::Water);
        if !play.done {
            play.way = play.to(1, play.goal);
        }
        play.steer(1, play.way, 1.0, 0.0, false);
    } else if tick < 3600 {
        let own = play.me(1).map_or(DVec3::ZERO, |me| me.pose.position);
        let near = play.now.trout.iter().map(|trout| trout.position).min_by(|a, b| a.distance(own).total_cmp(&b.distance(own)));
        play.steer(1, play.to(1, near.unwrap_or(play.goal)), 1.0, 0.0, tick % 600 > 400);
    } else {
        play.steer(1, circle(1.0, 0.3), 1.0, 1.0, true);
    }
}

fn trout_saved(play: &mut Play, tick: u32) {
    if tick == 60 {
        (play.goal, play.way) = play.bank(0..17, 2.0);
        play.join(1, ADULT, play.goal);
    }
    if tick == 900 {
        play.send(1, Command::Leave);
    }
    if tick.is_multiple_of(29) {
        play.reload();
    }
}
