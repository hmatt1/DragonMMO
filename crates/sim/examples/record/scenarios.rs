//! What a scenario is, and those with sheep, fire, and nothing but moving. Others are in [crate::fights],
//! [crate::waters] and [crate::crashes].

use std::f32::consts::TAU;

use dragon_core::glam::{DVec3, Vec3};
use flight::Style;
use flight::anatomy::{ADULT, HATCHLING};
use protocol::{Command, Limb, Steer};

use crate::play::Play;
use crate::setup::Tuned;

#[derive(Clone, Copy)]
pub struct Scenario {
    pub name: &'static str,
    pub ticks: u32,
    /// Sends what the players want in a tick.
    pub players: fn(&mut Play, u32),
}

impl Scenario {
    /// Each one has a luck of its own.
    pub fn seed(&self) -> u32 {
        self.name.bytes().fold(7, |seed: u32, byte| seed.wrapping_mul(31).wrapping_add(byte.into()))
    }
}

pub const AGES: [f32; 4] = [HATCHLING, 0.25 * ADULT, 0.5 * ADULT, ADULT];
/// The middles of three pastures: beside the plateau, the meadow, and north of the nest.
pub const PASTURES: [(f64, f64); 3] = [(-1000.0, 1520.0), (1000.0, 840.0), (-3280.0, 40.0)];
pub const SEA: DVec3 = DVec3::new(-2900.0, 0.0, -2900.0);

pub const fn new(name: &'static str, seconds: u32, players: fn(&mut Play, u32)) -> Scenario {
    Scenario { name, ticks: seconds * 60, players }
}

pub const SCENARIOS: &[Scenario] = &[
    new("walk-hatchling", 20, |p, t| walk(p, t, 0)),
    new("walk-juvenile", 20, |p, t| walk(p, t, 1)),
    new("walk-subadult", 20, |p, t| walk(p, t, 2)),
    new("walk-adult", 20, |p, t| walk(p, t, 3)),
    new("fly-hatchling", 90, |p, t| fly(p, t, 0)),
    new("fly-juvenile", 90, |p, t| fly(p, t, 1)),
    new("fly-subadult", 90, |p, t| fly(p, t, 2)),
    new("fly-adult", 90, |p, t| fly(p, t, 3)),
    new("dive-hatchling", 25, |p, t| dive(p, t, 0)),
    new("dive-adult", 25, |p, t| dive(p, t, 3)),
    new("swim-hatchling", 30, |p, t| swim(p, t, 0)),
    new("swim-adult", 30, |p, t| swim(p, t, 3)),
    new("hunt-on-foot-hatchling", 40, |p, t| hunt_on_foot(p, t, 0)),
    new("hunt-on-foot-adult", 40, |p, t| hunt_on_foot(p, t, 3)),
    new("hunt-in-the-air-hatchling", 90, |p, t| hunt_in_the_air(p, t, 0)),
    new("hunt-in-the-air-juvenile", 90, |p, t| hunt_in_the_air(p, t, 1)),
    new("hunt-in-the-air-adult", 90, |p, t| hunt_in_the_air(p, t, 3)),
    new("carry-toast-toss", 90, carry_toast_toss),
    new("drop-low", 40, |p, t| drop_it(p, t, 2.0)),
    new("drop-high", 60, |p, t| drop_it(p, t, 70.0)),
    new("drop-into-water", 70, drop_into_water),
    new("two-at-one-sheep", 50, two_at_one_sheep),
    new("leave-with-a-sheep", 60, leave_with_a_sheep),
    new("frightened-flock", 90, frightened_flock),
    new("peaceful-flocks", 120, peaceful_flocks),
    new("carcass-rots-and-flocks-grow", 420, carcass),
    new("burn-meadow", 40, burn_meadow),
    new("burn-forest", 60, burn_forest),
    new("breath-runs-dry", 60, breath_runs_dry),
    new("nest", 30, nest),
    new("outgrow-the-nest", 25, outgrow_the_nest),
    new("reflexes", 40, reflexes),
    new("orders-in-one-tick", 20, orders_in_one_tick),
    new("nonsense", 20, nonsense),
    new("retuned", 80, retuned),
    new("eight-players", 60, eight_players),
    new("around-the-island", 180, around_the_island),
];

pub fn seconds(tick: u32) -> f32 {
    tick as f32 / 60.0
}

