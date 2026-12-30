//! Event routing over a downhill network of subgrid storage basins.
//! Area is in m², water and soil volumes expressed as equivalent mm per
//! 16 m² catchment. Events are processed upstream first so downspouts can
//! feed storm drains during a storm, even on a long fast-forward.
use super::*;
use crate::{
    Climate, Remains, STEP, Snapshot, Snow, access::Access, block_at, block_center, center,
    climate, sample,
};

/// Metres relative to the street. The three constituent amplitudes
/// total 0.79 m. Even with 0.8 m higher mean water the quay has freeboard.
pub const MEAN_SEA_M: f32 = -1.76;

impl Climate {
    /// Illustrative harbour level relative to street datum. Elapsed solar
    /// hours drive the constituents, independent of the 360-day calendar.
    pub fn sea_level_m(self, seconds: u64) -> f32 {
        if self.has_gauge() {
            self.harbour(seconds).water_m
        } else {
            self.harmonic_m(seconds)
        }
    }

    pub(crate) fn harmonic_m(self, seconds: u64) -> f32 {
        let hours = seconds as f64 / 3600.;
        let constituent = |period: f64| (std::f64::consts::TAU * (hours / period).fract()).cos();
        let m2 = 0.56 * constituent(12.4206012);
        let s2 = 0.17 * constituent(12.);
        let k1 = 0.06 * constituent(23.934472);
        // Stress histories, not sea-level projections. The exposed coast
        // admits high tides, and more of the incoming wave over time.
        let years = seconds as f32 / crate::YEAR as f32;
        let offset = match self {
            Self::HighWater => 0.80,
            Self::Exposed => 0.65 + 2.12 * (1. - (-years / 490.).exp()),
            Self::Sheltered => 0.58 * (1. - (-years / 560.).exp()),
            _ => 0.,
        };
        MEAN_SEA_M + offset + (m2 + s2 + k1) as f32
    }
}

/// Fractional loss of gravity drainage at the east outfalls. One-way
/// flap gates stop harbour water flowing back into the pipe network.
fn tide_gate(level_m: f32) -> f32 {
    unit((level_m + 0.95) / 0.35)
}

/// One-way outfall rated at a clear 0.35 m head. The receiving tide
/// and ponded inland water both enter the orifice head difference.
pub fn outfall_factor(sea_m: f32, inland_mm: f32) -> f32 {
    unit((-0.60 + inland_mm.max(0.) * 0.001 - sea_m) / 0.35).sqrt()
}
/// Eight half-metre strips along either axis of a four-metre site.
pub const TILES: usize = 8;
const COUNT: usize = TILES * TILES;

#[derive(Clone)]
pub struct Basin {
    /// Depth of the bed below the local high point in mm, east then south.
    relief: [f32; COUNT],
    /// Mean water depth at first spill for this relief, before damage.
    capacity: f32,
}

impl Basin {
    pub fn new(i: usize, s: &Site) -> Self {
        let [x, z] = center(i);
        let [bx, bz] = block_center(block_at(x, z));
        // Crossfall continues from the road crown to its gutter. Bowl-shaped
        // settlement on the wearing course and a sump around the iron grate.
        let east = x - bx;
        let south = z - bz;
        let dx = (sample(s.key ^ 0x302) - 0.5) * 2.2;
        let dz = (sample(s.key ^ 0x303) - 0.5) * 2.2;
        let mut high = f32::NEG_INFINITY;
        let mut sill = f32::INFINITY;
        let mut relief = [0.; COUNT];
        for (j, p) in relief.iter_mut().enumerate() {
            let k = j % TILES;
            let l = j / TILES;
            let u = k as f32 * 0.5 - 1.75;
            let v = l as f32 * 0.5 - 1.75;
            let r2 = (u - dx).powi(2) + (v - dz).powi(2);
            let crown = if s.surface.road() {
                ((east + u).abs().max((south + v).abs()) - 26.).min(4.) * 3.
            } else {
                0.
            };
            let sump = if s.drain {
                (1. - 0.42 * (u * u + v * v)).max(0.) * 13.
            } else {
                0.
            };
            *p = crown + 3.8 * sample(s.key ^ (j as u64 + 3504))
                - (1. - r2 * 0.36).max(0.).powi(2) * (7. + 10. * s.low_point)
                - sump;
            high = high.max(*p);
            if (k == 0 && s.neighbors[0] == s.outlet)
                || (k == TILES - 1 && s.neighbors[1] == s.outlet)
                || (l == 0 && s.neighbors[2] == s.outlet)
                || (l == TILES - 1 && s.neighbors[3] == s.outlet)
            {
                sill = sill.min(*p);
            }
        }
        // A small lip relative to edge sample centres represents joints and
        // litter. No downstream neighbour means no outlet, only overtopping.
        let mut capacity = 0.;
        for p in &mut relief {
            capacity += (sill + 2. - *p).max(0.);
            *p = high - *p;
        }
        Self {
            relief,
            capacity: if i == s.outlet || !sill.is_finite() {
                POOL_MM
            } else {
                capacity / COUNT as f32
            },
        }
    }

