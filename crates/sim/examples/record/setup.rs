//! Everything in the recordings that uses names from inside `sim`: how a world gets its numbers, which of them change
//! while it runs, and what is not in a snapshot. Two versions of the game may differ in all of that, so this is the only
//! file that is not the same in both. Whatever it does has to mean the same.

use std::error::Error;
use std::path::Path;
use std::sync::Arc;

use dragon_core::EntityId;
use flight::Mind;
use protocol::Snapshot;
use sim::breath::Jets;
use sim::sheep::Flock;
use sim::{Land, Numbers, Reflexes, Simulation};
use world::burns::Burns;
use world::island::Island;
use world::trunks::Trunks;

/// Which numbers a simulation has.
#[derive(Clone, Copy, Default)]
pub enum Tuned {
    /// Those in the data files.
    #[default]
    Usual,
    /// Some others of each feature.
    Changed,
    /// Other ones for fights.
    Fierce,
    /// New dragons have little water in them.
    Thirsty,
    /// The same, and the only flock is at this place, in metres to the east and to the south.
    ThirstyShepherd(f64, f64),
}

pub struct World {
    pub island: Arc<Island>,
    pub trunks: Arc<Trunks>,
    mind: Reflexes,
    numbers: Numbers,
}

impl World {
    pub fn read(assets: &Path) -> Result<Self, Box<dyn Error>> {
        let island = Arc::new(Island::load(&assets.join("island"))?);
        let nature = world::read_text(assets.join("data/nature.ron"))?;
        let trunks = Arc::new(Trunks::new(&island, &nature));
        let mind = Reflexes(Arc::new(Mind::load(assets.join("data/flight.mind"))?));
        Ok(Self { island, trunks, mind, numbers: Numbers::read(&assets.join("data"))? })
    }

    fn land(&self) -> Land {
        Land { island: self.island.clone(), trunks: self.trunks.clone() }
    }

    pub fn begin(&self, tuned: Tuned) -> Simulation {
        Simulation::new(self.land(), self.mind.clone(), self.numbers(tuned))
    }

    /// Changes the numbers of a simulation that runs, as F5 does it.
    pub fn tune(&self, sim: &mut Simulation, tuned: Tuned) {
        sim.tune(self.numbers(tuned));
    }

    fn numbers(&self, tuned: Tuned) -> Numbers {
        let mut numbers = self.numbers.clone();
        match tuned {
            Tuned::Usual => {}
            Tuned::Changed => {
                numbers.weather.day_minutes = 10.0;
                numbers.diet.lasts = 0.5;
                numbers.diet.dry = 4.0;
                numbers.diet.drink = 3.0;
                numbers.spray.lasts = 3.0;
                numbers.spray.refills = 9.0;
                numbers.flocks.run = 7.0;
                numbers.flocks.flee = 120.0;
                numbers.shoals.cruise = 0.7;
                numbers.shoals.flee = 40.0;
                numbers.shoals.rises = 10.0;
                numbers.hunting.roasts = 0.3;
                numbers.hunting.eats = 0.2;
            }
            Tuned::Fierce => {
                numbers.rules.bite.damage = 25.0;
                numbers.rules.bite.again = 0.8;
                numbers.rules.fire.damage = 12.0;
                numbers.rules.fire.lasts = 8.0;
                numbers.rules.crash.damage = 80.0;
                numbers.rules.weight = 1.0;
                numbers.rules.calm = 2.0;
                numbers.rules.heals = 20.0;
                numbers.rules.rests = 6.0;
                numbers.minds.reacts = 0.1;
                numbers.minds.thinks = 0.2;
                numbers.minds.warns = 0.5;
                numbers.minds.bites = 1.0;
                numbers.minds.dodges = 0.9;
            }
            Tuned::Thirsty => numbers.diet.water = 0.3,
            Tuned::ThirstyShepherd(x, z) => {
                numbers.diet.water = 0.3;
                numbers.flocks.flocks = vec![Flock { at: (x, z), ..numbers.flocks.flocks[0].clone() }];
            }
        }
        numbers
    }
}

/// The drops of breath, as a client makes them from the snapshots.
#[derive(Default)]
pub struct Drops(Jets);

impl Drops {
    pub fn follow(&mut self, world: &World, tuned: Tuned, now: &Snapshot) {
        self.0.follow(&world.numbers(tuned).spray, &world.land(), now);
    }

    /// Where each drop of a dragon is, how fast it is, and its age, with all their bits.
    pub fn bytes(&self, id: EntityId) -> Vec<u8> {
        let drops: Vec<_> = self.0.of(id).iter().map(|drop| (drop.at, drop.velocity, drop.age)).collect();
        postcard::to_stdvec(&drops).expect("drops can always be written")
    }
}

/// Everything that has burned so far.
pub fn burns(sim: &Simulation) -> &Burns {
    sim.burns()
}