pub fn circle(turn: f32, up: f32) -> Vec3 {
    Vec3::new(turn.sin(), up, -turn.cos())
}

/// Walks, runs, turns, stops and leaps in the end.
fn walk(play: &mut Play, tick: u32, age: usize) {
    if tick == 0 {
        play.join(1, AGES[age], play.place("meadow") + DVec3::Y * 3.0);
    }
    let t = seconds(tick);
    let (ahead, burst) = if t < 6.0 {
        (0.4, false)
    } else if t < 11.0 {
        (1.0, true)
    } else if t < 14.0 {
        (0.0, false)
    } else {
        (1.0, false)
    };
    play.steer(1, circle(t * 0.35, 0.0), ahead, if t > 16.0 { 1.0 } else { 0.0 }, burst);
}

/// All that the keys can do in the air, and a landing.
fn fly(play: &mut Play, tick: u32, age: usize) {
    if tick == 0 {
        play.join(1, AGES[age], play.place("plateau") + DVec3::Y * 60.0);
    }
    let t = seconds(tick);
    let (aim, ahead, up, burst) = match tick / 300 {
        0 => (circle(0.3 * t, 0.0), 1.0, 0.0, false),
        1 => (circle(1.5, 0.5), 1.0, 0.0, true),
        2 => (circle(1.5 - 0.8 * (t - 10.0), -0.2), 1.0, 0.0, false),
        3 => (circle(-2.0, 0.0), 0.0, 0.0, false),
        4 => (circle(-2.0, 0.0), -1.0, 0.0, false),
        5 => (circle(-2.0, 0.1), 0.0, 1.0, true),
        _ => (circle(-2.0, 0.0), 0.3, -1.0, false),
    };
    play.steer(1, aim, ahead, up, burst);
    if tick / 300 == 2 {
        let walk = Vec3::X;
        play.send(1, Command::Steer(Steer { aim, walk, ahead, up, burst }));
    }
}

fn dive(play: &mut Play, tick: u32, age: usize) {
    if tick == 0 {
        play.join(1, AGES[age], play.place("summit") + DVec3::Y * 500.0);
    }
    let t = seconds(tick);
    let up = if t < 3.0 {
        0.0
    } else if t < 9.0 {
        -3.0
    } else if t < 13.0 {
        0.6
    } else {
        -2.0
    };
    play.steer(1, circle(2.5, up), 1.0, 0.0, t > 5.0 && t < 7.0);
}

/// The lake with and without fire, and the sea.
fn swim(play: &mut Play, tick: u32, age: usize) {
    if tick == 0 {
        play.join(1, AGES[age], SEA);
    }
    if tick == 600 {
        let lake = &play.world.island.info.lake;
        let at = DVec3::new(lake.middle[0].into(), lake.level.into(), lake.middle[1].into());
        play.send(1, Command::Move(at));
        play.send(1, Command::Breathe(true));
    }
    if tick == 1000 {
        play.send(1, Command::Breathe(false));
    }
    let t = seconds(tick);
    play.steer(1, circle(0.2 * t, 0.1), if t > 26.0 { 0.0 } else { 1.0 }, if t > 26.0 { 1.0 } else { 0.0 }, t > 5.0 && t < 8.0);
}

pub fn near_a_flock(play: &mut Play, pasture: usize, mass: f32, away: f64, high: f64) {
    let (x, z) = PASTURES[pasture];
    play.join(1, mass, play.above(x, z + away, high));
}

fn hunt_on_foot(play: &mut Play, tick: u32, age: usize) {
    if tick == 0 {
        near_a_flock(play, 1, AGES[age], 30.0, 1.0);
    }
    if tick == 30 || tick == 1500 {
        play.send(1, Command::Hunt(true));
    }
    if tick == 1200 {
        play.send(1, Command::Hunt(false));
    }
    play.chase(1);
}

/// Catches and eats one after the other.
fn hunt_in_the_air(play: &mut Play, tick: u32, age: usize) {
    if tick == 0 {
        near_a_flock(play, age % 3, AGES[age], 170.0, 60.0);
    }
    if tick % 900 == 30 {
        play.send(1, Command::Hunt(true));
    }
    if tick % 900 == 870 {
        play.send(1, Command::Hunt(false));
    }
    if play.held(1).is_some() { play.steer(1, circle(0.4 * seconds(tick), 0.15), 1.0, 0.0, false) } else { play.chase(1) }
}

