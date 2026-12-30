//! Display the half-metre hypsometry on the continuous street.
//! The volume comes from the four-metre catchment. Solve for a horizontal
//! free surface again after adding the actual slope under the 64 samples.
//! This redistributes only the visual footprint inside that catchment.
use super::*;
use district::{Basin, Cell, TILES as N, center, index};

const COUNT: usize = N * N;
const STEP: f32 = CELL_M / N as f32;
const WIDTH: usize = 15 * N;
const STRIDE: usize = WIDTH + 2;

#[derive(Clone, Copy, Default)]
struct Sample {
    mm: f32,
    head: f32,
    mud: f32,
}

/// Find a common level above a set of beds without inventing water.
/// Input and result in metres, summed depths in metres over equal areas.
fn fill(bed: [f32; COUNT], depth_mm: f32) -> f32 {
    let mut sorted = bed;
    sorted.sort_unstable_by(f32::total_cmp);
    let mut h = sorted[0] as f64;
    let mut volume = f64::from(depth_mm) * COUNT as f64 * 0.001;
    for (n, &next) in sorted.iter().enumerate().skip(1) {
        let take = (f64::from(next) - h) * n as f64;
        if take >= volume {
            return (h + volume / n as f64) as f32;
        }
        volume -= take;
        h = f64::from(next);
    }
    (h + volume / COUNT as f64) as f32
}

fn section(s: Scene, i: usize, c: &Cell) -> [Sample; COUNT] {
    let site = &s.map.sites[i];
    let rem = &s.state.remains[i];
    let [x, z] = center(i);
    let hydraulic = Basin::new(i, site).depths(c, rem);
    let mud = (0.54 * c.litter + 0.004 * rem.cover_mm + 0.28 * s.state.land.bed[i].brine).min(1.);
    let floor = site.surface.height();
    let ground: [f32; COUNT] = std::array::from_fn(|n| {
        let offset = |j: usize| (j as f32 + 0.5) * STEP - CELL_M * 0.5;
        let x = x + offset(n % N);
        let z = z + offset(n / N);
        s.state.land.elevation(x, z) + super::datum(s.map, s.state, x, z, floor)
    });
    // depths() includes an arbitrary stage. Remove that offset so
    // pavement microrelief has zero mean relative to visible grade.
    // The free surface is horizontal even above a deep drain sump.
    let mean = hydraulic.iter().sum::<f32>() / COUNT as f32;
    let bed = std::array::from_fn(|j| ground[j] - (hydraulic[j] - mean) * 0.001);
    let stage = fill(bed, c.pool);
    std::array::from_fn(|j| {
        let mm = (stage - bed[j]) * 1000.;
        Sample {
            mm,
            head: stage,
            mud,
        }
    })
}

