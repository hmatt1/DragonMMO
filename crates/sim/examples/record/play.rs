//! Players for the recordings. They only know what a snapshot says, as real ones do.

use std::ops::Range;

use dragon_core::glam::{DVec3, Vec3};
use dragon_core::{EntityId, PlayerId};
use flight::anatomy::size_of;
use protocol::{Command, Dragon, Limb, Mode, Order, Sheep, Snapshot, Steer};
use sim::{Save, Simulation};

use crate::setup::{Drops, Tuned, World};

pub struct Play<'a> {
    pub world: &'a World,
    pub sim: Simulation,
    pub now: Snapshot,
    pub drops: Drops,
    /// What a scenario remembers: a place, a way, and whether something has happened, and in which tick.
    pub goal: DVec3,
    pub way: Vec3,
    pub done: bool,
    pub since: u32,
    tuned: Tuned,
    orders: Vec<Order>,
    luck: u32,
}

impl<'a> Play<'a> {
    pub fn new(world: &'a World, seed: u32) -> Self {
        let tuned = Tuned::default();
        let mut sim = world.begin(tuned);
        let now = sim.snapshot();
        Self {
            world,
            sim,
            now,
            drops: Drops::default(),
            goal: DVec3::ZERO,
            way: Vec3::NEG_Z,
            done: false,
            since: 0,
            tuned,
            orders: Vec::new(),
            luck: seed,
        }
    }

    /// Begins anew with other numbers, which also decide what lives there.
    pub fn begin(&mut self, tuned: Tuned) {
        (self.sim, self.tuned) = (self.world.begin(tuned), tuned);
        self.now = self.sim.snapshot();
    }

    /// Changes the numbers while it runs.
    pub fn tune(&mut self, tuned: Tuned) {
        self.world.tune(&mut self.sim, tuned);
        self.tuned = tuned;
    }

    pub fn send(&mut self, player: u32, command: Command) {
        self.orders.push(Order { player: PlayerId(player), command });
    }

    pub fn step(&mut self) {
        self.sim.step(&std::mem::take(&mut self.orders));
        self.now = self.sim.snapshot();
        self.drops.follow(self.world, self.tuned, &self.now);
    }

    /// Goes on in a new simulation that only knows the save, and has the same numbers.
    pub fn reload(&mut self) {
        let bytes = self.sim.save().to_bytes();
        self.sim = self.world.begin(self.tuned);
        self.sim.load(&Save::from_bytes(&bytes).expect("it was saved a moment ago"));
    }