    fn scale(c: &Cell, r: &Remains) -> f32 {
        // Cracks and root lift deepen traps, settled fines smooth the relief.
        (1. + 1.4 * c.damage + 0.7 * c.roots) / (1. + r.cover_mm * 0.005)
    }

    /// Solve sum(max(stage - bed, 0)) = 64 * mean depth exactly on
    /// the sampled bed. The dry tail of a tile remains negative for
    /// interpolating shoreline contours. Positive entries are depths in mm.
    pub fn depths(&self, c: &Cell, r: &Remains) -> [f32; COUNT] {
        let amplitude = Self::scale(c, r);
        let mut heights = self.relief;
        heights.sort_unstable_by(|a, b| b.total_cmp(a));
        let mut volume = c.pool * COUNT as f32;
        let mut level = 0.;
        for (i, h) in heights.into_iter().enumerate() {
            if i > 0 && level + h * amplitude <= 0. {
                break;
            }
            volume -= h * amplitude;
            level = volume / (i + 1) as f32;
        }
        self.relief.map(|h| h * amplitude + level)
    }
}

#[derive(Default, Clone, Copy)]
pub(super) struct Event {
    pub(super) heat: f32,
    pub(super) retention: f32,
    pub(super) drain: f32,
    hours: f32,
    fraction: f32,
    gated_hours: f32,
    open_hours: [f32; 5],
    pub(super) rain: f32,
    snow: Snow,
    packing: Option<super::settlement::Settlement>,
    et: f32,
}

impl Event {
    fn wet(&self) -> bool {
        self.rain > 0. || self.snow.snowfall > 0.
    }
}

// 120 h plus the two partial hours and at most twelve daily
// start/end edges. Event storage on the grid uses the actual count.
const MAX_EVENTS: usize = 134;
fn events(seed: u64, scenario: Climate, time: u64, duration: u64) -> ([Event; MAX_EVENTS], usize) {
    let mut n = 0;
    let mut pulses = [Event::default(); MAX_EVENTS];
    let mut elapsed = 0_f64;
    climate::accumulate(
        seed,
        scenario,
        time,
        duration,
        |hours, rain, snow, heat, et| {
            if pulses[n].hours > 0. && pulses[n].wet() != (rain + snow > 0.) {
                n += 1;
            }
            let pulse = &mut pulses[n];
            if matches!(
                scenario,
                Climate::HighWater
                    | Climate::Sheltered
                    | Climate::Exposed
                    | Climate::Gauge
                    | Climate::Hourly
            ) {
                let dt = 3600. * f64::from(hours);
                let mid = time + (elapsed + 0.5 * dt).round() as u64;
                let h = scenario.sea_level_m(mid);
                pulse.gated_hours += hours * tide_gate(h);
                for (j, open) in pulse.open_hours.iter_mut().enumerate() {
                    *open += hours * outfall_factor(h, j as f32 * 16.);
                }
                elapsed += dt;
            } else {
                for open in &mut pulse.open_hours {
                    *open += hours;
                }
            }
            pulse.hours += hours;
            pulse.rain += rain;
            pulse.snow.advance(snow, heat);
            pulse.et += et;
            pulse.heat += heat;
        },
    );
    let mut mid = time;
    for pulse in &mut pulses[..=n] {
        pulse.fraction = pulse.hours * (3600. / duration as f32);
        let duration = (pulse.hours * 3600.).round() as u64;
        let air = scenario.weather(seed, mid + duration / 2);
        let wind = air.wind_ms;
        if scenario == Climate::Hourly {
            pulse.packing = Some(super::settlement::Settlement::at(air.temp_c, wind));
        }
        pulse.retention = 1. / (1. + pulse.hours * (0.003 + (wind - 4.).max(0.) * 0.003));
        pulse.drain = pulse.hours / (3. + pulse.hours);
        mid += duration;
    }
    (pulses, n + 1)
}

#[derive(Default, Clone, Copy)]
pub(super) struct State {
    pub(super) fall: f32,

    deposit: f32,
}

#[derive(Clone, Copy, Default)]
struct Flux {
    // Connected ponds can send the runoff of thousands of cells through
    // one channel. Carry this total at double precision between receivers.
    water: f64,
    leaves: f32,
}

