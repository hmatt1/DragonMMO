//! Dragons that fly into something, land, or stand in the air.

use dragon_core::glam::{DVec3, Quat, Vec2, Vec3};
use flight::Style;
use flight::anatomy::{ADULT, HATCHLING, size_of};
use protocol::{Command, Mode, Steer};

use crate::play::Play;
use crate::scenarios::{AGES, PASTURES, SEA, Scenario, catch, circle, near_a_flock, new, seconds};

pub const SCENARIOS: &[Scenario] = &[
    new("crash-into-a-cliff-hatchling", 80, |p, t| crash(p, t, 0, Into::Cliff)),
    new("crash-into-a-cliff-juvenile", 80, |p, t| crash(p, t, 1, Into::Cliff)),
    new("crash-into-a-cliff-adult", 80, |p, t| crash(p, t, 3, Into::Cliff)),
    new("crash-into-a-tree-hatchling", 80, |p, t| crash(p, t, 0, Into::Tree)),
    new("crash-into-a-tree-adult", 80, |p, t| crash(p, t, 3, Into::Tree)),
    new("crash-into-the-ground-hatchling", 80, |p, t| crash(p, t, 0, Into::Ground)),
    new("crash-into-the-ground-subadult", 80, |p, t| crash(p, t, 2, Into::Ground)),
    new("crash-into-the-ground-adult", 80, |p, t| crash(p, t, 3, Into::Ground)),
    new("crash-into-water-hatchling", 80, |p, t| crash(p, t, 0, Into::Water)),
    new("crash-into-water-adult", 80, |p, t| crash(p, t, 3, Into::Water)),
    new("crash-into-a-crag", 80, |p, t| crash(p, t, 1, Into::Crag)),
    new("crash-on-reflexes", 80, crash_on_reflexes),
    new("crash-in-the-cave", 40, crash_in_the_cave),
    new("crash-with-a-sheep", 80, crash_with_a_sheep),
    new("crash-saved-all-the-time", 40, crash_saved),
    new("graze-a-cliff-hatchling", 60, |p, t| graze(p, t, 0)),
    new("graze-a-cliff-adult", 60, |p, t| graze(p, t, 3)),
    new("low-through-the-trees-hatchling", 60, |p, t| through_the_trees(p, t, 0)),
    new("low-through-the-trees-adult", 60, |p, t| through_the_trees(p, t, 3)),
    new("skid-hatchling", 60, |p, t| skid(p, t, 0)),
    new("skid-juvenile", 60, |p, t| skid(p, t, 1)),
    new("skid-adult", 60, |p, t| skid(p, t, 3)),
    new("land-beside-a-cliff-hatchling", 60, |p, t| beside_a_cliff(p, t, 0, -1.0)),
    new("land-beside-a-cliff-adult", 60, |p, t| beside_a_cliff(p, t, 3, -1.0)),
    new("hover-on-one-wing-hatchling", 60, |p, t| beside_a_cliff(p, t, 0, 0.0)),
    new("hover-on-one-wing-adult", 60, |p, t| beside_a_cliff(p, t, 3, 0.0)),
    new("rise-on-one-wing", 60, |p, t| beside_a_cliff(p, t, 1, 1.0)),
    new("glide-and-brake-hatchling", 60, |p, t| glide_and_brake(p, t, 0, Style::Poses)),
    new("glide-and-brake-juvenile", 60, |p, t| glide_and_brake(p, t, 1, Style::Poses)),
    new("glide-and-brake-adult", 60, |p, t| glide_and_brake(p, t, 3, Style::Poses)),
    new("glide-and-brake-on-reflexes", 60, |p, t| glide_and_brake(p, t, 3, Style::Reflexes)),
    new("nobody-steers", 40, nobody_steers),
];

#[derive(Clone, Copy, PartialEq)]
enum Into {
    Cliff,
    Tree,
    Ground,
    Water,
    Crag,
}

/// What it flies into, and the way back from there.
fn target(play: &Play, into: Into) -> (DVec3, Vec3) {
    match into {
        Into::Cliff => play.cliff(22.0),
        Into::Tree => (play.tree(play.place("beach") + DVec3::new(60.0, 0.0, -60.0)), Vec3::new(0.8, 0.35, 0.6)),
        Into::Ground => (play.over("plateau", 0.0), Vec3::new(0.6, 1.0, 0.2)),
        Into::Water => (SEA, Vec3::new(0.3, 1.4, 0.3)),
        Into::Crag => {
            let crag = &play.world.island.info.crags[0];
            let middle = crag.outline.iter().sum::<Vec2>() / crag.outline.len() as f32;
            (Vec3::new(middle.x, crag.top - 3.0, middle.y).as_dvec3(), Vec3::new(-1.0, 0.25, 0.1))
        }
    }
}