    /// From 0 to 1, the same in each run.
    pub fn random(&mut self) -> f32 {
        self.luck = self.luck.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.luck >> 8) as f32 / (1 << 24) as f32
    }

    pub fn me(&self, player: u32) -> Option<&Dragon> {
        self.now.of(PlayerId(player))
    }

    /// Whom a dragon fights, or else the first one that nobody steers.
    pub fn foe(&self, player: u32) -> Option<&Dragon> {
        let foe = self.me(player)?.fight.foe;
        let known = self.now.dragons.iter().find(|dragon| Some(dragon.id) == foe);
        known.or_else(|| self.now.dragons.iter().find(|dragon| dragon.player.is_none()))
    }

    pub fn place(&self, name: &str) -> DVec3 {
        self.world.island.place(name).expect("a place of the island")
    }

    /// A place some metres above the ground.
    pub fn above(&self, x: f64, z: f64, high: f64) -> DVec3 {
        DVec3::new(x, f64::from(self.world.island.height(x, z)) + high, z)
    }

    /// The same above a place with a name.
    pub fn over(&self, name: &str, high: f64) -> DVec3 {
        let at = self.place(name);
        self.above(at.x, at.z, high)
    }

    /// The surface of the lake in its middle.
    pub fn lake(&self) -> DVec3 {
        let lake = &self.world.island.info.lake;
        DVec3::new(lake.middle[0].into(), lake.level.into(), lake.middle[1].into())
    }

    pub fn high(&self, player: u32) -> f64 {
        let p = self.me(player).map_or(DVec3::ZERO, |me| me.pose.position);
        p.y - f64::from(self.world.island.height(p.x, p.z))
    }

    /// From a dragon to a place.
    pub fn to(&self, player: u32, at: DVec3) -> Vec3 {
        self.me(player).map_or(Vec3::NEG_Z, |me| (at - me.pose.position).as_vec3())
    }

    /// Joins with some weight at some place, in one tick.
    pub fn join(&mut self, player: u32, mass: f32, at: DVec3) {
        self.send(player, Command::Join);
        self.send(player, Command::SetMass(mass));
        self.send(player, Command::Move(at));
    }

    pub fn steer(&mut self, player: u32, aim: Vec3, ahead: f32, up: f32, burst: bool) {
        let walk = aim.with_y(0.0).normalize_or_zero() * ahead;
        self.send(player, Command::Steer(Steer { aim: aim.normalize_or(Vec3::NEG_Z), walk, ahead, up, burst }));
    }

    pub fn held(&self, player: u32) -> Option<(EntityId, Limb)> {
        let me = self.me(player)?.id;
        self.now.sheep.iter().find_map(|sheep| Some((sheep.id, sheep.held_by(me)?.0)))
    }

    pub fn nearest(&self, player: u32) -> Option<&Sheep> {
        let at = self.me(player)?.pose.position;
        let free = self.now.sheep.iter().filter(|sheep| sheep.loose.is_none_or(|loose| loose.held.is_none()));
        free.min_by(|a, b| a.position.distance(at).total_cmp(&b.position.distance(at)).then(a.id.cmp(&b.id)))
    }

    /// Looks at the nearest sheep and goes there. In the air it turns around in a wide bow after it missed.
    pub fn chase(&mut self, player: u32) {
        let (Some(me), Some(sheep)) = (self.me(player), self.nearest(player)) else { return };
        let to = (sheep.middle() - me.pose.position).as_vec3();
        let way = me.velocity.with_y(0.0).normalize_or(me.pose.ahead().with_y(0.0));
        let off = way.angle_between(to.with_y(0.0));
        let near = to.length() / size_of(me.mass);
        let past = me.pose.mode == Mode::Air && off > 0.6 && near < 45.0;
        let aim = if past { way.with_y(0.1) } else { to };
        let flies = me.pose.mode == Mode::Air;
        self.steer(player, aim, if flies { 1.0 } else { 0.0 }, 0.0, false);
    }

    /// Flies or walks at somebody and bites, as one does who plays for the first time.
    pub fn attack(&mut self, player: u32, foe: EntityId) {
        let (Some(me), Some(foe)) = (self.me(player), self.now.dragons.iter().find(|dragon| dragon.id == foe)) else { return };
        let to = (foe.pose.position - me.pose.position).as_vec3();
        // The jaws need a moment to shoot out, so it presses a little early.
        let soon = to.length() - (me.velocity - foe.velocity).dot(to.normalize_or_zero()) * 0.4;
        let bites = soon < 5.0 * size_of(me.mass);
        self.steer(player, to, 1.0, 0.0, true);
        self.send(player, Command::Bite(bites));
    }

    /// One of the places around the lake where one can stand, so many metres from the water, and the way to that.
    pub fn shore(&self, which: usize, away: f64) -> (DVec3, Vec3) {
        let island = &self.world.island;
        let middle = self.lake().with_y(0.0);
        let wet = |p: DVec3| island.water(p.x, p.z).is_some();
        let high = |p: DVec3| f64::from(island.height(p.x, p.z));
        let place = |i: u32| {
            let out = DVec3::new(f64::from(i).sin(), 0.0, f64::from(i).cos());
            let edge = (0..4000).map(|k| middle + out * (0.25 * f64::from(k))).find(|p| !wet(*p))?;
            let even = (0..=8).all(|k| (high(edge + out * f64::from(k)) - high(edge)).abs() < 0.35 * f64::from(k) + 0.3);
            let behind = edge + out * 5.0;
            let free = self.world.trunks.top(behind, 6.0).is_none() && !wet(behind);
            let at = edge + out * away;
            (even && free).then(|| (self.above(at.x, at.z, 0.2), -out.as_vec3()))
        };
        let all: Vec<_> = (0..24).filter_map(place).collect();
        all[which % all.len()]
    }

    /// The nearest dry ground beside any of these trout, so many metres from the water, and the way to that.
    pub fn bank(&self, trout: Range<usize>, away: f64) -> (DVec3, Vec3) {
        let island = &self.world.island;
        let wet = |p: DVec3| island.water(p.x, p.z).is_some();
        let ways = self.now.trout[trout].iter().flat_map(|trout| (0..24).map(move |i| (trout.position, i)));
        let places = ways.filter_map(|(middle, i)| {
            let out = DVec3::new(f64::from(i).sin(), 0.0, f64::from(i).cos());
            let far = (1..400).map(|k| 0.25 * f64::from(k)).find(|far| !wet(middle + out * *far))?;
            let at = middle + out * (far + away);
            let free = !wet(at) && self.world.trunks.top(at, 6.0).is_none();
            (free && f64::from(island.height(at.x, at.z)) < middle.y + 3.0).then(|| (far, self.above(at.x, at.z, 0.2), -out.as_vec3()))
        });
        let (_, at, way) = places.min_by(|a, b| a.0.total_cmp(&b.0)).expect("a bank beside the trout");
        (at, way)
    }

    /// A place on the steep rock above the cave, so many metres higher than that, and the way out of the rock.
    pub fn cliff(&self, high: f64) -> (DVec3, Vec3) {
        let cave = &self.world.island.info.cave;
        let out = cave.out.with_y(0.0).normalize();
        let from = cave.mouth + DVec3::Y * high;
        let mut places = (0..800).map(|i| from + out.as_dvec3() * (200.0 - 0.5 * f64::from(i)));
        let at = places.find(|p| f64::from(self.world.island.height(p.x, p.z)) > p.y);
        (at.expect("a cliff above the cave"), out)
    }

    /// A place in the trunk of a tree, seven metres up, and less than sixty metres from another place.
    pub fn tree(&self, near: DVec3) -> DVec3 {
        let mut places = (0..14_400).map(|i| self.above(near.x + f64::from(i % 120) - 60.0, near.z + f64::from(i / 120) - 60.0, 7.0));
        places.find(|p| self.world.trunks.near(*p).is_some_and(|(far, _)| far < 0.3)).expect("a tree near there")
    }
}
