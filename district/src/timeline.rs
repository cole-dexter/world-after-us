use crate::*;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

pub const CYCLE_VERSION: u32 = 6;
/// The 7/8 preview archives have separate numerical histories.
pub const STRATA: u32 = 9;
pub const MARSH_VERSION: u32 = 10;
pub const SNAPSHOT_VERSION: u32 = MARSH_VERSION;
pub const STORM_VERSION: u32 = 5;
const DECAY_VERSION: u32 = 4;
const SNOW_VERSION: u32 = 3;
const LEGACY_VERSION: u32 = 2;
pub const CHECKPOINT: u64 = 10 * YEAR;
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Snapshot {
    pub version: u32,
    pub seed: u64,
    #[serde(default)]
    pub climate: Climate,
    #[serde(default)]
    pub trial: u8,
    #[serde(default)]
    pub land: Land,
    pub seconds: u64,
    pub cells: Vec<Cell>,
    pub buildings: Vec<[Bay; 4]>,
    pub failures: Vec<Failure>,
    #[serde(default)]
    pub remains: Vec<Remains>,
    #[serde(default)]
    pub ruins: Vec<[Ruin; 4]>,
}

impl Snapshot {
    pub fn fresh(map: &District) -> Self {
        let cells = map.sites.iter().map(Cell::init).collect::<Vec<_>>();
        Self {
            version: SNAPSHOT_VERSION,
            seed: map.seed,
            climate: Climate::default(),
            seconds: 0,
            trial: 0,
            land: Land::initial(map, &cells),
            cells,
            buildings: map
                .lots
                .iter()
                .map(|l| std::array::from_fn(|k| Bay::new(l, k)))
                .collect(),
            failures: Vec::new(),
            remains: vec![Remains::default(); CELLS],
            ruins: vec![[Ruin::default(); 4]; map.lots.len()],
        }
    }

