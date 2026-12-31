//! Writes down what a player would see and hear, without a window, a graphics card or a sound card: where the camera
//! is and how hits shake it, the symbols in the world, the hints, the hotbar with its slots and the health, the arrow to
//! an opponent, the dust, the rings on the water and every sound. It is for comparing old code with new code on the same
//! PC, like the example `record` in `sim`.
//!
//!     cargo run --release -p client --example look -- <assets> <file>

#[allow(unused)]
#[path = "../src/abilities.rs"]
mod abilities;
#[allow(unused)]
#[path = "../src/arrow.rs"]
mod arrow;
#[allow(unused)]
#[path = "../src/duel.rs"]
mod duel;
#[allow(unused)]
#[path = "../src/eye.rs"]
mod eye;
#[allow(unused)]
#[path = "../src/game.rs"]
mod game;
#[allow(unused)]
#[path = "../src/health.rs"]
mod health;
#[allow(unused)]
#[path = "../src/hints.rs"]
mod hints;
#[allow(unused)]
#[path = "../src/hotbar.rs"]
mod hotbar;
#[allow(unused)]
#[path = "../src/keys.rs"]
mod keys;
#[allow(unused)]
#[path = "../src/link.rs"]
mod link;
#[allow(unused)]
#[path = "../src/marks.rs"]
mod marks;
#[allow(unused)]
#[path = "../src/pools.rs"]
mod pools;
#[allow(unused)]
#[path = "../src/sound/mod.rs"]
mod sound;
#[allow(unused)]
#[path = "../src/symbols.rs"]
mod symbols;

use std::collections::HashSet;
use std::error::Error;
use std::fmt::Write;
use std::path::Path;

use dragon_core::TICK;
use flight::anatomy::{ADULT, HATCHLING, size_of};
use glam::{DVec3, Vec3};
use protocol::{Command, Mode, Snapshot, Steer};
use winit::event::MouseButton;
use winit::keyboard::KeyCode;

use abilities::states;
use arrow::{Arrow, Target};
use duel::Duel;
use eye::{Eye, Followed};
use game::Game;
use hints::Hints;
use hotbar::Hotbar;
use keys::{Ability, Button, Dodge, Held, MOVES, Tap, Wish};
use marks::Marks;
use pools::Pools;

const SIZE: [f32; 2] = [1600.0, 900.0];
/// The camera looks down a little on whatever the player aims at.
const ABOVE: f32 = 0.10;

/// The program without its window. Only this part knows the names of the client. It has to do what `main.rs` does, in the
/// same order.
struct Program {
    game: Game,
    eye: Eye,
    held: Held,
    tap: Tap,
    dodge: Dodge,
    hints: Hints,
    hotbar: Hotbar,
    duel: Duel,
    arrow: Arrow,
    marks: Marks,
    pools: Pools,
    flies: bool,
    carries: bool,
    /// The keys and buttons that are down.
    down: HashSet<KeyCode>,
    clicks: HashSet<MouseButton>,
    /// What was last written about dust and rings, which stay the same for a while.
    dust: String,
    rings: String,
}

impl Program {
    fn new(assets: &Path) -> Result<Self, Box<dyn Error>> {
        Ok(Self {
            game: Game::new(assets)?,
            eye: Eye::new(0.4),
            held: Held::default(),
            tap: Tap::default(),
            dodge: Dodge::default(),
            hints: Hints::default(),
            hotbar: Hotbar::default(),
            duel: Duel::default(),
            arrow: Arrow::default(),
            marks: Marks::default(),
            pools: Pools::default(),
            flies: false,
            carries: false,
            down: HashSet::new(),
            clicks: HashSet::new(),
            dust: String::new(),
            rings: String::new(),
        })
    }

    fn send(&mut self, command: Command) {
        self.game.send(command);
    }