/// Chases until it has a sheep, and says for how long it has had one. `tick` counts from the start.
pub fn catch(play: &mut Play, tick: u32) -> bool {
    if tick == 30 {
        play.send(1, Command::Hunt(true));
    }
    if play.held(1).is_some() {
        play.send(1, Command::Hunt(false));
        return true;
    }
    play.chase(1);
    false
}

fn carry_toast_toss(play: &mut Play, tick: u32) {
    if tick == 0 {
        near_a_flock(play, 1, 0.5 * ADULT, 170.0, 60.0);
    }
    if tick < 3000 {
        if catch(play, tick) {
            play.steer(1, circle(0.1 * seconds(tick), 0.3), 1.0, 0.0, false);
            play.send(1, Command::Breathe(tick > 1200));
        }
    } else {
        let t = tick - 3000;
        play.send(1, Command::Breathe(false));
        play.steer(1, circle(0.5, 0.05), 1.0, 0.0, false);
        match t {
            90 => play.send(1, Command::Drop),
            96 => play.send(1, Command::Hunt(true)),
            _ => {}
        }
    }
}

fn drop_it(play: &mut Play, tick: u32, high: f64) {
    if tick == 0 {
        near_a_flock(play, 1, ADULT, 26.0, 1.0);
    }
    if tick < 1800 && catch(play, tick) {
        let climbs = high > 10.0 && play.high(1) < high;
        play.steer(1, circle(0.4, if climbs { 0.5 } else { 0.0 }), 1.0, f32::from(climbs), climbs);
        if !climbs {
            play.send(1, Command::Drop);
        }
    }
}

/// Takes a sheep to the lake.
fn drop_into_water(play: &mut Play, tick: u32) {
    if tick == 0 {
        near_a_flock(play, 1, ADULT, 170.0, 60.0);
    }
    if tick < 3600 && catch(play, tick) {
        let lake = &play.world.island.info.lake;
        let at = DVec3::new(lake.middle[0].into(), f64::from(lake.level) + 45.0, lake.middle[1].into());
        let to = at - play.me(1).unwrap().pose.position;
        play.steer(1, to.as_vec3(), 1.0, 0.0, true);
        if to.length() < 40.0 {
            play.send(1, Command::Drop);
        }
    }
}

fn two_at_one_sheep(play: &mut Play, tick: u32) {
    let (x, z) = PASTURES[1];
    if tick == 0 {
        play.join(1, ADULT, play.above(x - 30.0, z, 1.0));
        play.join(2, ADULT, play.above(x + 30.0, z, 1.0));
        play.join(3, HATCHLING, play.above(x - 30.0, z, 1.0));
    }
    for player in 1..=3 {
        if tick == 40 {
            play.send(player, Command::Hunt(true));
        }
        if tick % 700 == 699 {
            play.send(player, Command::Drop);
        }
        play.chase(player);
    }
}

fn leave_with_a_sheep(play: &mut Play, tick: u32) {
    if tick == 0 {
        near_a_flock(play, 1, ADULT, 170.0, 60.0);
        play.join(2, HATCHLING, play.place("beach") + DVec3::Y * 4.0);
    }
    if play.me(1).is_some() && catch(play, tick) {
        play.steer(1, circle(0.2, 0.3), 1.0, 0.0, false);
        if play.high(1) > 40.0 || tick > 2400 {
            play.send(1, Command::Leave);
        }
    }
    if tick == 3000 {
        play.send(1, Command::Join);
    }
}

/// Low passes over a flock, on foot through it, and then away.
fn frightened_flock(play: &mut Play, tick: u32) {
    if tick == 0 {
        near_a_flock(play, 0, ADULT, 250.0, 60.0);
    }
    if tick < 2400 {
        play.chase(1);
    } else if tick == 2400 {
        play.send(1, Command::Move(play.place("summit") + DVec3::Y * 200.0));
    }
}

/// Nobody comes near. Only somebody far away flies by.
fn peaceful_flocks(play: &mut Play, tick: u32) {
    if tick == 0 {
        play.join(1, HATCHLING, play.above(1000.0, 1040.0, 90.0));
    }
    play.steer(1, circle(0.25 * seconds(tick), 0.0), 1.0, 0.0, false);
}

