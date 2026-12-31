//! Writes down what the simulation does in many scenarios, to see whether a change of the code changed the game.
//!
//! ```text
//! cargo run --release -p sim --example record -- <assets> <folder> [part of a name]
//! cargo run --release -p sim --example record -- compare <folder> <other folder>
//! ```
//!
//! Run it with the old code and with the new one on the same PC, and compare the two folders. Never compare with what
//! another PC wrote: its processor may round differently. A file has a line for each tick with the time and a
//! fingerprint of all bits of the dragons, the sheep, the trout, the fire and the drops of breath, and every second also
//! some numbers to read. Its last lines count what happened.
//!
//! Each scenario runs twice. The second time it is saved, and loaded into a new simulation, again and again. So
//! whatever a save forgets shows too, although it is in no snapshot.

mod crashes;
mod fights;
mod play;
mod scenarios;
mod setup;
mod tally;
mod waters;

use std::error::Error;
use std::fmt::Write;
use std::fs;
use std::path::{Path, PathBuf};

use protocol::Snapshot;
use rayon::prelude::*;
use serde::Serialize;

use scenarios::Scenario;
use setup::World;

/// Ticks between two saves in the second run. Not a round number, so that they fall into the middle of things.
const SAVES: u32 = 157;

/// FNV-1a. The one of the standard library may change with the next Rust.
fn fingerprint(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3))
}

/// Of everything in it, bit by bit.
fn print(part: &impl Serialize) -> u64 {
    fingerprint(&postcard::to_stdvec(part).expect("what a client gets can always be written"))
}

/// The line of a tick. It names every part of a snapshot, so whoever adds one has to add it here.
fn line(now: &Snapshot, drops: &[Vec<u8>]) -> String {
    let Snapshot { tick, hour, time, dragons, sheep, trout, lit } = now;
    let prints = [print(dragons), print(sheep), print(trout), print(lit), fingerprint(&drops.concat())];
    prints.iter().fold(format!("{tick} {hour:?} {time:?}"), |line, print| format!("{line} {print:016x}"))
}

fn record(world: &World, scenario: &Scenario, saves: bool) -> String {
    let mut out = String::new();
    let (mut play, mut tally) = (play::Play::new(world, scenario.seed()), tally::Tally::default());
    for tick in 0..scenario.ticks {
        (scenario.players)(&mut play, tick);
        let before = std::mem::take(&mut play.now);
        play.step();
        tally.follow(&before, &play.now);
        if saves && tick % SAVES == SAVES - 1 {
            play.reload();
        }
        let now = &play.now;
        let drops: Vec<_> = now.dragons.iter().map(|dragon| play.drops.bytes(dragon.id)).collect();
        writeln!(out, "{}", line(now, &drops)).unwrap();
        if tick % 60 == 59 {
            let burns = setup::burns(&play.sim);
            writeln!(out, "  burnt {:016x}, {} trees", print(burns), burns.trees().0.len()).unwrap();
            for dragon in now.dragons.iter().take(4) {
                let p = dragon.pose.position;
                let numbers = [dragon.reserve, dragon.fuel, dragon.fed, dragon.water, dragon.velocity.length()];
                let hunt = (dragon.prey, dragon.hunts, dragon.recharging);
                writeln!(out, "  {:?} {:?} at {:.2} {:.2} {:.2}, {numbers:?} {hunt:?}", dragon.id, dragon.pose.mode, p.x, p.y, p.z)
                    .unwrap();
                let (touch, falls) = (dragon.touch, (dragon.hit, dragon.tumbles));
                writeln!(out, "    {:?} {touch:?} {falls:?} pool {:?} {}", dragon.fight, dragon.pool, dragon.drinks).unwrap();
            }
            let count = |what: fn(&protocol::Sheep) -> bool| now.sheep.iter().filter(|sheep| what(sheep)).count();
            let loose = count(|sheep| sheep.loose.is_some());
            let held = count(|sheep| sheep.loose.is_some_and(|loose| loose.held.is_some()));
            let toasted = now.sheep.iter().map(|sheep| sheep.toasted).sum::<f32>();
            writeln!(out, "  {} sheep, {loose} loose, {held} held, toasted {toasted:?}", now.sheep.len()).unwrap();
            if let Some(trout) = now.trout.first() {
                writeln!(out, "  {} trout, the first {trout:?}", now.trout.len()).unwrap();
            }
        }
    }
    out + &tally.text()
}