pub struct Stormwater {
    order: Vec<usize>,
    capacity: Vec<f32>,
    pond: Vec<f32>,
    faces: Vec<[f32; 4]>,
    priority: std::collections::BinaryHeap<std::cmp::Reverse<(i32, usize)>>,
    routed: Vec<State>,
    routed_flux: Vec<Flux>,
    pub(crate) runoff: Vec<f32>,
    evolving: bool,
    season: cycle::Season,
    links: Vec<cycle::Link>,
    inlets: Vec<usize>,
}

impl Stormwater {
    pub fn new(sites: &[Site]) -> Self {
        // Sort by distance to sink then row-major, reducing scattered
        // writes while guaranteeing every donor precedes its recipient.
        let mut order: Vec<_> = (0..sites.len()).collect();
        order.sort_by_cached_key(|&i| {
            let mut at = i;
            let mut hops = 0;
            while at != sites[at].outlet {
                at = sites[at].outlet;
                hops += 1;
                assert!(hops < sites.len(), "cyclic runoff network");
            }
            std::cmp::Reverse(hops)
        });
        Self {
            order,
            pond: vec![0.; sites.len()],
            faces: Vec::new(),
            priority: std::collections::BinaryHeap::with_capacity(sites.len()),
            capacity: sites
                .iter()
                .enumerate()
                .map(|(i, s)| Basin::new(i, s).capacity)
                .collect(),
            routed: vec![State::default(); sites.len()],
            routed_flux: Vec::new(),
            runoff: vec![0.; sites.len()],
            evolving: false,
            season: cycle::Season::default(),
            links: (0..sites.len())
                .map(|i| cycle::Link::new(i, sites))
                .collect(),
            inlets: (0..sites.len()).filter(|&i| sites[i].drain).collect(),
        }
    }

    /// Priority-Flood from the open district perimeter. A depression stores
    /// water up to its spill sill (within POOL_MM), then delivers excess to
    /// the next downstream cell, even across equal-height saddles. Use the
    /// reverse discovery tree to prevent cycles. Intact roofs keep gutters.
    pub(crate) fn regrade(&mut self, sites: &mut [Site]) {
        use std::cmp::Reverse;
        self.evolving = true;
        if self.faces.is_empty() {
            // Sub-tile relief is fixed, but changing grade can switch the
            // outlet. Compute each face once, not in every simulated month.
            self.faces.extend(sites.iter().enumerate().map(|(i, s)| {
                s.neighbors
                    .map(|n| Basin::new(i, &Site { outlet: n, ..*s }).capacity)
            }));
        }
        self.order.clear();
        self.priority.clear();
        self.pond.fill(-1.);
        // Use tenths of millimetres for ordering. Indices break ties.
        let mm10 = |h: f32| (h * 10.).round() as i32;
        for (i, s) in sites.iter_mut().enumerate() {
            if s.surface != Surface::Roof && s.neighbors.contains(&i) {
                self.priority.push(Reverse((mm10(s.grade), i)));
                self.pond[i] = 0.;
                s.outlet = i;
            }
        }
        while let Some(Reverse((head, i))) = self.priority.pop() {
            self.order.push(i);
            for (dir, n) in sites[i].neighbors.into_iter().enumerate() {
                if self.pond[n] >= 0. || sites[n].surface == Surface::Roof {
                    continue;
                }
                let grade = mm10(sites[n].grade);
                let crest = grade.max(head);
                self.pond[n] = ((crest - grade) as f32 * 0.1).min(POOL_MM);
                self.capacity[n] = self.faces[n][dir ^ 1];
                sites[n].outlet = i;
                self.priority.push(Reverse((crest, n)));
            }
        }
        // Isolated courtyards are closed. Keep their original limit. At
        // the end, put every roof upstream of every possible downspout.
        for (i, s) in sites.iter_mut().enumerate() {
            if self.pond[i] < 0. && s.surface != Surface::Roof {
                self.pond[i] = POOL_MM;
                s.outlet = i;
                self.order.push(i);
            }
        }
        for (i, s) in sites.iter().enumerate() {
            if s.surface == Surface::Roof {
                self.pond[i] = 0.;
                self.order.push(i);
            }
        }
        self.order.reverse();
        debug_assert_eq!(self.order.len(), sites.len());
    }
    // The playback path discards the audit budget. Inlining allows the
    // compiler to remove its f64 reductions in long-running seeks.
    #[inline(always)]
    pub fn advance(
        &mut self,
        sites: &[Site],
        cells: &mut [Cell],
        remains: &mut [Remains],
        seed: u64,
        scenario: Climate,
        start: u64,
    ) -> Budget {
        let (steps, n) = events(seed, scenario, start, STEP);
        self.season.sample(seed, scenario, start, STEP);
        self.solve_for(sites, cells, remains, &steps[..n], true)
    }

