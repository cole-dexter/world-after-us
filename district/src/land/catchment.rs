//! Only water with a connected path from the sea can flood the street.
//! Recompute spill levels after changes in the actual topography. Bed relief
//! and the cellar act on different scales from half-metre surface pockets.
use super::*;
use std::{cmp::Reverse, collections::BinaryHeap};

pub(crate) struct Catchment {
    pub sites: Vec<Site>,
    pub deposit: Vec<[f64; 3]>,
    diff: Vec<f32>,
    inundation: Vec<f32>,
    queue: BinaryHeap<Reverse<(i32, usize)>>,
    sill: Vec<i32>,
}
/// Replace four quarter-ellipses with their area-equivalent rectangle.
/// The directional extent is measured from the stem, preserving asymmetry.
/// Intersect that rectangle with the actual receiving samples. Overlap is
/// treated as independent crown gaps. No water is intercepted twice.
fn project_canopy(sites: &mut [Site], s: &Snapshot) {
    const K: f32 = 0.88622695; // sqrt(pi) / 2
    for site in &mut *sites {
        site.canopy = [0.; 5];
    }
    for (i, b) in s.land.bed.iter().enumerate() {
        if b.stand.dbh_cm <= 0. || s.cells[i].tree <= 0. {
            continue;
        }
        let [l, r, n, bottom] = b.stand.crown.map(|v| v * K / CELL_M);
        let [west, east, north, south] = [l, r, n, bottom].map(|v| (v + 0.5) as usize);
        let sp = s.cells[i].species(&sites[i]) as usize;
        let opacity = (1. - 0.53 * b.stand.injury) * (1. - 0.24 * s.cells[i].cohort.disease);
        let (x, z) = (i % W, i / W);
        for row in z.saturating_sub(north)..=(z + south).min(H - 1) {
            let dz = row as f32 - z as f32;
            let height = (bottom.min(dz + 0.5) - (-n).max(dz - 0.5)).max(0.);
            for col in x.saturating_sub(west)..=(x + east).min(W - 1) {
                let j = row * W + col;
                if sites[j].surface == Surface::Roof && !s.cells[j].exposed {
                    continue;
                }
                let dx = col as f32 - x as f32;
                let width = (r.min(dx + 0.5) - (-l).max(dx - 0.5)).max(0.);
                let previous = sites[j].canopy[sp];
                sites[j].canopy[sp] = unit(previous + (1. - previous) * opacity * height * width);
            }
        }
    }
}

impl Catchment {
    pub(crate) fn new() -> Self {
        Self {
            sites: Vec::with_capacity(CELLS),
            deposit: vec![[0.; 3]; CELLS],
            diff: vec![0.; CELLS],
            inundation: Vec::with_capacity(1200),
            queue: BinaryHeap::with_capacity(CELLS),
            sill: vec![i32::MAX; CELLS],
        }
    }
    /// Grade in mm. Give intact roofs their actual downspout, never a
    /// downhill link to a second roof. Stormwater chooses ground outlets.
    pub fn refresh(&mut self, sites: &[Site], state: &Snapshot) {
        self.sites.clear();
        self.sites.extend_from_slice(sites);
        project_canopy(&mut self.sites, state);
        for (i, s) in self.sites.iter_mut().enumerate() {
            let b = state.land.bed[i];
            if s.surface == Surface::Roof {
                if !state.cells[i].exposed {
                    s.grade += 100_000.;
                    continue;
                }
                s.grade -= 1000. * (1. - CURB_M);
                s.surface = Surface::Pavement;
            }
            s.grade += 1000. * (terrace_m(center(i)[0]) + b.rise_m);
            s.salt = (s.salt + 2.2 * b.brine).min(3.8);
            s.meadow = b.marsh.cover();
            s.depth += (b.marsh.soil_m() + b.humus * 0.006 + 0.41 * b.thickness()).min(1.);
            s.pipe = unit(1. - b.pipe_loss);
            s.coastal_stress = unit(b.brine * 0.85 + b.sea_hours / 180.);
        }
    }

