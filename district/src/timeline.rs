use crate::*;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

pub const SNAPSHOT_VERSION: u32 = 2;
pub const CHECKPOINT: u64 = 10 * YEAR;
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Snapshot {
    pub version: u32,
    pub seed: u64,
    pub seconds: u64,
    pub cells: Vec<Cell>,
    pub buildings: Vec<[Bay; 4]>,
    pub failures: Vec<Failure>,
}

impl Snapshot {
    pub fn fresh(map: &District) -> Self {
        Self {
            version: SNAPSHOT_VERSION,
            seed: map.seed,
            seconds: 0,
            cells: map.sites.iter().map(Cell::init).collect(),
            buildings: map
                .lots
                .iter()
                .map(|l| std::array::from_fn(|k| Bay::new(l, k)))
                .collect(),
            failures: Vec::new(),
        }
    }

    pub fn validate(&self, map: &District) -> Result<(), &'static str> {
        if self.version != SNAPSHOT_VERSION {
            return Err("Unsupported snapshot version");
        }
        if self.seed != map.seed
            || self.seconds > LIMIT
            || self.cells.len() != CELLS
            || self.buildings.len() != map.lots.len()
            || self.failures.len() > map.lots.len() * 32
        {
            return Err("Invalid snapshot dimensions");
        }
        if !self.cells.iter().all(Cell::valid) {
            return Err("Invalid ground state");
        }
        for (i, cell) in self.cells.iter().enumerate() {
            let [x, z] = center(i);
            if cell.exposed
                != map.sites[i]
                    .lot
                    .is_some_and(|id| self.buildings[id][map.lots[id].bay(x, z)].levels == 0)
            {
                return Err("Inconsistent roof state");
            }
        }
        let mut remaining: Vec<_> = map.lots.iter().map(|lot| [lot.floors; 4]).collect();
        let mut time = 0;
        for f in &self.failures {
            if f.time < time
                || f.time > self.seconds
                || f.time == 0
                || !f.time.is_multiple_of(MONTH)
                || f.lot >= map.lots.len()
                || f.bay >= 4
                || f.level == 0
                || f.level != remaining[f.lot][f.bay]
            {
                return Err("Invalid failure sequence");
            }
            time = f.time;
            remaining[f.lot][f.bay] -= 1;
            for frag in f.rubble {
                if !frag.p.iter().all(|d| d.abs() < 200.)
                    || !(0. ..=1.).contains(&frag.radius)
                    || frag.tilt.abs() > 1.
                {
                    return Err("Invalid debris");
                }
            }
        }
        for (id, bays) in self.buildings.iter().enumerate() {
            if !bays
                .iter()
                .enumerate()
                .all(|(k, b)| b.valid(&map.lots[id]) && b.levels == remaining[id][k])
            {
                return Err("Invalid building state");
            }
        }
        Ok(())
    }

    pub fn weather(&self) -> Weather {
        weather(self.seed, self.seconds)
    }

    pub fn statistics(&self) -> Statistics {
        let mut stats = Statistics::default();
        for c in &self.cells {
            stats.grass += c.grass;
            stats.scrub += c.scrub;
            stats.canopy += c.tree;
            stats.wet += c.wet;
            stats.damage += c.damage;
            stats.trees += usize::from(c.tree > 0.);
            stats.ponds += usize::from(c.pool > 4.);
        }
        for b in self.buildings.iter().flatten() {
            stats.ivy += b.ivy;
            stats.standing += b.levels as usize;
        }
        stats.grass /= CELLS as f32;
        stats.scrub /= CELLS as f32;
        stats.canopy /= CELLS as f32;
        stats.wet /= CELLS as f32;
        stats.damage /= CELLS as f32;
        stats.ivy /= (self.buildings.len() * 4) as f32;
        stats.failures = self.failures.len();
        stats
    }
}

#[derive(Default, Debug, Clone, Copy)]
pub struct Statistics {
    pub grass: f32,
    pub scrub: f32,
    pub canopy: f32,
    pub wet: f32,
    pub damage: f32,
    pub ivy: f32,
    pub standing: usize,
    pub trees: usize,
    pub ponds: usize,
    pub failures: usize,
}