    /// Holds a key down, or not.
    fn key(&mut self, key: KeyCode, on: bool) {
        if on == self.down.contains(&key) {
            return;
        }
        if on {
            self.down.insert(key)
        } else {
            self.down.remove(&key)
        };
        self.held.set(key, on);
        match key {
            keys::USE => {
                let wish = self.tap.press(on && self.eye.free.is_none(), self.carries);
                self.wishes(wish);
            }
            keys::LOOK => self.eye.look_around(on),
            KeyCode::KeyO if on => {
                self.game.duel();
                self.game.sounds.toggle(true);
                self.duel.call(true, self.game.caved());
            }
            KeyCode::KeyL if on => {
                if self.game.part() {
                    self.game.sounds.toggle(false);
                    self.duel.call(false, false);
                }
            }
            KeyCode::F4 if on => self.game.link.carry = self.game.link.carry.next(),
            _ => self.slot(Button::Key(key), on),
        }
    }

    fn click(&mut self, button: MouseButton, on: bool) {
        if on != self.clicks.contains(&button) {
            if on {
                self.clicks.insert(button)
            } else {
                self.clicks.remove(&button)
            };
            self.slot(Button::Mouse(button), on);
        }
    }

    fn slot(&mut self, button: Button, down: bool) {
        let Some(ability) = keys::slot(button).and_then(|slot| MOVES[slot]) else { return };
        let away = self.eye.free.is_some() && matches!(ability, Ability::Bite | Ability::Dodge);
        let down = down && !away;
        match ability {
            Ability::Bite => self.game.bite(down),
            Ability::Fire => self.game.breathe(down),
            Ability::Dodge if down && self.flies => self.dodge.press(),
            Ability::Roar if down => self.game.call(),
            _ => {}
        }
    }

    fn wishes(&mut self, wish: Option<Wish>) {
        match wish {
            Some(Wish::Hunt(on)) => self.game.hunt(on),
            Some(Wish::Drop) => self.game.send(Command::Drop),
            None => {}
        }
    }

    /// Looks along a way, as with the mouse.
    fn aim(&mut self, to: Vec3) {
        self.eye.yaw = to.x.atan2(-to.z);
        self.eye.pitch = (to.y.atan2(to.with_y(0.0).length()) - ABOVE).clamp(-1.4, 1.4);
    }