    pub(crate) fn cover(&self) -> [f32; 5] {
        self.season.cover
    }

    #[inline(always)]
    pub(crate) fn advance_v5(
        &mut self,
        sites: &[Site],
        cells: &mut [Cell],
        remains: &mut [Remains],
        seed: u64,
        scenario: Climate,
        start: u64,
    ) -> Budget {
        let (steps, n) = events(seed, scenario, start, STEP);
        self.solve_for(sites, cells, remains, &steps[..n], false)
    }

    #[cfg(test)]
    fn solve(
        &mut self,
        sites: &[Site],
        cells: &mut [Cell],
        remains: &mut [Remains],
        steps: &[Event],
    ) -> Budget {
        self.solve_for(sites, cells, remains, steps, false)
    }

    #[inline(always)]
    fn solve_for(
        &mut self,
        sites: &[Site],
        cells: &mut [Cell],
        remains: &mut [Remains],
        steps: &[Event],
        coupled: bool,
    ) -> Budget {
        let mut b = Budget::default();
        self.routed_flux.clear();
        self.routed_flux
            .resize(cells.len() * steps.len(), Flux::default());
        // Restore the original arithmetic at each former rounding
        // boundary for old save versions, including interrupted storms.
        let round = |v: f64| {
            if self.evolving {
                v
            } else {
                f64::from(v as f32)
            }
        };
        if coupled {
            self.season
                .drop_leaves(sites, cells, &mut self.routed, &mut b);
            for &i in &self.inlets {
                let link = &mut self.links[i];
                link.count = link.receiver.iter().filter(|&&r| !cells[r].exposed).count();
            }
        }
        for e in steps {
            b.rain += f64::from(e.rain) * cells.len() as f64;
            b.snowfall += f64::from(e.snow.snowfall) * cells.len() as f64;
        }
        let duration = steps.iter().map(|e| e.hours).sum::<f32>();
        for &i in &self.order {
            let s = &sites[i];
            let c = &mut cells[i];
            let r = &mut remains[i];
            let roof = s.surface == Surface::Roof && !c.exposed;
            let open = r.breakup;
            let permeability = if s.surface.soil() {
                1.
            } else if roof {
                0.035 + c.damage * 0.4
            } else {
                let cracks = 0.12 + c.damage * 0.62 + c.roots * 0.19;
                cracks + (1. - cracks) * open
            };
            let intake = 0.225 * permeability; // mm/hour
            let mut cover = c.tree;
            let mut leaf = c.tree;
            if coupled {
                c.cycle.drip_mm = 0.;
                if self.evolving {
                    // Seasons act on overhanging branches even if there is
                    // no stem in this sample. Combine gaps multiplicatively.
                    let mut open = 1.;
                    let mut light = 1.;
                    for (branch, season) in s.canopy.into_iter().zip(self.season.cover) {
                        open *= 1. - branch * (0.12 + 0.88 * season);
                        light *= 1. - branch * season;
                    }
                    cover = 1. - open;
                    leaf = 1. - light;
                } else if c.tree > 0. {
                    leaf *= self.season.cover[c.species(s) as usize];
                    cover = 0.12 * c.tree + 0.88 * leaf;
                }
            }
            let overhead =
                coupled && (cover > 0. || c.cycle.canopy_mm > 0. || c.cycle.branch_snow_mm > 0.);
            let shade = (0.4 + 0.6 * s.light) * (1. - 0.3 * cover);
            let plants = 0.42 + c.grass * 0.44 + leaf * 0.58 + c.scrub * 0.34 + 0.46 * s.meadow;
            let coastal_grate = s.drain && center(i)[0] >= crate::HALF_X - 24.;
            self.runoff[i] = 0.;
            let mut drain = if s.drain {
                11.25 * (1. - c.clog).powi(2)
            } else {
                0.
            };
            // Once a bay is gone, so is its downspout.
            let trap = if (c.exposed && !self.evolving) || i == s.outlet {
                POOL_MM
            } else if roof {
                0.3
            } else if self.evolving {
                (self.capacity[i] * Basin::scale(c, r) + self.pond[i]).min(POOL_MM)
            } else {
                self.capacity[i] * Basin::scale(c, r)
            };
            let state = std::mem::take(&mut self.routed[i]);
            let mut sediment = 0.;
            let mut exposure = 0.;
            let mut recharge = 0.;
            for (k, e) in steps.iter().enumerate() {
                let mut et = e.et * shade;
                let mut fresh = 0.;
                let mut surviving = 0.;
                let delivered = self.routed_flux[i * steps.len() + k];
                let mut water =
                    round(f64::from(c.pool + if overhead { 0. } else { e.rain }) + delivered.water);
                if c.snow > 0. || e.snow.snowfall > 0. {
                    let light = s.light * (1. - 0.35 * cover);
                    let melt = e.snow.melt(&mut c.snow, light);
                    if (overhead || e.packing.is_some()) && e.snow.snowfall > 0. {
                        e.snow.melt(&mut fresh, light);
                    }
                    surviving = (c.snow - fresh).max(0.);
                    water = round(water + f64::from(melt));
                    b.melt += f64::from(melt);
                }
                if overhead {
                    water = round(
                        water
                            + f64::from(c.cycle.intercept(
                                cover,
                                e,
                                fresh,
                                &mut c.snow,
                                &mut et,
                                &mut b,
                            )),
                    );
                }
                if c.snow > SNOW_MM {
                    b.exported += f64::from(c.snow - SNOW_MM);
                    c.snow = SNOW_MM;
                }
                if let Some(pack) = e.packing
                    && (c.snow > 0. || c.cycle.snow_density_kg_m3 > 0.)
                {
                    c.cycle.snow_density_kg_m3 =
                        pack.apply(c.cycle.snow_density_kg_m3, surviving, c.snow, e.hours);
                }
                let soak = (intake * e.hours).min(water as f32).min(SOIL_MM - c.soil);
                c.soil += soak;
                water = round(water - f64::from(soak)).max(0.);
                let film = (water as f32).min(et * 0.55);
                let uptake = c.soil.min((et - film) * plants);
                water = round(water - f64::from(film)).max(0.);
                c.soil -= uptake;
                b.evaporated += f64::from(film + uptake);
                let leach = ((c.soil - 45.).max(0.) * 0.29 + c.soil * 0.018) * (e.hours / 120.);
                c.soil -= leach;
                let open_hours = if coastal_grate && self.evolving {
                    let level = (water as f32).min(POOL_MM) / 16.;
                    let lo = (level as usize).min(3);
                    e.open_hours[lo]
                        + (level - lo as f32) * (e.open_hours[lo + 1] - e.open_hours[lo])
                } else if coastal_grate {
                    e.hours - e.gated_hours
                } else {
                    e.hours
                };
                if coupled {
                    // Apportion the seasonal loss across the events so
                    // early runoff cannot transport the entire step's litter.
                    c.cycle.leaves_kg += delivered.leaves + state.fall * e.fraction;
                    if s.drain {
                        cycle::trap(c, water as f32, e.hours, &mut b);
                        drain = 11.25 * (1. - c.clog).powi(2);
                    }
                }
                let outfall = (drain * open_hours * s.pipe).min(water as f32);
                water = round(water - f64::from(outfall)).max(0.);
                if coupled && s.drain {
                    let diverted = self.links[i].divert(c, e.hours, water as f32);
                    water = round(water - f64::from(diverted)).max(0.);
                }
                recharge += leach;
                b.exported += f64::from(outfall);
                if water > f64::from(trap) && s.outlet != i && (!c.exposed || self.evolving) {
                    let amount = round(water - f64::from(trap));
                    let sent = amount as f32;
                    self.runoff[i] += sent;
                    let next = &mut self.routed_flux[s.outlet * steps.len() + k];
                    next.water = round(next.water + amount);
                    if coupled && c.cycle.leaves_kg > 0. {
                        let ground = if s.surface.soil() { 0.32 } else { 0.88 };
                        let mobile = ground * (1. - 0.71 * c.roots) * unit(sent / 12.);
                        let washed = c.cycle.leaves_kg * mobile;
                        c.cycle.leaves_kg -= washed;
                        next.leaves += washed;
                        b.washed_kg += f64::from(washed);
                    }
                    water = f64::from(trap);
                    // Equivalent thickness entrained by overland flow. Rain
                    // intensity above 1 mm/h increases detachment. Rooted
                    // material resists scour. Settle only after all events.
                    sediment += sent * (sent / e.hours.max(0.01) - 1.).clamp(0., 8.);
                }
                c.pool = (water as f32).min(POOL_MM);
                b.exported += round(water - f64::from(POOL_MM)).max(0.);
                exposure += e.hours * unit(c.soil / SOIL_MM + c.pool / 23.);
            }
            // Slow reservoir feedback is evaluated once after the events.
            // A damaged roof leaks part of its percolation into the cellar.
            if coupled {
                if roof || c.cycle.basement_mm > 0. {
                    c.cycle.seep(
                        if roof { recharge } else { 0. },
                        c.damage,
                        duration / 120.,
                        &mut b,
                    );
                }
                if c.cycle.leaves_kg > 0. || c.cycle.grate_kg > 0. {
                    self.season.decay(c, &mut b);
                    if s.drain {
                        cycle::obstruction(c);
                    }
                }
            }
            if roof {
                if !coupled {
                    b.exported += f64::from(recharge);
                }
            } else {
                let saturation = c.groundwater / AQUIFER_MM;
                let fraction = duration / 120.;
                let rise =
                    ((42. - c.soil).max(0.) * 0.17 * saturation * fraction).min(c.groundwater);
                let drain = (c.groundwater - rise) * (0.025 + 0.061 * s.low_point) * fraction;
                c.soil += rise;
                let gross = c.groundwater - rise - drain + recharge;
                c.groundwater = gross.min(AQUIFER_MM);
                b.exported += f64::from(drain + (gross - c.groundwater));
            }
            c.wet = unit(c.wet + 0.26 * (exposure / 120. - c.wet * duration / 120.));
            // Newly received material cannot leapfrog to the next basin.
            let erosion = r.cover_mm.min(sediment * 0.00018 * (1. - 0.87 * c.roots));
            if erosion > 0. {
                self.routed[s.outlet].deposit += erosion;
            }
            let retained = r.cover_mm - erosion + state.deposit;
            r.cover_mm = retained.min(650.);
            b.sediment_exported += f64::from(retained - r.cover_mm);
        }
        if coupled {
            for &i in &self.inlets {
                self.links[i].deliver(cells, &mut b);
            }
        }
        b
    }
}