/// Names the first line in which two folders differ, for each scenario. Gives the number of scenarios that do.
fn compare(one: &Path, other: &Path) -> Result<usize, Box<dyn Error>> {
    let names = |folder: &Path| -> Result<Vec<String>, Box<dyn Error>> {
        let mut names: Vec<_> =
            fs::read_dir(folder)?.map(|file| Ok(file?.file_name().to_string_lossy().into())).collect::<Result<_, Box<dyn Error>>>()?;
        names.sort();
        Ok(names)
    };
    let (all, others) = (names(one)?, names(other)?);
    if all != others || all.is_empty() {
        return Err(format!("the folders don't have the same scenarios: {all:?} and {others:?}").into());
    }
    let mut differ = 0;
    for name in &all {
        let (a, b) = (fs::read_to_string(one.join(name))?, fs::read_to_string(other.join(name))?);
        if a == b {
            continue;
        }
        differ += 1;
        let line = a.lines().zip(b.lines()).position(|(a, b)| a != b);
        let line = line.unwrap_or(a.lines().count().min(b.lines().count()));
        let show = |text: &str| text.lines().nth(line).unwrap_or("nothing").to_owned();
        println!("{name}: differs from line {}\n    {}\n    {}", line + 1, show(&a), show(&b));
    }
    println!("{} of {} recordings are the same", all.len() - differ, all.len());
    Ok(differ)
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let texts: Vec<&str> = args.iter().map(String::as_str).collect();
    let (assets, folder, part) = match texts[..] {
        ["compare", one, other] => {
            let differ = compare(Path::new(one), Path::new(other))?;
            return if differ == 0 { Ok(()) } else { Err(format!("{differ} recordings differ").into()) };
        }
        [assets, folder] => (assets, PathBuf::from(folder), ""),
        [assets, folder, part] => (assets, PathBuf::from(folder), part),
        _ => return Err("record <assets> <folder> [part of a name], or record compare <folder> <other folder>".into()),
    };
    fs::create_dir_all(&folder)?;
    let world = World::read(Path::new(assets))?;
    let all = [scenarios::SCENARIOS, fights::SCENARIOS, waters::SCENARIOS, crashes::SCENARIOS].concat();
    let runs: Vec<_> = all.iter().filter(|scenario| scenario.name.contains(part)).flat_map(|one| [(one, false), (one, true)]).collect();
    runs.par_iter().try_for_each(|(scenario, saves)| {
        let name = format!("{}{}.txt", scenario.name, if *saves { "-saved" } else { "" });
        fs::write(folder.join(name), record(&world, scenario, *saves))
    })?;
    println!("{} recordings in {}", runs.len(), folder.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use dragon_core::PlayerId;
    use protocol::{Command, Order};

    use super::*;

    /// Turns every single bit of a snapshot around, and looks whether its line says so.
    #[test]
    fn a_line_changes_with_every_bit() {
        let world = World::read(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets"))).unwrap();
        let mut sim = world.begin(setup::Tuned::default());
        let order = |command| Order { player: PlayerId(1), command };
        sim.step(&[order(Command::Join), order(Command::Duel(Some(900.0)))]);
        let mut now = sim.snapshot();
        now.sheep.truncate(1);
        now.trout.truncate(1);
        let (bytes, drops) = (postcard::to_stdvec(&now).unwrap(), [vec![1, 2, 3]]);
        let old = line(&now, &drops);
        let mut tried = 0;
        for bit in 0..8 * bytes.len() {
            let mut other = bytes.clone();
            other[bit / 8] ^= 1 << (bit % 8);
            // Some of them make no snapshot, or the same one in more bytes.
            let Ok(other) = postcard::from_bytes::<Snapshot>(&other) else { continue };
            if postcard::to_stdvec(&other).unwrap() == bytes {
                continue;
            }
            tried += 1;
            assert_ne!(line(&other, &drops), old, "bit {bit}");
        }
        assert!(tried > 7 * bytes.len(), "{tried} bits in {} bytes", bytes.len());
        assert_ne!(line(&now, &[vec![1, 2, 2]]), old);
    }
}