    /// Fast stores can change between topography refreshes. Always assign
    /// from the immutable site, including just after a partial-month load.
    pub fn update_stores(&mut self, map: &District, land: &Land) {
        for (i, s) in self.sites.iter_mut().enumerate() {
            let b = &land.bed[i];
            s.salt = (map.sites[i].salt + 2.2 * b.brine).min(3.8);
            s.pipe = unit(1. - b.pipe_loss);
            s.coastal_stress = unit(b.brine * 0.85 + b.sea_hours / 180.);
        }
    }
    /// Minimise the highest sill on a path from the east quay. A low cellar
    /// behind a ridge remains dry. Elevations are rounded upwards to 1 mm.
    pub fn coast(&mut self, map: &District, state: &mut Snapshot) {
        if !(state.climate.has_gauge() || state.climate == Climate::Exposed) {
            return;
        }
        self.queue.clear();
        self.sill.fill(i32::MAX);
        for i in (W - 1..CELLS).step_by(W) {
            let s = map.sites[i];
            let bed = &state.land.bed[i];
            let crest = bed.quay_m(s.key);
            let height = crest.max(self.sites[i].grade * 0.001);
            let mm = (height * 1000.).ceil() as i32;
            self.sill[i] = mm;
            self.queue.push(Reverse((mm, i)));
        }
        while let Some(Reverse((h, i))) = self.queue.pop() {
            if h != self.sill[i] {
                continue;
            }
            for n in map.sites[i].neighbors {
                if self.sites[n].surface == Surface::Roof {
                    continue;
                }
                let level = h.max(self.sites[n].grade.ceil() as i32);
                if level < self.sill[n] {
                    self.sill[n] = level;
                    self.queue.push(Reverse((level, n)));
                }
            }
        }
        for (b, &height) in state.land.bed.iter_mut().zip(&self.sill) {
            b.sill_m = (height.min(32_000) as f32) * 0.001;
        }
    }
    fn tide(&mut self, climate: Climate, start: u64) -> f32 {
        self.inundation.clear();
        if !climate.has_gauge() && climate != Climate::Exposed {
            return -32.;
        }
        // Five-day duration curve. Keep the short storm crest; an hourly
        // height alone would miss the April 2007 peak.
        let dt = if climate.has_gauge() { 360 } else { 900 };
        for time in (start..start + STEP).step_by(dt) {
            self.inundation.push(climate.sea_level_m(time));
        }
        self.inundation.sort_unstable_by(f32::total_cmp);
        *self.inundation.last().unwrap()
    }