/// Kills some of a flock with fire and flies away. What is dead rots, and new ones come.
fn carcass(play: &mut Play, tick: u32) {
    if tick == 0 {
        play.join(1, ADULT, play.place("meadow") + DVec3::Y * 4.0);
        play.join(2, HATCHLING, play.place("meadow") + DVec3::new(30.0, 4.0, 0.0));
    }
    if tick < 2400 {
        burn_meadow(play, tick.max(1));
    } else if tick == 2400 {
        for player in 1..=2 {
            play.send(player, Command::Breathe(false));
            play.send(player, Command::Steer(Steer::default()));
            play.send(player, Command::Move(play.place("nest") + DVec3::Y * 300.0));
        }
    }
}

fn burn_meadow(play: &mut Play, tick: u32) {
    if tick == 0 {
        play.join(1, ADULT, play.place("meadow") + DVec3::Y * 4.0);
        play.join(2, HATCHLING, play.place("meadow") + DVec3::new(30.0, 4.0, 0.0));
    }
    for player in 1..=2 {
        play.steer(player, circle(0.3 * seconds(tick) + player as f32, -0.3), 0.0, 0.0, false);
        play.send(player, Command::Breathe((120..700).contains(&tick) || tick % 400 < 60));
    }
}

/// Over the trees beside the beach, with fire.
fn burn_forest(play: &mut Play, tick: u32) {
    if tick == 0 {
        let beach = play.place("beach");
        play.join(1, ADULT, play.above(beach.x + 60.0, beach.z - 60.0, 45.0));
    }
    play.steer(1, circle(0.2 * seconds(tick), -0.35), 0.3, if play.high(1) < 35.0 { 1.0 } else { 0.0 }, false);
    play.send(1, Command::Breathe(tick % 900 < 600));
}

fn breath_runs_dry(play: &mut Play, tick: u32) {
    if tick == 0 {
        play.join(1, 0.25 * ADULT, play.place("beach") + DVec3::Y * 4.0);
        play.send(1, Command::Breathe(true));
    }
    if tick == 2600 {
        play.send(1, Command::Breathe(false));
    }
    if tick == 2700 {
        play.send(1, Command::Breathe(true));
    }
    play.steer(1, circle(0.2 * seconds(tick), 0.1), 0.0, 0.0, false);
}

/// Out of the cave and into the air.
fn nest(play: &mut Play, tick: u32) {
    if tick == 0 {
        play.join(1, HATCHLING, play.place("nest") + DVec3::Y);
    }
    let out = play.world.island.info.cave.out;
    let t = seconds(tick);
    play.steer(1, out, if t < 2.0 { 0.0 } else { 1.0 }, if t > 6.0 && t < 8.0 { 1.0 } else { 0.0 }, t > 4.0);
}

fn outgrow_the_nest(play: &mut Play, tick: u32) {
    if tick == 0 {
        play.join(1, HATCHLING, play.place("nest") + DVec3::Y);
    }
    if tick % 240 == 239 {
        let mass = play.me(1).unwrap().mass;
        play.send(1, Command::SetMass(mass * 1.6));
    }
    play.steer(1, circle(0.0, 0.0), 0.0, 0.0, false);
}

/// Flies on trained reflexes, changes over and back again.
fn reflexes(play: &mut Play, tick: u32) {
    if tick == 0 {
        play.join(1, 0.25 * ADULT, play.place("cliffs") + DVec3::Y * 80.0);
        play.join(2, ADULT, play.place("summit") + DVec3::Y * 80.0);
        play.send(1, Command::SetStyle(Style::Reflexes));
        play.send(2, Command::SetStyle(Style::Reflexes));
    }
    if tick == 900 {
        play.send(1, Command::SetStyle(Style::Poses));
    }
    if tick == 1500 {
        play.send(1, Command::SetStyle(Style::Reflexes));
    }
    let t = seconds(tick);
    for player in 1..=2 {
        play.steer(player, circle(0.2 * t, 0.1 * (0.7 * t).sin()), 1.0, if t > 32.0 { -1.0 } else { 0.0 }, t < 6.0);
    }
}