    pub fn validate(&self, map: &District) -> Result<(), &'static str> {
        if !matches!(
            self.version,
            LEGACY_VERSION
                | SNOW_VERSION
                | DECAY_VERSION
                | STORM_VERSION
                | CYCLE_VERSION
                | STRATA
                | SNAPSHOT_VERSION
        ) {
            return Err("Unsupported snapshot version");
        }
        if (self.version < CYCLE_VERSION && self.climate == Climate::Historical)
            || (self.version < STORM_VERSION && self.climate != Climate::Bellwater)
            || self.trial > TRIALS
            || (self.version < MARSH_VERSION && self.trial > 16)
            || (self.version < STRATA
                && (self.trial != 0
                    || !self.land.bed.is_empty()
                    || matches!(
                        self.climate,
                        Climate::Sheltered | Climate::Exposed | Climate::Gauge | Climate::Hourly
                    )))
            || self.seed != map.seed
            || self.seconds > LIMIT
            || self.cells.len() != CELLS
            || self.remains.len() != CELLS
            || self.ruins.len() != map.lots.len()
            || self.buildings.len() != map.lots.len()
            || self.failures.len() > map.lots.len() * 32
        {
            return Err("Invalid snapshot dimensions");
        }
        if self.version >= STRATA && !self.land.valid(self, map) {
            return Err("Invalid ground or masonry history");
        }
        if !self.remains.iter().all(|r| r.valid())
            || !self.cells.iter().all(Cell::valid)
            || (self.version == LEGACY_VERSION && self.cells.iter().any(|c| c.snow != 0.))
        {
            return Err("Invalid ground state");
        }
        for (i, cell) in self.cells.iter().enumerate() {
            let [x, z] = center(i);
            if (self.version < CYCLE_VERSION && cell.cycle != Cycle::default())
                || (cell.cycle.snow_density_kg_m3 != 0.
                    && (self.climate != Climate::Hourly || cell.snow == 0.))
                || (cell.cycle.grate_kg != 0. && !map.sites[i].drain)
                || (cell.cycle.basement_mm != 0. && map.sites[i].lot.is_none())
            {
                return Err("Invalid canopy or drainage history");
            }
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
                || (self.version >= STRATA && !f.fracture.valid(f.level))
            {
                return Err("Invalid failure sequence");
            }
            time = f.time;
            remaining[f.lot][f.bay] -= 1;
            for frag in f.rubble {
                if !frag.p.iter().all(|d| d.abs() < 200.)
                    || !(0. ..=1.).contains(&frag.radius)
                    || !(-1. ..=1.).contains(&frag.tilt)
                {
                    return Err("Invalid debris");
                }
            }
        }
        for (id, bays) in self.buildings.iter().enumerate() {
            for (k, ruin) in self.ruins[id].iter().enumerate() {
                if !ruin.valid() || (bays[k].levels > 0 && *ruin != Ruin::default()) {
                    return Err("Invalid ruin state");
                }
            }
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
        self.climate.weather(self.seed, self.seconds)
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
    hydrology: Stormwater,
    previous: Vec<Cell>,
    access: Option<access::Access>,
    terrain: Catchment,
    pub last_budget: Budget,
}
impl Timeline {
    pub fn new(seed: u64) -> Self {
        Self::scenario(seed, Climate::Bellwater)
    }
    pub fn scenario(seed: u64, climate: Climate) -> Self {
        Self::origin(seed, SNAPSHOT_VERSION, climate, 0)
    }
    pub fn trial(seed: u64, climate: Climate, trial: u8) -> Result<Self, &'static str> {
        if trial > TRIALS {
            return Err("Trial outside supported range");
        }
        Ok(Self::origin(seed, SNAPSHOT_VERSION, climate, trial))
    }
    fn origin(seed: u64, version: u32, climate: Climate, trial: u8) -> Self {
        let map = Arc::new(District::new(seed));
        let mut now = Snapshot::fresh(&map);
        now.version = version;
        now.climate = climate;
        now.trial = trial;
        if version < STRATA {
            now.land = Land::default();
        }
        let mut hydrology = Stormwater::new(&map.sites);
        let access = (version >= SNOW_VERSION).then(|| access::Access::new(&map, &now.buildings));
        let mut terrain = Catchment::new();
        if version >= STRATA {
            terrain.refresh(&access.as_ref().unwrap().sites, &now);
            terrain.coast(&map, &mut now);
            hydrology.regrade(&mut terrain.sites);
        }
        let mut history = vec![None; 1 + (LIMIT / CHECKPOINT) as usize];
        history[0] = Some(now.clone());
        Self {
            map,
            hydrology,
            terrain,
            last_budget: Budget::default(),
            now,
            history,
            transfers: vec![0.; CELLS],
            previous: Vec::with_capacity(CELLS),
            access,
        }
    }
    pub fn load(mut snapshot: Snapshot) -> Result<Self, &'static str> {
        let version = match snapshot.version {
            1 | LEGACY_VERSION => LEGACY_VERSION,
            SNOW_VERSION | DECAY_VERSION | STORM_VERSION | CYCLE_VERSION | STRATA
            | SNAPSHOT_VERSION => snapshot.version,
            _ => return Err("Unsupported snapshot version"),
        };
        // A cold rewind must use the same hydrology as the loaded state.
        let mut t = Self::origin(snapshot.seed, version, snapshot.climate, snapshot.trial);
        if version < STRATA
            && snapshot.seconds == 0
            && snapshot.land == Land::initial(&t.map, &snapshot.cells)
        {
            snapshot.land = Land::default();
        }
        if version < CYCLE_VERSION {
            for cell in &mut snapshot.cells {
                if cell.cycle == Cycle::missing() {
                    cell.cycle = Cycle::default();
                }
            }
        }
        if version == LEGACY_VERSION {
            for cell in &mut snapshot.cells {
                if cell.snow == -1. {
                    cell.snow = 0.;
                }
            }
        }
        // Earlier archives lack the two histories. Never infer their state
        // from the anniversary. Reconstruct them once using that revision's
        // weather and plant model, then include both in subsequent saves.
        let reconstruct = snapshot.version < DECAY_VERSION
            && snapshot.remains.is_empty()
            && snapshot.ruins.is_empty();
        if reconstruct {
            snapshot.remains.clone_from(&t.now.remains);
            snapshot.ruins.clone_from(&t.now.ruins);
        }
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
            snapshot.version = LEGACY_VERSION;
            snapshot.validate(&t.map)?;
            t.seek(snapshot.seconds);
            for (cell, actual) in snapshot.cells.iter_mut().zip(&t.now.cells) {
                cell.metal = actual.metal;
            }
            if reconstruct {
                snapshot.remains.clone_from(&t.now.remains);
                snapshot.ruins.clone_from(&t.now.ruins);
            }
            if snapshot != t.now {
                return Err("Version-one history differs from replay");
            }
            return Ok(t);
        }
        snapshot.validate(&t.map)?;
        if reconstruct {
            t.seek(snapshot.seconds);
            snapshot.remains = t.now.remains;
            snapshot.ruins = t.now.ruins;
            snapshot.validate(&t.map)?;
        }
        t.now = snapshot;
        t.refresh_access();
        t.terrain_ready(false);
        t.remember();
        Ok(t)
    }
    fn refresh_access(&mut self) {
        if let Some(access) = &mut self.access {
            access.refresh(&self.map, &self.now.buildings, false);
        }
    }
    fn terrain_ready(&mut self, update_coast: bool) {
        if self.now.version >= STRATA {
            self.terrain
                .refresh(&self.access.as_ref().unwrap().sites, &self.now);
            self.hydrology.regrade(&mut self.terrain.sites);
            if update_coast {
                self.terrain.coast(&self.map, &mut self.now);
            }
        }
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
                self.refresh_access();
                self.terrain_ready(false);
            }
        }
        let start = self.now.seconds / STEP;
        let count = (target / STEP - start).min(budget as u64);
        let scenario = self.now.climate;
        let legacy = self.now.version == LEGACY_VERSION;
        let strata = self.now.version >= STRATA;
        let params = Parameters::trial(self.now.trial);
        let forcing = |seed, when| {
            if legacy {
                climate::legacy_forcing(seed, when)
            } else {
                scenario.forcing(seed, when)
            }
        };
        for tick in start..start + count {
            let met = forcing(self.map.seed, tick * STEP);
            let now = &mut self.now;
            if strata {
                self.terrain.update_stores(&self.map, &now.land);
            }
            let sites = if strata {
                &self.terrain.sites
            } else {
                self.access.as_ref().map_or(&self.map.sites, |a| &a.sites)
            };
            let modern = now.version >= STORM_VERSION;
            let coupled = now.version >= CYCLE_VERSION;
            if coupled {
                self.last_budget = self.hydrology.advance(
                    sites,
                    &mut now.cells,
                    &mut now.remains,
                    self.map.seed,
                    scenario,
                    tick * STEP,
                );
                if strata {
                    self.terrain
                        .exchange(now, &mut self.last_budget, met, params);
                    for (bed, runoff) in now.land.bed.iter_mut().zip(&self.hydrology.runoff) {
                        bed.runoff_mm += *runoff;
                    }
                }
            } else if modern {
                self.hydrology.advance_v5(
                    sites,
                    &mut now.cells,
                    &mut now.remains,
                    self.map.seed,
                    scenario,
                    tick * STEP,
                );
            } else {
                let feedback = (now.version >= DECAY_VERSION).then_some(now.remains.as_slice());
                water::route(sites, &mut now.cells, met, &mut self.transfers, feedback);
            }
            let sites = if strata {
                &self.terrain.sites
            } else {
                self.access.as_ref().map_or(&self.map.sites, |a| &a.sites)
            };
            for (site, cell) in sites.iter().zip(&mut now.cells) {
                ecology::weathering_for(site, cell, met, coupled);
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
                ecology::recruit(
                    sites,
                    &mut now.cells,
                    &mut self.previous,
                    climate,
                    now.seconds / MONTH,
                    (now.version >= DECAY_VERSION).then_some(now.remains.as_slice()),
                    if strata {
                        ecology::Forest::Individual(self.hydrology.cover())
                    } else if coupled {
                        ecology::Forest::Seasonal(self.hydrology.cover())
                    } else if modern {
                        ecology::Forest::Cohorts
                    } else {
                        ecology::Forest::Original
                    },
                );
                if strata {
                    land::forest_month(&self.map, now, &self.previous, climate, params);
                    if now.version >= MARSH_VERSION
                        && (scenario.has_gauge() || scenario == Climate::Exposed)
                    {
                        land::marsh_month(sites, now, climate, params, &mut self.terrain.deposit);
                    }
                }
                // A fresh collapse gets zero exposure in its first frame.
                decay::advance(&self.map, now, climate, sites);
                let before = now.failures.len();
                if strata {
                    structure::frame_step(&self.map, now, climate, params);
                    now.land.weather(
                        &self.map,
                        &now.cells,
                        &now.remains,
                        climate,
                        params,
                        &mut self.terrain.deposit,
                    );
                } else {
                    structure::buildings_step_for(
                        &self.map,
                        &mut now.cells,
                        &mut now.buildings,
                        &mut now.failures,
                        climate,
                        now.seconds,
                        modern,
                    );
                }
                if now.failures.len() != before {
                    self.refresh_access();
                }
                self.terrain_ready(true);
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
