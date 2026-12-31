//! Counts what happened in a recording. It is its last lines, so one sees at once whether a scenario still does what it
//! is for.

use std::collections::{HashMap, HashSet};

use dragon_core::EntityId;
use dragon_core::glam::Vec3;
use flight::anatomy::{GRAVITY, size_of};
use protocol::combat::{Bite, Part};
use protocol::trout::Doing;
use protocol::{Dragon, Mode, Snapshot};

/// So fast into something it is no graze any more, in units of the dragon.
const HARD: f32 = 3.0;

#[derive(Default)]
pub struct Tally {
    old: HashMap<EntityId, Dragon>,
    counts: Vec<(&'static str, u32)>,
}

impl Tally {
    fn add(&mut self, what: &'static str, count: usize) {
        match self.counts.iter_mut().find(|(name, _)| *name == what) {
            Some((_, sum)) => *sum += count as u32,
            None => self.counts.push((what, count as u32)),
        }
    }

    pub fn follow(&mut self, before: &Snapshot, now: &Snapshot) {
        for dragon in &now.dragons {
            let old = self.old.insert(dragon.id, dragon.clone());
            self.dragon(old.as_ref(), dragon);
        }
        let here: HashSet<EntityId> = now.dragons.iter().map(|dragon| dragon.id).collect();
        let gone = |old: &Dragon, player: bool| !here.contains(&old.id) && old.player.is_some() == player;
        let [others, players] = [false, true].map(|player| self.old.values().filter(|old| gone(old, player)).count());
        self.old.retain(|id, _| here.contains(id));
        self.add("opponents gone", others);
        self.add("players gone", players);

        for (what, doing) in [
            ("trout cruise for", Doing::Cruise),
            ("trout hold for", Doing::Hold),
            ("trout rise for", Doing::Rise),
            ("trout leap for", Doing::Leap),
            ("trout flee for", Doing::Flee),
            ("trout hide for", Doing::Hide),
        ] {
            self.add(what, now.trout.iter().filter(|trout| trout.doing == doing).count());
        }
        let held = |shown: &Snapshot| shown.sheep.iter().filter(|sheep| sheep.loose.is_some_and(|loose| loose.held.is_some())).count();
        self.add("sheep caught", held(now).saturating_sub(held(before)));
        self.add("sheep let go or eaten", held(before).saturating_sub(held(now)));
    }

    fn dragon(&mut self, old: Option<&Dragon>, now: &Dragon) {
        let unit = (GRAVITY * size_of(now.mass)).sqrt();
        let (mode, speed) = (now.pose.mode, now.velocity.length() / unit);
        let slides = now.touch.out != Vec3::ZERO && now.touch.slides.length() > 1.6 * unit;
        let feet = now.pose.feet.iter().any(|foot| foot.down > 0.0);
        let flies = mode == Mode::Air && !now.tumbles;
        let level = now.velocity.with_y(0.0).length() / unit;
        for (what, on) in [
            ("on the ground for", mode == Mode::Ground),
            ("in the air for", mode == Mode::Air),
            ("in the water for", mode == Mode::Water),
            ("tumbles for", now.tumbles),
            ("skids on its feet for", slides && feet && flies),
            ("slides on its body for", slides && !feet),
            ("hovers for", flies && speed < 1.5),
            ("drops on the spot for", flies && now.velocity.y < -2.5 * unit && level < 1.5),
            ("burns for", now.fight.burns),
            ("beaten for", now.fight.beaten),
            ("could drink for", now.pool.is_some() && !now.drinks),
            ("drinks for", now.drinks),
            ("breathes fire for", now.breath != Vec3::ZERO),
        ] {
            self.add(what, usize::from(on));
        }
        let Some(old) = old else {
            self.add(if now.player.is_none() { "opponents came" } else { "players came" }, 1);
            return;
        };
        let (was, is) = (&old.fight, &now.fight);
        let begins = now.hit > 0.5 * unit && old.hit < 0.5 * unit;
        let hard = now.hit > HARD * unit;
        for (what, on) in [
            ("grazes", begins && !hard),
            ("hard hits", begins && hard),
            ("crashes", now.tumbles && !old.tumbles),
            ("gets hold of itself", !now.tumbles && old.tumbles),
            ("bites", is.bite == Bite::Lunges && was.bite != Bite::Lunges),
            ("snaps", was.snaps && !is.snaps),
            ("roars", is.calls != was.calls),
            ("catches fire", is.burns && !was.burns),
            ("water puts it out", was.burns && !is.burns && mode == Mode::Water),
            ("gives up", is.beaten && !was.beaten),
            ("can fight again", !is.beaten && was.beaten),
            ("is well again", is.life == 1.0 && was.life < 1.0),
            ("begins to drink", now.drinks && !old.drinks),
            ("is bitten while it drinks", old.drinks && is.blow.map(|blow| blow.count) != was.blow.map(|blow| blow.count)),
            ("is burned while it drinks", old.drinks && is.burns && !was.burns),
            ("gulps", now.pose.gulps[0].floor() > old.pose.gulps[0].floor()),
            ("is full of water", now.water == 1.0 && old.water < 1.0),
            ("goes for a sheep", now.hunts && !old.hunts),
        ] {
            self.add(what, usize::from(on));
        }
        if let Some(blow) = is.blow.filter(|blow| was.blow.is_none_or(|old| old.count != blow.count)) {
            let what = match blow.part {
                Part::Head => "bitten in the head",
                Part::Body => "bitten in the body",
                Part::Wing => "bitten in a wing",
                Part::Tail => "bitten in the tail",
            };
            self.add(what, 1);
        }
    }

    /// All that happened at least once. Whatever goes on for a while is in ticks.
    pub fn text(&self) -> String {
        let all = self.counts.iter().filter(|(_, count)| *count > 0);
        all.map(|(what, count)| format!("sum: {what} {count}\n")).collect()
    }
}