fn orders_in_one_tick(play: &mut Play, tick: u32) {
    let (x, z) = PASTURES[1];
    if tick == 0 {
        play.join(1, ADULT, play.above(x, z + 24.0, 1.0));
    }
    match tick {
        60 | 400 => [Command::Hunt(true), Command::Hunt(false)].into_iter().for_each(|one| play.send(1, one)),
        300 => [Command::Breathe(true), Command::Breathe(false), Command::Breathe(true)].into_iter().for_each(|one| play.send(1, one)),
        360 => [Command::Breathe(false), Command::Hunt(false), Command::Hunt(true)].into_iter().for_each(|one| play.send(1, one)),
        500 => [Command::Drop, Command::Hunt(true), Command::Drop].into_iter().for_each(|one| play.send(1, one)),
        700 => [Command::Leave, Command::Join, Command::Join].into_iter().for_each(|one| play.send(1, one)),
        760 => {
            play.send(2, Command::Join);
            play.send(2, Command::Leave);
            play.send(3, Command::Hunt(true));
            play.send(3, Command::Join);
            play.send(3, Command::SetHour(-3.0));
        }
        800 => {
            let at = play.above(x, z + 24.0, 1.0);
            [Command::SetMass(700.0), Command::Move(at), Command::SetMass(3000.0)].into_iter().for_each(|one| play.send(1, one));
        }
        _ => {}
    }
    if play.me(1).is_some() {
        play.chase(1);
        play.steer(1, Vec3::X, 1.0, 0.0, false);
        play.chase(1);
    }
}

fn nonsense(play: &mut Play, tick: u32) {
    if tick == 0 {
        play.join(1, ADULT, play.place("meadow") + DVec3::Y * 50.0);
    }
    let wild = [f32::NAN, f32::INFINITY, -1e30, 1e30, 0.0];
    let [a, b, c] = [0; 3].map(|_| wild[((play.random() * 5.0) as usize).min(4)]);
    play.send(
        1,
        Command::Steer(Steer { aim: Vec3::new(a, b, c), walk: Vec3::new(c, a, b), ahead: b, up: a, burst: tick.is_multiple_of(3) }),
    );
    if tick.is_multiple_of(50) {
        play.send(1, Command::Move(DVec3::new(f64::from(a), f64::NAN, 0.0)));
        play.send(1, Command::SetMass(a * f32::NAN));
        play.send(1, Command::SetHour(f32::INFINITY));
        play.send(9, Command::Breathe(true));
        play.send(1, Command::Breathe(tick.is_multiple_of(100)));
        play.send(1, Command::Hunt(tick.is_multiple_of(100)));
    }
}

/// The numbers change while it runs.
fn retuned(play: &mut Play, tick: u32) {
    if tick == 1500 {
        play.tune(Tuned::Changed);
    }
    hunt_in_the_air(play, tick, 3);
    play.send(1, Command::Breathe(tick % 500 > 300));
}

fn eight_players(play: &mut Play, tick: u32) {
    let (x, z) = PASTURES[1];
    for player in 1..=8 {
        let turn = player as f32 * 0.785;
        if tick == 0 {
            let at = play.above(x + 90.0 * f64::from(turn.sin()), z + 90.0 * f64::from(turn.cos()), 25.0);
            play.join(player, AGES[player as usize % 4], at);
        }
        if (tick + player * 37) % 600 == 100 {
            play.send(player, Command::Hunt(true));
        }
        if (tick + player * 37) % 600 == 500 {
            play.send(player, Command::Hunt(false));
        }
        play.send(player, Command::Breathe((tick + player * 90) % 700 < 150));
        let carries = play.held(player).is_some_and(|(_, limb)| limb != Limb::Jaws);
        if carries { play.steer(player, circle(turn + 0.1 * seconds(tick), 0.2), 1.0, 0.0, false) } else { play.chase(player) }
    }
}

/// Everywhere, with whatever comes to mind.
fn around_the_island(play: &mut Play, tick: u32) {
    if tick == 0 {
        play.join(1, ADULT, play.place("plateau") + DVec3::Y * 2.0);
        play.join(2, HATCHLING, play.place("nest") + DVec3::Y);
    }
    for player in 1..=2 {
        if !tick.is_multiple_of(90) {
            continue;
        }
        let [turn, up, what, fire] = [0; 4].map(|_| play.random());
        let rises = if play.high(player) < 15.0 && what < 0.7 {
            1.0
        } else if what > 0.9 {
            -1.0
        } else {
            0.0
        };
        play.steer(player, circle(turn * TAU, up * 1.2 - 0.6), if what > 0.8 { 0.0 } else { 1.0 }, rises, up > 0.7);
        play.send(player, Command::Breathe(fire > 0.6));
        play.send(player, Command::Hunt(fire < 0.4));
    }
}