    /// One picture, with everything in it that is not in the graphics card.
    fn frame(&mut self, out: &mut String, frame: u32) -> Result<Snapshot, std::fmt::Error> {
        let (seconds, short) = (TICK, TICK as f32);
        let wish = self.held.wish();
        if self.eye.free.is_some() {
            self.eye.fly(wish, self.held.fast(), seconds);
            self.game.wait(self.eye.aim(0.0).with_y(0.0));
        } else {
            let share = if self.held.slow() && !self.flies { 0.4 } else { 1.0 };
            let (aim, walk) = (self.eye.aim(0.0), self.eye.walk(wish) * share);
            let burst = self.held.fast() && wish != Vec3::ZERO;
            self.game.steer(Steer { aim, walk, ahead: wish.z * share, up: wish.y, burst });
        }
        if let Some([right, up]) = self.dodge.follow(&self.held, short) {
            self.game.send(Command::Snap(self.eye.walk(Vec3::X) * right + Vec3::Y * up));
            self.duel.dodges();
        }
        let held_on = self.tap.follow(self.carries, short);
        self.wishes(held_on);

        let shown = self.game.pass(seconds);
        let mut dragons = self.game.dragons(short, &shown);
        let me = self.game.me(&shown);
        self.flies = me.is_some_and(|dragon| dragon.pose.mode == Mode::Air);
        let prey = me.filter(|me| me.hunts && !self.flies).and_then(|me| shown.sheep.iter().find(|sheep| Some(sheep.id) == me.prey));
        let followed = Followed::new(me);
        let foe = Duel::foe(me, &shown);
        self.duel.follow(me, foe, short);
        self.eye.watch(foe.map(|foe| foe.pose.position), self.duel.shake);
        let felt = std::mem::take(&mut self.game.felt);
        felt.iter().for_each(|felt| self.eye.feel(felt.way, felt.hard));
        self.eye.follow(prey.map(|sheep| sheep.middle()), &followed, short);
        let held = me.and_then(|me| shown.sheep.iter().find_map(|sheep| sheep.held_by(me.id)));
        self.carries = held.is_some();
        self.eye.glance(held, &followed, short);
        self.hints.follow(me, &shown, self.game.hunts(), short);
        let voice = me.map_or(1.0, |me| self.game.sounds.voice(me.id, shown.time));
        let camera = self.eye.look(&followed, &self.game.scene.island, seconds);
        let target = Target::new(me, foe);
        let aspect = SIZE[0] / SIZE[1];
        self.arrow.follow(&camera, aspect, target, short);
        let near = target.is_some_and(|target| target.far < 40.0);
        let dodge = keys::key_of(&MOVES, Ability::Dodge);
        self.duel.hint(self.arrow.lost(), foe.is_some() && self.eye.looks_around(), near && self.flies, dodge);
        dragons.extend(self.game.family(short, camera.eye));
        let fires = self.game.fires(&shown, &dragons);
        let sheep = self.game.sheep(short, &shown, &dragons, camera.eye);
        let trout = self.game.trout(short, &shown, camera.eye);
        let heard = sound::written(&mut self.game, &shown, camera, self.eye.free.is_some(), &fires);

        let steers = self.game.me(&shown).filter(|_| self.eye.free.is_none());
        let island = &self.game.scene.island;
        self.marks.follow(steers, &shown, &camera, aspect, |at| island.hides(camera.eye, at), short);
        self.pools.follow(steers, |at| island.hides(camera.eye, at), short);
        let (mut signs, mut words) = self.marks.draw(&camera, SIZE);
        self.pools.draw(&camera, SIZE, &mut signs, &mut words);
        let states = steers.map(|me| (me, states(me, &shown, &MOVES, held, voice)));
        self.hotbar.follow(states.as_ref(), short);
        // The pointer goes over the slots, the dials and the meters.
        let pointer = [300.0 + (frame % 500) as f32 * 2.0, if frame % 1000 < 500 { 850.0 } else { 800.0 }];
        self.hotbar.draw(SIZE, states.as_ref(), Some(pointer));
        let arrow = self.arrow.draw(SIZE);
        let hints = self.hints.lines(SIZE, self.hotbar.top);
        let told = self.duel.lines(SIZE, self.hotbar.top);

        writeln!(out, "{frame} {camera:?}")?;
        writeln!(out, "  marks {signs:?} {words:?}")?;
        writeln!(out, "  words {hints:?} {told:?}")?;
        writeln!(out, "  bar {:?} {:?} {:?}", self.hotbar.tiles, self.hotbar.signs, self.hotbar.lines)?;
        let slots = states.as_ref().map(|(_, states)| states);
        writeln!(out, "  slots {slots:?}, arrow {arrow:?}, felt {felt:?}, shakes {:?}", self.duel.shake)?;
        writeln!(out, "  sound {heard}")?;
        news(out, "dust", &mut self.dust, format!("{:?}", self.game.dust))?;
        news(out, "rings", &mut self.rings, format!("{:?}", self.game.rings))?;
        let bones = |animals: &[render::Animal]| animals.iter().map(|one| one.bones.len() as f32 + bone(one)).sum::<f32>();
        let drops = fires.iter().map(|fire| fire.drops.len()).sum::<usize>();
        let all = [bones(&dragons), bones(&sheep), bones(&trout)];
        writeln!(out, "  bones {all:?}, {} fires with {drops} drops", fires.len())?;
        Ok(shown)
    }
}

/// Writes something down if it has changed.
fn news(out: &mut String, what: &str, old: &mut String, new: String) -> std::fmt::Result {
    if *old != new {
        writeln!(out, "  {what} {new}")?;
        *old = new;
    }
    Ok(())
}

/// All numbers of a pose in one.
fn bone(animal: &render::Animal) -> f32 {
    animal.bones.iter().flat_map(|bone| bone.to_cols_array()).enumerate().map(|(i, x)| x * (1.0 + i as f32 * 0.001)).sum()
}

const W: KeyCode = KeyCode::KeyW;
const E: KeyCode = KeyCode::KeyE;
const FIRE: MouseButton = MouseButton::Right;
const DODGE: MouseButton = MouseButton::Left;

