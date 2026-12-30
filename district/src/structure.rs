//! Four-column support graph and small bounded rigid fragment model.
//! Capacities are dimensionless storytelling parameters, not stress calculations.
mod contact;
mod frame;
mod members;
use crate::{
    CURB_M, Cell, District, FLOOR_M, Forcing, Lot, Style, Surface, index, sample, sign, unit,
};
pub(crate) use frame::update as frame_step;
pub use frame::{Audit, Driver, Fracture, Frame, Impact, Member, Storey};
pub use members::{Deck, Weathering, mineral_kg};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bay {
    pub levels: u8,
    pub crack: f32,
    pub corrosion: f32,
    pub rot: f32,
    pub spall: f32,
    pub ivy: f32,
    pub damp: f32,
    pub capacity: f32,
    pub demand: f32,
    #[serde(default)]
    pub weathering: Weathering,
    #[serde(default)]
    pub frame: Frame,
}

impl Bay {
    pub fn new(lot: &Lot, k: usize) -> Self {
        let wear = sample(lot.key ^ k as u64);
        Self {
            levels: lot.floors,
            crack: 0.02 + 0.06 * wear,
            corrosion: 0.013 * wear,
            rot: 0.018 * wear,
            spall: 0.,
            ivy: 0.,
            damp: 0.12,
            capacity: 1.,
            demand: 0.55,
            weathering: Weathering::default(),
            frame: Frame::default(),
        }
    }
    pub fn valid(&self, lot: &Lot) -> bool {
        self.levels <= lot.floors
            && self.weathering.valid(lot)
            && self.frame.valid(lot)
            && [
                self.crack,
                self.corrosion,
                self.rot,
                self.spall,
                self.ivy,
                self.damp,
                self.capacity,
            ]
            .into_iter()
            .all(|n| (0. ..=1.).contains(&n))
            && (0. ..=2.).contains(&self.demand)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Fragment {
    /// Centre of a settled rock, metres. Half-width is the collision radius.
    pub p: [f32; 3],
    pub radius: f32,
    pub tilt: f32,
}

pub const PIECES: usize = 9;
pub const DEBRIS_HZ: u32 = 30;
pub const MAX_FALL_STEPS: usize = DEBRIS_HZ as usize * 5;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Failure {
    pub time: u64,
    pub lot: usize,
    pub bay: usize,
    pub level: u8,
    pub rubble: [Fragment; PIECES],
    #[serde(default)]
    pub fracture: Fracture,
}

impl Failure {
    fn fall(map: &District, time: u64, id: usize, k: usize, level: u8) -> Self {
        let rubble = std::array::from_fn(|j| Self::integrate(map, time, id, k, level, j, |_| {}));
        Self {
            time,
            lot: id,
            bay: k,
            level,
            rubble,
            fracture: Fracture::default(),
        }
    }
    /// Reconstruct the trajectory of one visible fragment without storing
    /// hundreds of samples per piece in checkpoints. Internal pieces can be
    /// trapped by party walls and have no outward flight.
    pub fn trajectory(&self, map: &District, j: usize) -> Vec<[f32; 3]> {
        let mut path = Vec::new();
        if j < PIECES && self.lot < map.lots.len() && self.bay < 4 && self.level > 0 {
            if self.fracture.origin > 0 {
                return self.replay(map, j);
            }
            let end = Self::integrate(map, self.time, self.lot, self.bay, self.level, j, |p| {
                path.push(p)
            });
            if path.is_empty() {
                path.push(end.p)
            }
        }
        path
    }
    fn integrate(
        map: &District,
        time: u64,
        id: usize,
        k: usize,
        level: u8,
        j: usize,
        mut sample_position: impl FnMut([f32; 3]),
    ) -> Fragment {
        let lot = &map.lots[id];
        let key = lot.key ^ time ^ ((k as u64 + 1) * 701);
        let particle = key ^ ((j as u64 + 1) * 139);
        let outside_x = k & 1 == lot.corner & 1;
        let outside_z = k & 2 == lot.corner & 2;
        let along_x = if outside_x != outside_z {
            outside_x
        } else {
            sample(particle) > 0.5
        };
        let [cx, cz] = lot.bay_center(k);
        let e = if along_x {
            [sign(k, 1), 0.]
        } else {
            [0., sign(k, 2)]
        };
        let side = (sample(particle ^ 1) - 0.5) * 6.;
        let dist = if along_x { lot.w * 0.5 } else { lot.d * 0.5 };
        let radius = 0.11 + sample(particle ^ 2).powi(2) * 0.53;
        let mut x = cx + e[0] * (dist + radius) + e[1] * side;
        let mut z = cz + e[1] * (dist + radius) + e[0] * side;
        let mut y = CURB_M + level as f32 * FLOOR_M;
        let mut vy = sample(particle ^ 3) * 1.55;
        let mut vx = 0.6 + sample(particle ^ 4) * 2.25;
        // Adjacent party walls block outward fragments. These pieces stay
        // on the exposed slab of the failed bay instead.
        if !(outside_x || outside_z) && map.sites[index(x, z)].surface == Surface::Roof {
            return Fragment {
                p: [
                    cx + side,
                    CURB_M + (level - 1) as f32 * FLOOR_M + radius * 0.6,
                    cz + vx - 1.2,
                ],
                tilt: sample(particle ^ 5) * 2. - 1.,
                radius,
            };
        }
        sample_position([x, y, z]);
        const DT: f32 = 1. / DEBRIS_HZ as f32;
        for _ in 0..MAX_FALL_STEPS {
            vy -= 9.81 * DT;
            let nx = x + vx * e[0] * DT;
            let nz = z + vx * e[1] * DT;
            let site = map.sites[index(nx, nz)];
            if site.surface == Surface::Roof && site.lot != Some(id) {
                vx *= -0.18;
            } else {
                x = nx;
                z = nz;
            }
            y += vy * DT;
            let plane = site.surface.height() + radius * 0.63;
            if y <= plane {
                y = plane;
                vy *= -0.18;
                vx *= 0.54;
                if vy < 0.75 {
                    sample_position([x, y, z]);
                    break;
                }
            }
            sample_position([x, y, z]);
        }
        Fragment {
            p: [x, y, z],
            radius,
            tilt: sample(particle ^ 6) * 2. - 1.,
        }
    }
}

pub fn buildings_step(
    map: &District,
    cells: &mut [Cell],
    buildings: &mut [[Bay; 4]],
    failures: &mut Vec<Failure>,
    met: Forcing,
    time: u64,
) {
    buildings_step_for(map, cells, buildings, failures, met, time, true);
}

pub(crate) fn buildings_step_for(
    map: &District,
    cells: &mut [Cell],
    buildings: &mut [[Bay; 4]],
    failures: &mut Vec<Failure>,
    met: Forcing,
    time: u64,
    modern: bool,
) {
    for (id, (lot, bays)) in map.lots.iter().zip(buildings.iter_mut()).enumerate() {
        let before = *bays;
        if modern {
            members::update(lot, bays, cells, met);
        }
        for (k, b) in bays.iter_mut().enumerate() {
            if b.levels == 0 {
                continue;
            }
            if !modern {
                legacy(lot, k, b, &before, cells, met);
            }
            if b.capacity < b.demand {
                let event = Failure::fall(map, time, id, k, b.levels);
                for f in event.rubble {
                    if f.p[1] > 1. {
                        continue;
                    }
                    let c = &mut cells[index(f.p[0], f.p[2])];
                    c.damage = unit(c.damage + 0.09 * f.radius);
                    c.clog = unit(c.clog + 0.33 * f.radius);
                    c.grass *= 0.86;
                }
                if modern {
                    b.weathering.drop_floor(lot, b.levels);
                }
                b.levels -= 1;
                b.ivy *= 0.58;
                let roof = &mut cells[lot.roof[k]];
                roof.damage = unit(roof.damage + 0.32);
                roof.seeds = unit(roof.seeds + 0.14);
                if b.levels == 0 {
                    for &cell in &map.chunks[lot.block] {
                        let [x, z] = crate::center(cell);
                        if map.sites[cell].lot == Some(id) && lot.bay(x, z) == k {
                            cells[cell].exposed = true;
                            cells[cell].damage = 1.;
                        }
                    }
                }
                failures.push(event);
            }
        }
    }
}

// Legacy timelines retain the exact monthly operation order, including
// reading damage from the preceding bay after a failure.
fn legacy(lot: &Lot, k: usize, b: &mut Bay, before: &[Bay; 4], cells: &[Cell], met: Forcing) {
    let foot = cells[lot.feet[k]];
    let roof = cells[lot.roof[k]];
    let material = sample(lot.key ^ 733);
    let key = lot.key ^ ((k as u64 + 1) * 43);
    let exposure = (0.62 + 0.72 * sample(key)) * (0.14 + 0.79 * material);
    let vine_access = 0.22 + 0.78 * sample(key ^ 714);
    let leak = roof.damage * (0.4 + 0.6 * roof.wet);
    b.damp = unit(
        0.65 * b.damp + 0.35 * (foot.wet * 0.48 + leak * 0.54 + b.ivy * 0.18 + met.rain * 0.002),
    );
    b.ivy = unit(
        b.ivy
            + (met.growing
                * vine_access
                * (0.24 * foot.scrub + 0.09 * foot.grass + 0.3 * b.ivy)
                * (1. - b.ivy)
                * (0.38 + b.damp)
                - 0.008 * b.ivy)
                / 12.,
    );
    let wet = b.damp;
    let marine = 0.5 + (lot.x + 120.) / 240.;
    let annual = exposure / 12.;
    b.corrosion = unit(b.corrosion + annual * (0.0007 + marine * wet * (0.006 + 0.016 * b.crack)));
    b.rot = unit(b.rot + annual * (0.0016 + 0.033 * wet * met.warmth + 0.004 * b.ivy));
    b.crack = unit(
        b.crack
            + annual
                * (0.0014
                    + 0.004 * foot.roots
                    + 0.019 * met.frost * wet
                    + 0.006 * b.corrosion
                    + 0.002 * b.ivy
                    + 0.004 * leak),
    );
    b.spall = unit(
        b.spall
            + annual
                * unit((0.58 * b.crack + 0.42 * b.corrosion - 0.22) * 1.7)
                * (0.008 + 0.014 * wet + 0.02 * met.frost),
    );

    // A high column with missing ties has a larger unbraced section.
    // Stronger neighbours can temporarily share a failing support's load.
    let mut exposed = 0.;
    let mut reserve = 0.;
    for n in [before[k ^ 1], before[k ^ 2]] {
        exposed += b.levels.saturating_sub(n.levels) as f32 / lot.floors as f32;
        if n.levels >= b.levels {
            reserve += (n.capacity - n.demand).max(0.);
        }
    }
    let wood = if matches!(lot.style, Style::Market | Style::Terrace) {
        0.28
    } else {
        0.15
    };
    b.capacity = unit(1. - 0.27 * b.crack - 0.33 * b.corrosion - 0.35 * b.spall - wood * b.rot);
    b.demand = 0.08
        + (0.4 + 0.11 * sample(key ^ 41)) * b.levels as f32 / lot.floors as f32
        + 0.077 * exposed
        + 0.025 * roof.tree
        + 0.027 * b.ivy
        + 0.017 * unit(roof.pool / 20.)
        + 0.00024 * met.wind.powi(2)
        - 0.065 * reserve;
}