/// Flies into something four times, from another side each time, and steeper into ground and water. After that it turns
/// away, lets go of all keys, flies up, or brakes and breathes fire.
fn crash(play: &mut Play, tick: u32, age: usize, into: Into) {
    let (part, t) = (tick / 1200, tick % 1200);
    if tick == 0 {
        (play.goal, play.way) = target(play, into);
        play.join(1, AGES[age], play.goal);
    }
    if t == 0 {
        let steep = if matches!(into, Into::Ground | Into::Water) { 0.7 + 0.35 * part as f32 } else { 1.0 };
        let way = Quat::from_rotation_y(0.25 * part as f32 - 0.3) * play.way * Vec3::new(1.0, steep, 1.0);
        let far = 75.0 * size_of(AGES[age]);
        play.send(1, Command::Move(play.goal + (way.normalize() * far).as_dvec3()));
        play.done = false;
    }
    play.done |= t > 5 && play.me(1).is_some_and(|me| me.hit > 0.0 || me.tumbles || me.pose.mode != Mode::Air);
    let aim = play.way.with_y(0.0);
    if !play.done {
        play.steer(1, play.to(1, play.goal), 1.0, 0.0, part % 2 == 1);
    } else {
        match part % 4 {
            0 => play.steer(1, aim, 1.0, 0.0, false),
            1 => play.steer(1, -aim, 0.0, 0.0, false),
            2 => play.steer(1, aim, 1.0, 1.0, true),
            _ => play.steer(1, -aim, -1.0, 0.0, false),
        }
    }
    play.send(1, Command::Breathe(part == 3 && play.done && t < 1000));
}

/// Into a cliff, and then into the ground.
fn crash_on_reflexes(play: &mut Play, tick: u32) {
    if tick == 2400 {
        (play.goal, play.way) = target(play, Into::Ground);
    }
    crash(play, tick, 1, if tick < 2400 { Into::Cliff } else { Into::Ground });
    if tick == 0 {
        play.send(1, Command::SetStyle(Style::Reflexes));
    }
}

/// Leaps against the walls and the roof.
fn crash_in_the_cave(play: &mut Play, tick: u32) {
    if tick == 0 {
        play.join(1, HATCHLING, play.place("nest") + DVec3::Y);
    }
    let aim = Quat::from_rotation_y(1.7 * (tick / 300) as f32) * play.world.island.info.cave.out;
    play.steer(1, aim.with_y(0.2), 1.0, if tick % 300 > 60 { 1.0 } else { 0.0 }, true);
}

/// Catches one, climbs, and falls to the ground with it.
fn crash_with_a_sheep(play: &mut Play, tick: u32) {
    if tick == 0 {
        near_a_flock(play, 1, ADULT, 170.0, 60.0);
    }
    if !play.done && catch(play, tick) {
        (play.done, play.since) = (true, tick);
    }
    if play.done {
        let climbs = tick - play.since < 420;
        play.steer(1, circle(0.4, if climbs { 0.6 } else { -2.0 }), 1.0, if climbs { 1.0 } else { 0.0 }, true);
    }
}

fn crash_saved(play: &mut Play, tick: u32) {
    crash(play, tick, 1, Into::Cliff);
    if tick.is_multiple_of(11) && play.me(1).is_some_and(|me| me.tumbles || me.hit > 0.0) {
        play.reload();
    }
}

/// Flies nearly along the cliff, a little more into it each time.
fn graze(play: &mut Play, tick: u32, age: usize) {
    let size = size_of(AGES[age]);
    if tick == 0 {
        (play.goal, play.way) = play.cliff(25.0);
        play.join(1, AGES[age], play.goal);
    }
    let (part, t) = (tick / 900, tick % 900);
    let along = play.way.cross(Vec3::Y) * if part % 2 == 0 { 1.0 } else { -1.0 };
    let into = [0.10, 0.18, 0.28, 0.40][part as usize % 4];
    if t == 0 {
        let from = play.way * (60.0 * into + 2.0) - along * 60.0;
        play.send(1, Command::Move(play.goal + (from * size).as_dvec3()));
        play.done = false;
    }
    // To a point of the cliff first, and then on in the same way.
    let to = play.to(1, play.goal);
    play.done |= to.dot(along) < 8.0 * size;
    let aim = if play.done { along - play.way * into } else { to };
    play.steer(1, aim, 1.0, 0.0, t > 450);
}

/// Between the trunks beside the beach, where wings get caught.
fn through_the_trees(play: &mut Play, tick: u32, age: usize) {
    if tick == 0 {
        play.goal = play.tree(play.place("beach") + DVec3::new(60.0, 0.0, -60.0));
        play.join(1, AGES[age], play.goal);
    }
    if tick.is_multiple_of(900) {
        play.send(1, Command::Move(play.goal + DVec3::new(120.0, 30.0, 40.0)));
        play.done = false;
    }
    let aside = [2.5, -2.5, 4.0, -4.0][tick as usize / 900 % 4] * f64::from(size_of(AGES[age]));
    let to = play.to(1, play.goal + DVec3::new(-0.3, 0.0, 1.0) * aside);
    play.done |= to.length() < 12.0;
    if !play.done {
        play.way = to;
    }
    play.steer(1, if play.done { play.way.with_y(0.0) } else { to }, 1.0, 0.0, false);
}