/// Puts the dragon somewhere, and lets go of all keys.
fn moves(program: &mut Program, mass: f32, hour: f32, to: DVec3) {
    for key in program.down.clone() {
        program.key(key, false);
    }
    [FIRE, DODGE].into_iter().for_each(|button| program.click(button, false));
    program.send(Command::SetMass(mass));
    program.send(Command::SetHour(hour));
    program.send(Command::Move(to));
}

/// What the hand on the mouse and the keyboard does.
fn hands(program: &mut Program, part: u32) {
    program.key(W, (60..1500).contains(&part) || part > 2300);
    program.key(KeyCode::Space, (100..200).contains(&part) || (1500..1560).contains(&part));
    program.key(KeyCode::ShiftLeft, (400..700).contains(&part));
    program.key(KeyCode::KeyA, (800..900).contains(&part));
    program.key(KeyCode::KeyS, (1560..1700).contains(&part));
    program.key(KeyCode::ControlLeft, (1700..2300).contains(&part));
    program.key(E, part % 1000 > 300 && part % 1000 < 900);
    program.key(keys::LOOK, (950..1100).contains(&part));
    program.key(KeyCode::KeyR, part % 2400 > 2380);
    program.key(KeyCode::KeyQ, (1300..1390).contains(&part));
    program.click(FIRE, (2000..2250).contains(&part));
    program.click(DODGE, part % 700 == 650);
    if part % 300 < 60 {
        program.eye.turn(f64::from(part % 7) * 3.0, if part % 600 < 300 { 1.5 } else { -1.5 });
    }
    match part {
        1200 | 1210 => program.eye.wheel(2.0),
        1400 => program.eye.wheel(-3.0),
        2500 => program.eye.free = Some(Followed::new(None).at + DVec3::Y * 200.0),
        2600 => program.eye.free = None,
        _ => {}
    }
}

/// Flies over the nearest sheep until it has one, carries it for some seconds, and then drops it, or eats it.
fn hunts(program: &mut Program, shown: &Snapshot, carried: &mut u32) {
    let Some(me) = program.game.me(shown) else { return };
    program.key(W, true);
    if shown.sheep.iter().any(|sheep| sheep.held_by(me.id).is_some()) {
        *carried += 1;
        program.eye.pitch = 0.1;
        // A short press drops it, and a long one eats it.
        let drops = me.mass < 1000.0 && (400..405).contains(carried);
        program.key(E, drops || *carried > 500);
        return;
    }
    *carried = 0;
    let at = me.pose.position;
    let near = |a: &&protocol::Sheep, b: &&protocol::Sheep| a.position.distance(at).total_cmp(&b.position.distance(at));
    let Some(sheep) = shown.sheep.iter().min_by(near) else { return };
    program.aim((sheep.middle() - at).as_vec3());
    program.key(E, true);
}