/// Derive a partial-step view from the committed starting state. It is
/// deliberately not a checkpoint; the full step will be evaluated exactly
/// once by the worker as usual, regardless of camera, pause or frame rate.
pub struct WaterView {
    solver: Stormwater,
    terrain: crate::land::Catchment,
    access: Access,
    cells: Vec<Cell>,
    remains: Vec<Remains>,
}

impl WaterView {
    pub fn new(map: &crate::District, state: &Snapshot) -> Self {
        Self {
            solver: Stormwater::new(&map.sites),
            terrain: crate::land::Catchment::new(),
            access: Access::new(map, &state.buildings),
            cells: Vec::new(),
            remains: Vec::new(),
        }
    }

    pub fn cells(&self) -> &[Cell] {
        &self.cells
    }

    pub fn at(&mut self, map: &crate::District, state: &Snapshot, seconds: u64) -> &[Cell] {
        self.cells.clone_from(&state.cells);
        self.remains.clone_from(&state.remains);
        let duration = seconds % STEP;
        if duration != 0 && state.version >= 5 {
            self.access.refresh(map, &state.buildings, false);
            let (steps, n) = events(map.seed, state.climate, seconds - duration, duration);
            let coupled = state.version >= crate::CYCLE_VERSION;
            let sites = if state.version >= crate::STRATA {
                self.terrain.refresh(&self.access.sites, state);
                self.terrain.update_stores(map, &state.land);
                self.solver.regrade(&mut self.terrain.sites);
                &self.terrain.sites
            } else {
                if self.solver.evolving {
                    self.solver = Stormwater::new(&map.sites);
                }
                &self.access.sites
            };
            if coupled {
                self.solver
                    .season
                    .sample(map.seed, state.climate, seconds - duration, duration);
            }
            self.solver.solve_for(
                sites,
                &mut self.cells,
                &mut self.remains,
                &steps[..n],
                coupled,
            );
        }
        &self.cells
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CELLS, DEFAULT_SEED, YEAR};

