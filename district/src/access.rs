//! Annual direct sunlight on the four-metre building height field.
//! Only the simulation worker owns this derived cache. The district shared
//! with render jobs and the saved/checkpointed state stay immutable.
use crate::{
    Bay, CELL_M, CELLS, District, FLOOR_M, H, Site, Snapshot, W, center, declination,
    solar_direction,
};

use std::sync::LazyLock;

const REACH_M: f32 = 56.;
const DIFFUSE: f32 = 0.30;

struct Sample {
    dx: i32,
    dz: i32,
    rise: f32,
}

impl Sample {
    /// Positive sign walks from a receiver towards a possible obstruction.
    /// Negative sign finds receivers affected by a changed obstruction.
    fn at(&self, origin: usize, sign: i32) -> Option<usize> {
        let x = (origin % W) as i32 + sign * self.dx;
        let z = (origin / W) as i32 + sign * self.dz;
        if (0..W as i32).contains(&x) && (0..H as i32).contains(&z) {
            Some(z as usize * W + x as usize)
        } else {
            None
        }
    }
}

struct Ray {
    weight: f32,
    path: Vec<Sample>,
}

impl Ray {
    /// Grid traversal from a cell centre. Test the sun ray's height where
    /// it first enters each other cell, including narrow oblique crossings.
    fn new([x, y, z]: [f32; 3], weight: f32) -> Self {
        let step_x = CELL_M / x.abs();
        let step_z = CELL_M / z.abs();
        let mut next_x = step_x * 0.5;
        let mut next_z = step_z * 0.5;
        let mut dx = 0;
        let mut dz = 0;
        let mut path = Vec::new();
        let limit = REACH_M / (x * x + z * z).sqrt();
        loop {
            // An axis-parallel ray has an infinite step on its other axis.
            let distance = next_x.min(next_z);
            if !distance.is_finite() || distance > limit {
                break;
            }
            if next_x == distance {
                dx += x.signum() as i32;
                next_x += step_x;
            }
            if next_z == distance {
                dz += z.signum() as i32;
                next_z += step_z;
            }
            path.push(Sample {
                dx,
                dz,
                rise: y * distance,
            });
        }
        Self { weight, path }
    }

    fn clear(&self, i: usize, origin: f32, height: &impl Fn(usize) -> f32) -> bool {
        for sample in &self.path {
            let Some(j) = sample.at(i, 1) else { break };
            if height(j) > origin + sample.rise {
                return false;
            }
        }
        true
    }
}

struct SunPath {
    rays: Vec<Ray>,
    total: f32,
}

static SUN_PATH: LazyLock<SunPath> = LazyLock::new(|| {
    let mut rays = Vec::new();
    // The two equinoxes share a declination. Horizontal surfaces receive
    // less energy at low solar elevations, proportional to the up vector.
    for (day, count) in [(80., 2.), (170., 1.), (350., 1.)] {
        for hour in (6..=18).step_by(2) {
            let sun = solar_direction(hour as f32, declination(day));
            if sun[1] > 0.01 {
                rays.push(Ray::new(sun, count * sun[1]));
            }
        }
    }
    let total = rays.iter().map(|r| r.weight).sum();
    SunPath { rays, total }
});

fn exposure(i: usize, height: impl Fn(usize) -> f32) -> f32 {
    let path = &*SUN_PATH;
    let origin = height(i);
    let direct: f32 = path
        .rays
        .iter()
        .filter(|r| r.clear(i, origin, &height))
        .map(|r| r.weight)
        .sum();
    DIFFUSE + (1. - DIFFUSE) * (direct / path.total)
}

fn height(map: &District, bays: &[[Bay; 4]], i: usize) -> f32 {
    let site = &map.sites[i];
    let levels = site.lot.map_or(0, |lot| {
        let [x, z] = center(i);
        bays[lot][map.lots[lot].bay(x, z)].levels
    });
    site.surface.height() + FLOOR_M * levels as f32
}

/// Light access before local tree shade. Evaluate just this site's rays
/// against the displayed snapshot, independent of the worker's current seek.
pub fn site_light(map: &District, state: &Snapshot, index: usize) -> f32 {
    if state.version < 3 {
        map.sites[index].light
    } else {
        exposure(index, |i| height(map, &state.buildings, i))
    }
}

pub(crate) struct Access {
    // Copy site attributes once, allowing both water and ecology to reuse
    // the same tight loops as legacy saves without mutating the base map.
    pub sites: Vec<Site>,
    heights: Vec<f32>,
}

impl Access {
    pub fn new(map: &District, bays: &[[Bay; 4]]) -> Self {
        let mut cache = Self {
            sites: map.sites.clone(),
            heights: vec![0.; CELLS],
        };
        cache.refresh(map, bays, true);
        cache
    }

    pub fn refresh(&mut self, map: &District, bays: &[[Bay; 4]], full: bool) {
        let mut dirty = [full; CELLS];
        for i in 0..CELLS {
            let old = self.heights[i];
            let new = height(map, bays, i);
            if !full && new != old {
                dirty[i] = true;
                for ray in &SUN_PATH.rays {
                    for sample in &ray.path {
                        if sample.rise >= old.max(new) {
                            break;
                        }
                        let Some(j) = sample.at(i, -1) else { break };
                        // Only a ray that changed from clear to blocked (or
                        // back) needs a new test. A receiver whose own height
                        // changed is unconditionally invalidated above.
                        let threshold = self.heights[j] + sample.rise;
                        if (old > threshold) != (new > threshold) {
                            dirty[j] = true;
                        }
                    }
                }
            }
            self.heights[i] = new;
        }
        // See all changes in this month together. Recompute in a fixed ray
        // order to make incremental updates bit-identical to a cold rebuild.
        for (i, site) in self.sites.iter_mut().enumerate() {
            if dirty[i] {
                site.light = exposure(i, |j| self.heights[j]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DEFAULT_SEED;

    #[test]
    fn falling_bay_opens_light_and_matches_a_cold_rebuild() {
        let map = District::new(DEFAULT_SEED);
        let mut state = Snapshot::fresh(&map);
        let mut cache = Access::new(&map, &state.buildings);
        let before: Vec<_> = cache.sites.iter().map(|s| s.light).collect();
        // Remove a single bay beside the open tram corridor.
        let id = map
            .lots
            .iter()
            .position(|l| (l.block, l.corner) == (9, 3))
            .unwrap();
        state.buildings[id][3].levels = 0;
        cache.refresh(&map, &state.buildings, false);
        let cold = Access::new(&map, &state.buildings);
        let mut opened = 0;
        for (i, s) in cache.sites.iter().enumerate() {
            assert_eq!(s.light, cold.sites[i].light);
            assert_eq!(s.light, site_light(&map, &state, i));
            assert!((DIFFUSE..=1.).contains(&s.light));
            if s.lot.is_none() {
                assert!(s.light >= before[i]);
                opened += usize::from(s.light > before[i]);
            }
        }
        assert!(opened > 0);
        state.version = 2;
        for i in 0..CELLS {
            assert_eq!(site_light(&map, &state, i), map.sites[i].light);
        }
    }
}
