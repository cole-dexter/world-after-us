//! Material on and below the street. Coarse blocks, mobile fines and export
//! form a mass balance separate from the decay pointers attached to each lot.
//! All heights are relative to undisturbed ground. One site covers 16 m².
mod catchment;
mod marsh;
mod stands;
use crate::*;
pub(crate) use catchment::Catchment;
pub use marsh::Marsh;
pub(crate) use marsh::marsh_month;
use serde::{Deserialize, Serialize};
pub(crate) use stands::forest_month;
pub use stands::{Cause, Stand, crown_base};

/// Initial relief above the quay datum. A gentle (~3% maximum) ascent
/// to a 2.35 m bench beyond the tram line. Synthetic, not a surveyed DEM.
pub fn terrace_m(x: f32) -> f32 {
    let u = unit((-x - 6.) / (HALF_X - 6.));
    2.35 * u * u * (3. - 2. * u)
}

pub const AREA_M2: f32 = CELL_M * CELL_M;
const LOOSE: f64 = 1_290.;
const COMPACT: f64 = 1_840.;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Land {
    pub bed: Vec<Bed>,
    /// Material on surviving floors. Released when their deck fails.
    pub retained_kg: f64,
    pub exported_kg: f64,
    pub slumps: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bed {
    pub blocks_kg: f64,
    pub sand_kg: f64,
    pub void_m: f32,
    pub sag_m: f32,
    pub packing: f32,
    pub rise_m: f32,
    pub heave_m: f32,
    /// Organic dry mass in kg/m². Available nitrogen is in g/m².
    pub humus: f32,
    pub detritus: f32,
    pub nitrogen: f32,
    pub fungi: f32,
    pub brine: f32,
    pub retreat_m: f32,
    pub abrasion_m: f32,
    pub pipe_loss: f32,
    /// Signed net subsurface water exchange over the last five days.
    pub seep_mm: f32,
    /// Peak salt water depth and duration over that interval.
    pub sea_mm: f32,
    pub sea_hours: f32,
    pub stand: Stand,
    #[serde(default, skip_serializing_if = "Marsh::empty")]
    pub marsh: Marsh,
    #[serde(default)]
    pub runoff_mm: f32,
    /// Equivalent hours of full wetting accumulated across the whole month.
    pub overwash_h: f32,
    #[serde(default)]
    pub buried_kg: f64,
    /// Minimum connected harbour stage in metres. Set by the spill search.
    #[serde(default = "dry_sill")]
    pub sill_m: f32,
}

fn dry_sill() -> f32 {
    32.
}

impl Bed {
    /// Surviving height of the east quay cap above the district datum.
    pub fn quay_m(&self, site_key: u64) -> f32 {
        0.38 + 0.41 * sample(site_key ^ 0x381) - self.retreat_m * 0.55 - self.abrasion_m * 0.36
    }

    pub fn thickness(&self) -> f32 {
        let rho = LOOSE + f64::from(self.packing) * (COMPACT - LOOSE);
        ((self.blocks_kg / rho + self.sand_kg / (rho + 90.)) / f64::from(AREA_M2)) as f32
    }
    pub fn valid(&self, t: u64) -> bool {
        [self.blocks_kg, self.sand_kg, self.buried_kg]
            .into_iter()
            .all(|q| (0.0..=5e7).contains(&q))
            && [self.packing, self.fungi, self.pipe_loss, self.brine]
                .into_iter()
                .all(|x| (0.0..=1.0).contains(&x))
            && (0.0..=6.).contains(&self.void_m)
            && (0.0..=6.).contains(&self.sag_m)
            && (-10.0..=40.).contains(&self.rise_m)
            && (0.0..=1.).contains(&self.heave_m)
            && [self.humus, self.detritus, self.nitrogen]
                .into_iter()
                .all(|q| (0.0..=200.).contains(&q))
            && (0.0..=16.).contains(&self.retreat_m)
            && (0.0..=8.).contains(&self.abrasion_m)
            && (-300.0..=300.).contains(&self.seep_mm)
            && (0.0..=20000.).contains(&self.sea_mm)
            && (0.0..=120.01).contains(&self.sea_hours)
            && (-16.0..=64.).contains(&self.sill_m)
            && (0.0..=1.0e7).contains(&self.runoff_mm)
            && (0.0..=720.01).contains(&self.overwash_h)
            && self.stand.valid(t)
            && self.marsh.valid(t)
    }
    pub fn inundation(&self, stage: f32, ground: f32) -> f32 {
        if stage >= self.sill_m {
            (stage - ground - self.rise_m).max(0.)
        } else {
            0.
        }
    }
}

impl Land {
    pub(crate) fn initial(map: &District, cells: &[Cell]) -> Self {
        let bed = map
            .sites
            .iter()
            .zip(cells)
            .map(|(s, c)| {
                let soil = s.surface.soil();
                Bed {
                    humus: if soil {
                        1.6 + 3.4 * sample(s.key ^ 730)
                    } else {
                        0.
                    },
                    detritus: if soil { 0.35 } else { 0. },
                    nitrogen: if soil { 14. } else { 0.28 },
                    fungi: if soil { 0.40 } else { 0.02 },
                    stand: Stand::from_cell(c, c.species(s)),
                    sill_m: dry_sill(),
                    ..Bed::default()
                }
            })
            .collect();
        Self {
            bed,
            ..Self::default()
        }
    }

    pub fn total_kg(&self) -> f64 {
        self.retained_kg
            + self.exported_kg
            + self
                .bed
                .iter()
                .map(|b| b.blocks_kg + b.sand_kg)
                .sum::<f64>()
    }
    pub fn mineral_difference(&self, map: &District, buildings: &[[Bay; 4]]) -> f64 {
        let fallen = map
            .lots
            .iter()
            .zip(buildings)
            .map(|(lot, bays)| {
                let count = bays
                    .iter()
                    .map(|b| lot.floors.saturating_sub(b.levels) as usize)
                    .sum::<usize>();
                count as f64 * f64::from(mineral_kg(lot))
            })
            .sum::<f64>();
        self.total_kg() - fallen
    }

    pub(crate) fn valid(&self, now: &Snapshot, map: &District) -> bool {
        self.bed.len() == CELLS
            && self
                .bed
                .iter()
                .all(|b| b.valid(now.seconds) && (now.version >= MARSH_VERSION || b.marsh.empty()))
            && (0.0..=1e9).contains(&self.retained_kg)
            && (0.0..=1e9).contains(&self.exported_kg)
            && self.slumps < 1_000_000_000
            && self.mineral_difference(map, &now.buildings).abs() < 0.05
            && (self.retained_kg - self.bed.iter().map(|b| b.buried_kg).sum::<f64>()).abs() < 0.05
    }

    /// Signed elevation offset for roots, road surfaces, rubble and the
    /// walking camera. Bilinear sampling is continuous across block joins.
    pub fn rise(&self, x: f32, z: f32) -> f32 {
        if self.bed.len() != CELLS {
            return 0.;
        }
        let u = ((x + HALF_X) / CELL_M).clamp(0., (W - 1) as f32);
        let v = ((z + HALF_Z) / CELL_M).clamp(0., (H - 1) as f32);
        let a = (u as usize).min(W - 2);
        let b = (v as usize).min(H - 2);
        let t = u - a as f32;
        let r = v - b as f32;
        let row = |i: usize| self.bed[i].rise_m * (1. - t) + self.bed[i + 1].rise_m * t;
        row(b * W + a) * (1. - r) + row((b + 1) * W + a) * r
    }

    /// Offset relative to the district origin, before kerbs or microrelief.
    pub fn elevation(&self, x: f32, z: f32) -> f32 {
        if self.bed.is_empty() {
            return 0.;
        }
        terrace_m(x) + self.rise(x, z)
    }

    pub fn depth(&self, i: usize) -> f32 {
        self.bed.get(i).map_or(0., |b| b.rise_m)
    }

    /// Deposit at actual contacts. Roof material caught at an intermediate
    /// level stays on that bay until the supporting member below is lost.
    pub(crate) fn receive(&mut self, map: &District, lost: &[Failure], cells: &[Cell]) {
        for f in lost {
            let lot = &map.lots[f.lot];
            let i = lot.roof[f.bay];
            let floor = f64::from(mineral_kg(lot));
            let mut mass = floor;
            if cells[i].exposed {
                let site = &mut self.bed[i];
                mass += site.buried_kg;
                self.retained_kg = (self.retained_kg - site.buried_kg).max(0.);
                site.buried_kg = 0.;
                if f.level == 1 {
                    // A cellar occupies the bay footprint, not the street.
                    let depth = 0.54 + 1.14 * sample(lot.key ^ 0x372);
                    for &q in &map.chunks[lot.block] {
                        let [x, z] = center(q);
                        if map.sites[q].lot == Some(f.lot) && lot.bay(x, z) == f.bay {
                            self.bed[q].void_m = depth;
                        }
                    }
                }
            } else {
                let caught = mass * 0.27;
                mass -= caught;
                self.retained_kg += caught;
                self.bed[i].buried_kg += caught;
            }
            let sum = f
                .rubble
                .iter()
                .map(|r| f64::from(r.radius).powi(2))
                .sum::<f64>()
                .max(1e-10);
            // The fine part forms a talus at the wall. A block cannot land
            // inside another occupied building. Project such impacts to its foot.
            let toe = lot.feet[f.bay];
            self.bed[toe].sand_kg += mass * 0.095;
            let [cx, cz] = lot.bay_center(f.bay);
            let mut footprint = [0usize; 9];
            let mut count = 0;
            for n in [
                i,
                map.sites[i].neighbors[0],
                map.sites[i].neighbors[1],
                map.sites[i].neighbors[2],
                map.sites[i].neighbors[3],
                index(cx, cz),
            ] {
                if !footprint[..count].contains(&n) && cells[n].exposed {
                    footprint[count] = n;
                    count += 1;
                }
            }
            if count > 0 {
                for &n in &footprint[..count] {
                    self.bed[n].blocks_kg += mass * 0.565 / count as f64;
                }
            } else {
                self.bed[toe].blocks_kg += mass * 0.565;
            }
            for frag in &f.rubble {
                let contact = index(frag.p[0], frag.p[2]);
                let weight = f64::from(frag.radius).powi(2) / sum;
                let target = if map.sites[contact].lot.is_some() && !cells[contact].exposed {
                    toe
                } else {
                    contact
                };
                self.bed[target].blocks_kg += mass * 0.34 * weight;
            }
        }
    }
    pub(crate) fn weather(
        &mut self,
        map: &District,
        cells: &[Cell],
        remains: &[Remains],
        met: Forcing,
        p: Parameters,
        deposit: &mut [[f64; 3]],
    ) {
        // Ordinary erosion and intermittent slumps read the same *old* free
        // surface. Credits are applied after the donor loop.
        deposit.fill([0.; 3]);
        for (i, b) in self.bed.iter_mut().enumerate() {
            let c = &cells[i];
            let buried = map.sites[i].lot.is_some() && !c.exposed;
            if buried {
                b.runoff_mm = 0.;
                continue;
            }
            let wet = c.wet;
            let frost = wet * met.frost;
            let load = unit(b.thickness() / 1.2);
            let dt = 1. / 12.;
            let rate =
                (0.003 + 0.012 * wet + 0.03 * frost + 0.003 * c.roots + 0.005 * b.brine) * dt;
            let ground = b.blocks_kg * f64::from(rate);
            b.blocks_kg -= ground;
            b.sand_kg += ground;
            let push = (wet * 0.55 + frost + load * 0.76 + 0.1) * p.settlement;
            let sink = b.void_m * (1. - (-0.024 * push * dt).exp());
            b.sag_m += sink;
            b.void_m -= sink;
            b.packing = unit(b.packing + (1. - b.packing) * 0.028 * dt * push);
            b.heave_m += (0.155 * c.roots + 0.072 * unit(b.stand.dbh_cm / 45.) - b.heave_m) * 0.035;
            let s = &map.sites[i];
            let cover = remains[i].cover_mm * 0.001;
            let soil = if s.surface.soil() {
                (b.humus - 3.3).max(0.)
            } else {
                b.humus
            };
            b.rise_m = b.thickness() + b.heave_m + cover + soil * 0.005 - b.sag_m - b.abrasion_m
                + b.marsh.soil_m();
        }
        for (i, s) in map.sites.iter().enumerate() {
            let b = &self.bed[i];
            if b.sand_kg <= 0. && b.blocks_kg <= 0. {
                continue;
            }
            deposit[i][1] = f64::from(b.thickness());
            let base = s.surface.height() + terrace_m(center(i)[0]) + b.rise_m;
            let mut drop = 0.;
            let mut sink = i;
            for n in s.neighbors {
                if map.sites[n].lot.is_some() && !cells[n].exposed {
                    continue;
                }
                let h = base
                    - self.bed[n].rise_m
                    - map.sites[n].surface.height()
                    - terrace_m(center(n)[0]);
                if h > drop {
                    drop = h;
                    sink = n;
                }
            }
            let b = &mut self.bed[i];
            let ebb = b.overwash_h / 720.;
            let flow = unit(b.runoff_mm / 45. + 0.45 * ebb + met.rain / 420.);
            let hold = unit(1. - cells[i].roots * 0.87) * (1. - 0.58 * b.marsh.cover());
            let edge = (i + 1).is_multiple_of(W);
            let mobility = flow * hold * p.wash;
            let slope = unit(drop / CELL_M);
            // Edge outwash and fine suspension on the receding inundation.
            // Only the connected, wetted strip contributes to the latter.
            let reach = (HALF_X - center(i)[0]) / CELL_M;
            let entrained = 0.0032 * hold * p.wash * ebb / (1. + reach * 0.23);
            let abrasion = entrained + if edge { 0.023 * mobility } else { 0.0 };
            let slip = (drop - 1.5 - 0.8 * cells[i].roots).max(0.);
            let frac = (0.0008 + 0.014 * slope) * mobility;
            let to_sea = b.sand_kg * f64::from(abrasion);
            b.sand_kg -= to_sea;
            self.exported_kg += to_sea;
            if sink != i {
                let slide = (f64::from(slip) * f64::from(AREA_M2) * COMPACT * 0.18)
                    .min(b.sand_kg + b.blocks_kg);
                if slide > 1. {
                    self.slumps += 1;
                }
                let gravel = b.blocks_kg.min(slide * 0.55);
                let loose = b.sand_kg.min(slide - gravel + b.sand_kg * f64::from(frac));
                b.sand_kg -= loose;
                b.blocks_kg -= gravel;
                deposit[sink][0] += loose;
                deposit[sink][2] += gravel;
            }
        }
        for (i, b) in self.bed.iter_mut().enumerate() {
            let prior = deposit[i][1] as f32;
            b.sand_kg += deposit[i][0];
            b.blocks_kg += deposit[i][2];
            b.overwash_h = 0.;
            b.rise_m += b.thickness() - prior;
            b.runoff_mm = 0.;
        }
    }
}