    #[test]
    fn rain_spills_over_a_saddle_and_never_routs_in_circles() {
        let mut sites = crate::District::new(13).sites;
        let i = crate::index(0., 0.);
        for (j, s) in sites.iter_mut().enumerate() {
            s.surface = Surface::Pavement;
            s.grade = if i == j { -26. } else { 0. };
        }
        let mut solver = Stormwater::new(&sites);
        solver.regrade(&mut sites);
        assert!((solver.pond[i] - 26.).abs() < 0.001);
        let mut index = vec![0usize; sites.len()];
        for (rank, &j) in solver.order.iter().enumerate() {
            index[j] = rank;
        }
        for (j, s) in sites.iter().enumerate() {
            assert!(s.outlet == j || index[j] < index[s.outlet]);
        }
        let n = sites[i].outlet;
        sites[n].grade = 50.;
        solver.regrade(&mut sites);
        assert_ne!(n, sites[i].outlet);
        assert_eq!(solver.capacity[i], Basin::new(i, &sites[i]).capacity);
        sites[i].grade = -300.;
        solver.regrade(&mut sites);
        assert_eq!(solver.pond[i], POOL_MM);
    }

    #[test]
    fn subgrid_stages_match_summed_tile_volume_even_on_partial_wetting() {
        let map = District::new(DEFAULT_SEED);
        let mut partly_wet = false;
        for (i, s) in map.sites.iter().enumerate().step_by(7) {
            let basin = Basin::new(i, s);
            assert!(basin.capacity.is_finite());
            let mut c = Cell::init(s);
            for pool in [0., 0.05, 0.6, 5., 12., POOL_MM] {
                c.pool = pool;
                let d = basin.depths(&c, &Remains::default());
                let volume = d.iter().map(|x| x.max(0.)).sum::<f32>() / COUNT as f32;
                assert!((volume - pool).abs() < 0.00006);
                partly_wet |= d.iter().any(|&x| x > 0.) && d.iter().any(|&x| x < 0.);
            }
        }
        assert!(partly_wet);
    }