pub(in crate::world) fn build(m: &mut Canvas, cells: &[Cell], s: Scene, when: u64) {
    let coast = s.state.climate;
    let stage = if coast.has_gauge() || coast == district::Climate::Exposed {
        coast.sea_level_m(when)
    } else {
        f32::NEG_INFINITY
    };
    let [cx, cz] = district::block_center(s.block);
    let origin = vec2(cx - 30., cz - 30.);
    // Snap once in world coordinates. The outer sample on every side
    // belongs to a neighbour. Equal halo inputs mean equal seam vertices.
    let mut grid = Vec::new();
    for row in 0..=15 {
        for col in 0..=15 {
            let x = origin.x + CELL_M * col as f32;
            let z = origin.y + CELL_M * row as f32;
            let i = index(x, z);
            let c = &cells[i];
            if c.pool < 0.06 || (s.map.sites[i].lot.is_some() && !c.exposed) {
                continue;
            }
            if grid.is_empty() {
                grid.resize(STRIDE * STRIDE, Sample::default());
            }
            let sample = section(s, i, c);
            for j in 0..N {
                let y = (row * N + j + 1).wrapping_sub(N / 2);
                if y >= STRIDE {
                    continue;
                }
                for k in 0..N {
                    let u = (col * N + k + 1).wrapping_sub(N / 2);
                    if u < STRIDE {
                        grid[y * STRIDE + u] = sample[j * N + k];
                    }
                }
            }
        }
    }
    if grid.is_empty() {
        return;
    }
    let mut vertices = Vec::with_capacity((WIDTH + 1) * (WIDTH + 1));
    for row in 0..=WIDTH {
        for col in 0..=WIDTH {
            let i = row * STRIDE + col;
            let p = origin + vec2(col as f32, row as f32) * STEP;
            let mut head = 0.;
            let mut mud = 0.;
            let mut wet = 0.;
            let mut opacity = 0.;
            for sample in [grid[i], grid[i + 1], grid[i + STRIDE], grid[i + STRIDE + 1]] {
                if sample.mm > 0. {
                    let fraction = sample.mm / (sample.mm + 2.7);
                    head += sample.head * fraction;
                    mud += sample.mud * fraction;
                    wet += fraction;
                    opacity += 0.24 * fraction;
                }
            }
            let floor = super::datum(
                s.map,
                s.state,
                p.x,
                p.y,
                s.map.sites[index(p.x, p.y)].surface.height(),
            ) + s.state.land.elevation(p.x, p.y);
            let plane = if wet > 0. {
                let level = head / wet;
                // Fade across a shallow lip. A submerged neighbouring
                // half-tile cannot pull a reflective sheet up a dry kerb.
                let lip = ((floor - level - 0.003) / 0.022).clamp(0., 1.);
                opacity *= 1. - lip * lip * (3. - 2. * lip);
                level.max(floor)
            } else {
                floor
            };
            let haze = ink(0x53666a).lerp(ink(0x4c3d2a), mud / wet.max(1e-6));
            // Where the sea has an open path, one free surface replaces
            // the rain film. Retain the pool volume in the simulation. It
            // becomes visible again when the harbour drops below the sill.
            if stage.is_finite() && wet > 0. {
                let exposure = super::tide::dry_fraction(s.state, p, stage);
                opacity *= exposure;
            }
            let y = plane + 0.011;
            vertices.push((vec3(p.x, y, p.y), haze, opacity));
        }
    }
    m.wet_grid(&vertices, WIDTH + 1);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn horizontal_fill_moves_water_downslope_and_conserves_the_store() {
        for seed in 0..50 {
            let bed = std::array::from_fn(|i| district::sample(971 * seed + i as u64) * 1.5 - 0.5);
            for depth in [0.01, 0.2, 1.9, 27., 110.] {
                let h = fill(bed, depth);
                let found = bed
                    .iter()
                    .map(|&b| f64::from((h - b).max(0.)) * 1000.)
                    .sum::<f64>()
                    / COUNT as f64;
                assert!((found - f64::from(depth)).abs() < 0.00005);
            }
        }
        let bed = std::array::from_fn(|i| i as f32 * 0.01);
        let h = fill(bed, 3.);
        assert!(h > bed[0] && h < bed[7]);
    }
    #[test]
    fn a_sloping_damaged_basin_has_one_free_surface_and_the_original_volume() {
        let mut t = district::Timeline::new(1979);
        let id = index(0., 0.);
        t.now.cells[id].pool = 12.;
        t.now.cells[id].damage = 0.86;
        t.now.cells[id].roots = 0.72;
        t.now.land.bed[id + 1].rise_m = 0.14;
        let s = Scene {
            block: district::block_at(0., 0.),
            detail: crate::world::Detail::Near,
            map: &t.map,
            state: &t.now,
        };
        let levels = section(s, id, &t.now.cells[id]);
        let volume = levels.iter().map(|v| v.mm.max(0.)).sum::<f32>() / COUNT as f32;
        assert!((volume - 12.).abs() < 0.0002);
        assert!(levels.iter().any(|v| v.mm < 0.));
        assert!(levels.iter().all(|v| v.head == levels[0].head));
    }

    #[test]
    fn adjacent_blocks_share_the_same_wet_edge() {
        use bevy::mesh::VertexAttributeValues;
        let mut t = district::Timeline::new(1979);
        let id = index(0., 0.);
        t.now.cells[id].pool = 8.;
        t.now.land.bed[id].rise_m = 0.012;
        let seam = |x| {
            let scene = Scene {
                block: district::block_at(x, 0.),
                detail: crate::world::Detail::Near,
                map: &t.map,
                state: &t.now,
            };
            let mut m = Canvas::default();
            build(&mut m, &t.now.cells, scene, t.now.seconds);
            let parts = m.bake();
            let mesh = &parts[0].1;
            let Some(VertexAttributeValues::Float32x3(v)) =
                mesh.attribute(Mesh::ATTRIBUTE_POSITION)
            else {
                panic!()
            };
            let Some(VertexAttributeValues::Float32x4(c)) = mesh.attribute(Mesh::ATTRIBUTE_COLOR)
            else {
                panic!()
            };
            let mut result = v
                .iter()
                .zip(c)
                .filter_map(|(p, c)| (p[0] == 0. && c[3] > 0.).then_some((*p, *c)))
                .collect::<Vec<_>>();
            result.sort_by(|a, b| a.0[2].total_cmp(&b.0[2]));
            result
        };
        let a = seam(-1.);
        assert!(a.len() > 3);
        assert_eq!(a, seam(1.));
    }
}