    pub fn exchange(
        &mut self,
        state: &mut Snapshot,
        budget: &mut Budget,
        met: Forcing,
        params: Parameters,
    ) {
        // A visitor can stop at any second. Use the same five-day bins as
        // meteorology, even after a save between ticks. Preserve v9 replay.
        let start = if state.version >= MARSH_VERSION {
            state.seconds / STEP * STEP
        } else {
            state.seconds
        };
        let peak = self.tide(state.climate, start);
        self.diff.fill(0.);
        // One explicit diffusion step per 5 d. At most a quarter of
        // available water / receiving void is offered along any face.
        let cells = &mut state.cells;
        let head = |i: usize| self.sites[i].grade + cells[i].groundwater / 0.15;
        for (i, s) in self.sites.iter().enumerate() {
            if s.surface == Surface::Roof {
                continue;
            }
            for n in [s.neighbors[1], s.neighbors[3]] {
                if i == n || self.sites[n].surface == Surface::Roof {
                    continue;
                }
                let delta = head(i) - head(n);
                let (a, b) = if delta > 0. { (i, n) } else { (n, i) };
                let capacity = cells[a]
                    .groundwater
                    .min((AQUIFER_MM - cells[b].groundwater).max(0.));
                let flow = (delta.abs() * 0.0064 * params.transport).min(0.25 * capacity);
                self.diff[a] -= flow;
                self.diff[b] += flow;
            }
        }
        for (i, b) in state.land.bed.iter_mut().enumerate() {
            let c = &mut cells[i];
            let s = &self.sites[i];
            b.seep_mm = self.diff[i];
            c.groundwater = (c.groundwater + b.seep_mm).clamp(0., AQUIFER_MM);
            if s.drain {
                // Abrasion of the pipe and root penetration accumulate
                // separately from the reversible leaf blockage at the grate.
                b.pipe_loss = unit(
                    b.pipe_loss
                        + (1. - b.pipe_loss)
                            * params.pipe
                            * (0.0015
                                + 0.004 * c.wet
                                + 0.006 * c.roots
                                + 0.011 * b.brine
                                + 0.003 * met.frost)
                            / 72.,
                );
            }
            if s.surface == Surface::Roof {
                continue;
            }
            let prior = b.sea_mm;
            let connected = peak >= b.sill_m;
            if connected {
                let lower = self.inundation.partition_point(|&h| h < b.sill_m);
                b.sea_hours = 120. * (1. - lower as f32 / self.inundation.len() as f32);
                b.sea_mm = (peak * 1000. - s.grade).max(0.);
                let depth = unit(b.sea_mm / 180.);
                b.overwash_h += b.sea_hours * depth;
                if state.version >= MARSH_VERSION {
                    b.marsh.hours += b.sea_hours;
                }
                let exposure = (b.sea_hours / 120.) * depth;
                let ingress = (AQUIFER_MM - c.groundwater).min(exposure * 44.);
                let spray = (POOL_MM - c.pool).min(exposure * 28.);
                c.groundwater += ingress;
                c.pool += spray;
                c.wet = unit(c.wet + (1. - c.wet) * exposure);
                budget.marine_in += f64::from(ingress + spray);
                b.brine = unit(b.brine + exposure * 0.83 * (1. - b.brine));
                let shield = (1. - 0.83 * c.roots) * (1. - 0.57 * c.scrub);
                let wave = unit(met.wind / 12.) * exposure * shield * b.marsh.shelter();
                let reach = (HALF_X - center(i)[0]) / CELL_M;
                if reach < 4. {
                    b.abrasion_m = (b.abrasion_m + wave * 0.000078 / (1. + reach)).min(1.36);
                    if reach < 1. {
                        b.retreat_m = (b.retreat_m + wave * 0.000192).min(4.5);
                    }
                }
            } else {
                b.sea_hours = 0.;
                b.sea_mm = 0.;
            }
            if b.brine > 0. {
                let flush = (0.004 + 0.034 * unit(met.rain / 24.) + 0.013 * unit(-b.seep_mm / 17.))
                    * (1. - 0.82 * b.sea_hours / 120.);
                b.brine *= 1. - flush;
                if b.brine < 1.0e-6 {
                    b.brine = 0.;
                }
            }
            if prior > 0. && !connected && (i + 1).is_multiple_of(W) {
                let drain = c.groundwater * 0.12;
                c.groundwater -= drain;
                budget.exported += f64::from(drain);
                b.seep_mm -= drain;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_crown_spans_paving_without_double_counting() {
        let map = District::new(DEFAULT_SEED);
        let mut s = Snapshot::fresh(&map);
        let mut sites = map.sites.clone();
        for b in &mut s.land.bed {
            b.stand = Stand::default();
        }
        let i = index(0., 0.);
        s.cells[i].tree = 0.74;
        s.cells[i].cohort.generation = 1;
        s.cells[i].cohort.species = Species::Maple;
        s.land.bed[i].stand.dbh_cm = 42.;
        s.land.bed[i].stand.crown = [1., 5., 1., 1.];
        project_canopy(&mut sites, &s);
        let closure = |cell: &Site| cell.canopy[Species::Maple as usize];
        let area: f32 = sites.iter().map(closure).sum::<f32>() * AREA_M2;
        assert!((area - 3. * std::f32::consts::PI).abs() < 0.0001);
        assert!(closure(&sites[i + 1]) > 0.2);
        assert_eq!(closure(&sites[i - 1]), 0.);
        s.land.bed[i + 1].stand = s.land.bed[i].stand;
        s.cells[i + 1] = s.cells[i];
        project_canopy(&mut sites, &s);
        let both: f32 = sites.iter().map(closure).sum::<f32>() * AREA_M2;
        assert!(both > area && both < 2. * area);
        assert!(sites.iter().all(|c| closure(c) <= 1.));
    }
    #[test]
    fn water_only_reaches_ground_past_connected_sills() {
        let map = District::new(DEFAULT_SEED);
        let mut snapshot = Snapshot::fresh(&map);
        snapshot.climate = Climate::Gauge;
        let mut hyd = Catchment::new();
        let x = W - 4;
        for z in 0..H {
            snapshot.land.bed[x + z * W].rise_m = 2.;
        }
        hyd.refresh(&map.sites, &snapshot);
        hyd.coast(&map, &mut snapshot);
        let west = x - 2 + W * 30;
        let east = W - 1 + W * 30;
        assert!(snapshot.land.bed[west].sill_m >= 1.96);
        assert!(snapshot.land.bed[east].sill_m < 0.87);
        snapshot.land.bed[x + W * 30].rise_m = 0.;
        hyd.refresh(&map.sites, &snapshot);
        hyd.coast(&map, &mut snapshot);
        assert!(snapshot.land.bed[west].sill_m < 0.85);
    }
    #[test]
    fn subsurface_faces_do_not_create_water_or_run_negative() {
        let map = District::new(DEFAULT_SEED);
        let mut now = Snapshot::fresh(&map);
        let mut area = Catchment::new();
        for (i, c) in now.cells.iter_mut().enumerate() {
            c.groundwater = if i % 2 == 1 { AQUIFER_MM } else { 0. };
            now.land.bed[i].rise_m = if i % 2 == 1 { 3. } else { -2. };
        }
        area.refresh(&map.sites, &now);
        let start = storage(&now.cells);
        area.exchange(
            &mut now,
            &mut Budget::default(),
            Forcing::default(),
            Parameters::trial(16),
        );
        assert!((storage(&now.cells) - start).abs() < 0.03);
        assert!(now.cells.iter().all(Cell::valid));
    }
}