    #[test]
    fn event_routing_closes_water_budget_through_storms_and_snow() {
        let map = District::new(DEFAULT_SEED);
        let mut network = Stormwater::new(&map.sites);
        for climate in [
            Climate::Bellwater,
            Climate::Portland,
            Climate::Warm,
            Climate::HighWater,
        ] {
            let mut state = Snapshot::fresh(&map);
            for start in (0..YEAR).step_by(STEP as usize) {
                let before = storage(&state.cells);
                let b = network.advance(
                    &map.sites,
                    &mut state.cells,
                    &mut state.remains,
                    map.seed,
                    climate,
                    start,
                );
                let met = climate.forcing(map.seed, start);
                assert!(
                    ((b.rain + b.snowfall) / CELLS as f64 - (met.rain + met.snow.snowfall) as f64)
                        .abs()
                        < 0.0001
                );
                let residual = before + b.rain + b.snowfall
                    - b.evaporated
                    - b.exported
                    - storage(&state.cells);
                assert!(residual.abs() / (CELLS as f64) < 0.00005);
                assert!(state.cells.iter().all(Cell::valid));
            }
        }
    }

    #[test]
    fn equal_depth_storms_have_different_intensity_and_drainage() {
        let map = District::new(DEFAULT_SEED);
        let mut network = Stormwater::new(&map.sites);
        let mut simulate = |hours, clog| {
            let mut a = Snapshot::fresh(&map);
            a.cells.iter_mut().for_each(|c| c.clog = clog);
            let series = [
                Event {
                    hours,
                    rain: 44.,
                    ..Default::default()
                },
                Event {
                    hours: 120. - hours,
                    ..Default::default()
                },
            ];
            network.solve(&map.sites, &mut a.cells, &mut a.remains, &series);
            a
        };
        let rapid = simulate(1., 0.);
        let gentle = simulate(112., 0.);
        let blocked = simulate(112., 1.);
        let soil = |s: &Snapshot| s.cells.iter().map(|c| c.soil).sum::<f32>();
        assert!(soil(&gentle) > soil(&rapid));
        assert!(storage(&blocked.cells) > storage(&gentle.cells));
    }

    #[test]
    fn transported_fines_settle_in_next_basin_and_roots_protect_soil() {
        let map = District::new(DEFAULT_SEED);
        let mut network = Stormwater::new(&map.sites);
        let (i, donor) = map
            .sites
            .iter()
            .enumerate()
            .find(|(i, s)| s.surface.road() && !s.drain && *i != s.outlet)
            .unwrap();
        let mut run = |roots| {
            let mut a = Snapshot::fresh(&map);
            a.cells[i].roots = roots;
            a.remains[i].cover_mm = 4.;
            let step = [Event {
                hours: 3.,
                rain: 50.,
                ..Default::default()
            }];
            let b = network.solve(&map.sites, &mut a.cells, &mut a.remains, &step);
            assert_eq!(b.sediment_exported, 0.);
            let downstream = a.remains[donor.outlet].cover_mm;
            assert!((a.remains[i].cover_mm + downstream - 4.).abs() < 0.00001);
            downstream
        };
        let scoured = run(0.);
        let protected = run(1.);
        assert!(scoured > protected && protected > 0.);
    }