/// Comes down onto the meadow as fast as it flies: then it goes on, lets go, brakes, or wants to land there.
fn skid(play: &mut Play, tick: u32, age: usize) {
    let size = size_of(AGES[age]);
    let (part, t) = (tick / 900 % 4, tick % 900);
    if t == 0 {
        // It keeps its heading when it is moved, so it comes in straight.
        let ahead = play.me(1).map_or(play.world.island.info.cave.out, |me| me.pose.ahead());
        play.way = ahead.with_y(0.0).normalize_or(Vec3::X);
        let (x, z) = PASTURES[1];
        let high = [6.0, 9.0, 12.0, 14.0][part as usize] * size;
        let at = play.above(x, z, high.into()) - (play.way * (45.0 * size)).as_dvec3();
        if tick == 0 {
            play.join(1, AGES[age], at);
        } else {
            play.send(1, Command::Move(at));
        }
        play.done = false;
    }
    play.done |= t > 5 && play.me(1).is_some_and(|me| me.hit > 0.0 || me.pose.mode == Mode::Ground);
    let down = play.way.with_y(-[0.13, 0.2, 0.26, 0.2][part as usize]);
    match (part, play.done) {
        (1, true) => play.steer(1, play.way, 0.0, 0.0, false),
        (2, true) => play.steer(1, play.way, -1.0, 0.0, false),
        (3, _) if t > 60 => play.steer(1, down, 1.0, -1.0, false),
        _ => play.steer(1, down, 1.0, 0.0, false),
    }
}

/// Brakes in front of a cliff, moves sideways to it without turning there, and then holds a key, or none.
fn beside_a_cliff(play: &mut Play, tick: u32, age: usize, up: f32) {
    let size = size_of(AGES[age]);
    if tick == 0 {
        (play.goal, play.way) = play.cliff(30.0);
        play.join(1, AGES[age], play.goal);
    }
    let (part, t) = (tick / 900, tick % 900);
    let along = play.way.cross(Vec3::Y) * if part % 2 == 0 { 1.0 } else { -1.0 };
    let spot = play.goal + (play.way * ([3.0, 4.0, 5.0, 6.5][part as usize % 4] * size)).as_dvec3();
    if t == 0 {
        play.send(1, Command::Move(spot + (play.way * (25.0 * size)).as_dvec3()));
    }
    let to = play.to(1, spot);
    if t < 240 {
        play.steer(1, along, -1.0, 0.0, false);
    } else if t < 600 && to.with_y(0.0).length() > size {
        let walk = (0.1 * to.with_y(0.0)).clamp_length_max(1.0);
        let steer = Steer { aim: along, walk, ahead: 0.0, up: (0.3 * to.y).clamp(-0.09, 1.0), burst: false };
        play.send(1, Command::Steer(steer));
    } else {
        play.steer(1, along, 0.0, up, false);
    }
}

/// Glides without a key, brakes until it hovers, stays there, goes back, rises, flies on, glides to a side and lands.
fn glide_and_brake(play: &mut Play, tick: u32, age: usize, style: Style) {
    if tick == 0 {
        play.join(1, AGES[age], play.over("cliffs", 250.0));
        play.send(1, Command::SetStyle(style));
    }
    let part = tick / 300;
    let (ahead, up, burst) = match part {
        0 => (1.0, 0.0, false),
        1..=2 | 4 | 8 => (0.0, 0.0, false),
        3 | 5 => (-1.0, 0.0, false),
        6 => (0.0, 1.0, false),
        7 => (1.0, 0.0, true),
        9 => (-0.5, 0.5, true),
        10 => (1.0, -1.0, false),
        _ => (0.0, -1.0, false),
    };
    let aim = circle(if part == 2 { 0.4 * seconds(tick) - 5.9 } else { -1.9 }, 0.0);
    play.steer(1, aim, ahead, up, burst);
    if part == 8 {
        play.send(1, Command::Steer(Steer { aim, walk: aim.cross(Vec3::Y), ..Default::default() }));
    }
}

/// As the game steers while its window is not in front.
fn nobody_steers(play: &mut Play, tick: u32) {
    if tick == 0 {
        play.join(1, ADULT, play.over("cliffs", 150.0));
        play.join(2, HATCHLING, play.over("meadow", 60.0));
        play.join(3, 0.5 * ADULT, play.over("meadow", 1.0));
    }
    for player in 1..=3 {
        if tick < 300 {
            play.steer(player, circle(0.2 * seconds(tick), 0.0), 1.0, 0.0, false);
        } else if let Some(steer) = play.me(player).map(|me| me.waits(circle(1.0, 0.0))) {
            play.send(player, Command::Steer(steer));
        }
    }
}