pub struct Timeline {
    pub map: Arc<District>,
    pub now: Snapshot,
    // One immutable anniversary every ten years, including the origin. A
    // loaded partial month is never used as an anniversary checkpoint.
    history: Vec<Option<Snapshot>>,
    transfers: Vec<f32>,
    previous: Vec<Cell>,
}
impl Timeline {
    pub fn new(seed: u64) -> Self {
        let map = Arc::new(District::new(seed));
        let now = Snapshot::fresh(&map);
        let mut history = vec![None; 1 + (LIMIT / CHECKPOINT) as usize];
        history[0] = Some(now.clone());
        Self {
            map,
            now,
            history,
            transfers: vec![0.; CELLS],
            previous: Vec::with_capacity(CELLS),
        }
    }
    pub fn load(mut snapshot: Snapshot) -> Result<Self, &'static str> {
        let mut t = Self::new(snapshot.seed);
        if snapshot.version == 1 {
            // Only the metal field was absent in the first review builds.
            // It is one-way, so the historical values can be replayed from
            // the seed without changing any existing interaction or event.
            if !snapshot.cells.iter().all(|cell| cell.metal == -1.) {
                return Err("Inconsistent version-one metal history");
            }
            for cell in &mut snapshot.cells {
                cell.metal = 0.;
            }
            snapshot.version = SNAPSHOT_VERSION;
            snapshot.validate(&t.map)?;
            t.seek(snapshot.seconds);
            for (cell, actual) in snapshot.cells.iter_mut().zip(&t.now.cells) {
                cell.metal = actual.metal;
            }
            if snapshot != t.now {
                return Err("Version-one history differs from replay");
            }
            return Ok(t);
        }
        snapshot.validate(&t.map)?;
        t.now = snapshot;
        t.remember();
        Ok(t)
    }
    fn remember(&mut self) {
        if self.now.seconds.is_multiple_of(CHECKPOINT) {
            self.history[(self.now.seconds / CHECKPOINT) as usize] = Some(self.now.clone());
        }
    }
    pub fn checkpoints(&self) -> usize {
        self.history.iter().flatten().count()
    }
    pub fn seek(&mut self, target: u64) {
        self.seek_part(target, usize::MAX);
    }
    /// Rewind to a compatible checkpoint and consume at most 'budget' full
    /// hydrology updates. Sub-step offsets change light and weather only.
    pub fn seek_part(&mut self, target: u64, budget: usize) -> bool {
        let target = target.min(LIMIT);
        let checkpoint = (target / CHECKPOINT) as usize;
        if self.now.seconds > target || self.now.seconds / CHECKPOINT < target / CHECKPOINT {
            let base = self.history[..=checkpoint]
                .iter()
                .rev()
                .flatten()
                .next()
                .unwrap();
            if self.now.seconds > target || base.seconds > self.now.seconds {
                self.now = base.clone();
            }
        }
        let start = self.now.seconds / STEP;
        let count = (target / STEP - start).min(budget as u64);
        for tick in start..start + count {
            let met = forcing(self.map.seed, tick * STEP);
            let now = &mut self.now;
            water_step(&self.map, &mut now.cells, met, &mut self.transfers);
            for (site, cell) in self.map.sites.iter().zip(&mut now.cells) {
                weathering(site, cell, met);
            }
            now.seconds = (tick + 1) * STEP;
            if now.seconds.is_multiple_of(MONTH) {
                let mut climate = Forcing::default();
                for m in 1..=6 {
                    let part = forcing(self.map.seed, now.seconds - m * STEP);
                    climate.rain += part.rain;
                    climate.et += part.et;
                    climate.frost += part.frost / 6.;
                    climate.growing += part.growing / 6.;
                    climate.warmth += part.warmth / 6.;
                    climate.wind = climate.wind.max(part.wind);
                }
                succession(
                    &self.map.sites,
                    &mut now.cells,
                    &mut self.previous,
                    climate,
                    now.seconds / MONTH,
                );
                buildings_step(
                    &self.map,
                    &mut now.cells,
                    &mut now.buildings,
                    &mut now.failures,
                    climate,
                    now.seconds,
                );
                self.remember();
            }
        }
        if self.now.seconds / STEP == target / STEP {
            self.now.seconds = target;
            true
        } else {
            false
        }
    }
}