    #[test]
    fn tides_beat_through_spring_and_neap_but_never_cross_the_quay() {
        let range = |start| {
            let mut low = 0_f32;
            let mut high = -3_f32;
            for offset in (0..crate::DAY).step_by(600) {
                let time = start + offset;
                let level = Climate::Portland.sea_level_m(time);
                let raised = Climate::HighWater.sea_level_m(time);
                assert_eq!(level, Climate::Bellwater.sea_level_m(time));
                assert_eq!(level, Climate::Warm.sea_level_m(time));
                assert_eq!(tide_gate(level), 0.);
                assert!((raised - level - 0.8).abs() < 1e-5);
                assert!(level >= -2.56 && raised < -0.16);
                low = low.min(level);
                high = high.max(level);
            }
            high - low
        };
        assert!(range(0) > range(7 * crate::DAY) + 0.45);
        assert!(range(14 * crate::DAY) > range(7 * crate::DAY) + 0.45);
        assert!(range(crate::LIMIT - crate::DAY) > 0.65);
    }

    #[test]
    fn rising_tailwater_restricts_only_the_coastal_flap_gates() {
        let map = District::new(DEFAULT_SEED);
        let mut storm = Stormwater::new(&map.sites);
        let first = |x: f32| {
            map.sites
                .iter()
                .enumerate()
                .find(|(i, s)| s.drain && (center(*i)[0] - x).abs() < 22.)
                .unwrap()
                .0
        };
        let west = first(-90.);
        let east = first(117.);
        let mut run = |start, climate| {
            let mut state = Snapshot::fresh(&map);
            state.cells[east].pool = 1.;
            state.cells[west].pool = 1.;
            let (mut steps, n) = events(map.seed, climate, start, 1800);
            for e in &mut steps[..n] {
                e.rain = 0.;
                e.snow = Snow::default();
                e.et = 0.;
            }
            let b = storm.solve(
                &map.sites,
                &mut state.cells,
                &mut state.remains,
                &steps[..n],
            );
            assert_eq!(b.rain, 0.);
            (state.cells[west].pool, state.cells[east].pool)
        };
        assert_eq!(run(0, Climate::Portland), (0., 0.));
        let (inland, coastal) = run(0, Climate::HighWater);
        assert_eq!(inland, 0.);
        assert!(coastal > 0. && coastal <= 1.);
        assert_eq!(run(6 * 3600, Climate::HighWater), (0., 0.));
    }

    #[test]
    fn raised_level_pairs_weather_and_changes_storm_retention_after_replay() {
        let mut base = crate::Timeline::scenario(DEFAULT_SEED, Climate::Portland);
        let mut high = crate::Timeline::scenario(DEFAULT_SEED, Climate::HighWater);
        let mut found = false;
        for step in 1..=72 {
            let t = step * STEP;
            let a = Climate::Portland.forcing(DEFAULT_SEED, t - STEP);
            let b = Climate::HighWater.forcing(DEFAULT_SEED, t - STEP);
            assert_eq!(
                (a.rain, a.et, a.snow.snowfall),
                (b.rain, b.et, b.snow.snowfall)
            );
            if !found {
                base.seek(t);
                high.seek(t);
                found = base.now.cells != high.now.cells;
            }
        }
        assert!(found);
        let mut loaded = crate::Timeline::load(high.now.clone()).unwrap();
        loaded.seek(0);
        loaded.seek(high.now.seconds);
        assert_eq!(loaded.now, high.now);
    }

    #[test]
    fn perched_storage_supports_a_drying_root_zone() {
        let map = District::new(DEFAULT_SEED);
        let mut network = Stormwater::new(&map.sites);
        let i = map.sites.iter().position(|s| s.surface.soil()).unwrap();
        let mut state = Snapshot::fresh(&map);
        let c = &mut state.cells[i];
        c.soil = 10.;
        c.groundwater = AQUIFER_MM;
        let before = storage(&state.cells);
        let b = network.solve(
            &map.sites,
            &mut state.cells,
            &mut state.remains,
            &[Event {
                hours: 120.,
                ..Default::default()
            }],
        );
        assert!(state.cells[i].soil > 10. && state.cells[i].groundwater < AQUIFER_MM);
        assert!((storage(&state.cells) + b.exported - before).abs() / (CELLS as f64) < 1e-5);
    }

    #[test]
    fn replaying_partial_storm_does_not_change_the_committed_balance() {
        let map = District::new(DEFAULT_SEED);
        let state = Snapshot::fresh(&map);
        let mut v = WaterView::new(&map, &state);
        let start = state.clone();
        let time = (0..YEAR)
            .step_by(1800)
            .find(|&t| crate::weather(map.seed, t).rain_mm_h > 1. && t % STEP > 1800)
            .unwrap()
            + 1800;
        let first = v.at(&map, &state, time).to_vec();
        assert!(first.iter().any(|c| c.pool > 0.));
        assert_eq!(v.at(&map, &state, 0), start.cells);
        assert_eq!(v.at(&map, &state, time), first);
        assert!(state == start);
    }
}

#[cfg(test)]
#[path = "coupling_tests.rs"]
mod coupling_tests;