/// Calls an opponent, looks around for it, attacks it, dodges and breathes fire, stands still for a while, and sends it
/// away in the end.
fn fights(program: &mut Program, shown: &Snapshot, part: u32) {
    program.key(KeyCode::KeyO, (60..70).contains(&part));
    program.key(KeyCode::KeyL, (3500..3510).contains(&part));
    program.key(keys::LOOK, (200..500).contains(&part));
    let Some((me, foe)) = program.game.me(shown).and_then(|me| Some((me, Duel::foe(Some(me), shown)?))) else {
        program.key(W, true);
        return;
    };
    let to = (foe.pose.position - me.pose.position).as_vec3();
    let bites = to.length() - (me.velocity - foe.velocity).dot(to.normalize_or_zero()) * 0.4 < 5.0 * size_of(me.mass);
    let threat = foe.fight.bite != protocol::combat::Bite::Rest;
    let attacks = (500..1800).contains(&part);
    program.key(W, part < 1800);
    program.key(KeyCode::ShiftLeft, attacks);
    program.key(KeyCode::KeyD, threat && part > 1200);
    program.key(KeyCode::KeyQ, attacks && bites);
    program.click(DODGE, threat && part > 1200 && part % 40 < 5);
    program.click(FIRE, (1500..1700).contains(&part) || (2300..2400).contains(&part));
    if attacks {
        program.aim(to);
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [assets, file] = &args[..] else { return Err("look <assets> <file>".into()) };
    let mut program = Program::new(Path::new(assets))?;
    let island = program.game.scene.island.clone();
    let (mut out, mut shown, mut carried) = (String::new(), program.game.pass(0.0), 0);

    let near = |x: f64, z: f64, high: f64| DVec3::new(x, f64::from(island.height(x, z)) + high, z);
    let [x, z] = island.info.lake.middle.map(f64::from);
    let lake = DVec3::new(x, island.info.lake.level.into(), z);
    let edge = (0..2000).map(|i| z + 0.25 * f64::from(i)).find(|z| island.water(x, *z).is_none()).ok_or("a shore of the lake")?;
    let cave = &island.info.cave;
    let cliff = cave.mouth + DVec3::Y * 22.0;
    let meadow = island.place("meadow").ok_or("the meadow")?;
    let shoal = shown.trout[0].position;

    for frame in 0..20_400 {
        match frame {
            // Beside a flock, on the way to one in the air, and as a hatchling in the lake at night.
            0 => moves(&mut program, ADULT, 9.0, near(1000.0, 880.0, 1.0)),
            3000 => moves(&mut program, ADULT, 12.0, near(-1000.0, 1700.0, 50.0)),
            6000 => moves(&mut program, HATCHLING, 22.0, lake),
            // A fight.
            9000 => moves(&mut program, 0.5 * ADULT, 12.0, meadow + DVec3::Y * 120.0),
            // Thirsty at the shore.
            12_600 => moves(&mut program, ADULT, 15.0, near(x, edge + 4.0, 0.5)),
            // Into a cliff, and into the ground.
            14_400 => moves(&mut program, 0.5 * ADULT, 11.0, cliff + cave.out.as_dvec3() * 120.0 + DVec3::Y * 30.0),
            15_300 => moves(&mut program, ADULT, 11.0, meadow + DVec3::Y * 110.0),
            // Beside trout in the evening, and then with a camera under water.
            16_200 => moves(&mut program, HATCHLING, 19.0, shoal + DVec3::Y * 0.5),
            // An opponent waits outside of the cave, and messages are late.
            18_600 => moves(&mut program, HATCHLING, 12.0, island.place("nest").ok_or("the nest")? + DVec3::Y),
            _ => {}
        }
        let own = program.game.me(&shown).map_or(DVec3::ZERO, |me| me.pose.position);
        match frame {
            3060..5400 => hunts(&mut program, &shown, &mut carried),
            0..9000 => hands(&mut program, frame % 3000),
            9000..12_600 => fights(&mut program, &shown, frame - 9000),
            12_600..14_400 => {
                program.aim(Vec3::new(0.0, -0.1, -1.0));
                // Once shortly, and then until it is full.
                program.key(E, (12_800..12_810).contains(&frame) || (13_300..14_200).contains(&frame));
            }
            14_400..16_200 => {
                let to = if frame < 15_300 { cliff } else { meadow };
                let falls = (frame - 14_400) % 900 < 600;
                program.key(W, falls);
                program.key(KeyCode::ShiftLeft, falls);
                if falls {
                    program.aim((to - own).as_vec3());
                }
            }
            16_200..18_600 => {
                program.eye.turn(f64::from(frame % 5), 0.0);
                program.key(W, (17_000..17_200).contains(&frame));
                if frame == 17_300 {
                    program.eye.free = Some(shoal + DVec3::Y * 0.1);
                }
                if frame == 18_500 {
                    program.eye.free = None;
                }
            }
            _ => {
                program.aim(cave.out);
                program.key(KeyCode::KeyO, (18_700..18_710).contains(&frame));
                program.key(KeyCode::F4, frame == 18_800 || frame == 18_900);
                program.key(W, frame > 19_300);
                program.key(KeyCode::Space, frame > 19_600);
            }
        }
        shown = program.frame(&mut out, frame)?;
    }
    std::fs::write(file, out)?;
    Ok(())
}
