//! Interpolate ground drifts on the evolving street. The ground and
//! canopy water-equivalent stores remain in the simulation. Roof and
//! furniture caps have separate finite supports and an alpha perimeter.
use super::{
    Canvas, Finish, Scene, ink,
    mesh::Rng,
    streets::{Fixture, fixtures, supports_cap},
};
use bevy::{
    math::{vec2, vec3},
    prelude::*,
};
use district::{
    CELL_M, CURB_M, FLOOR_M, HALF_X, HALF_Z, Style, Surface, block_center, center, index, sign,
};

/// 40 cm samples. These subdivide a 4 m water balance, not ten more
/// independent water stores in each direction. Interpolate thickness
/// separately from the supply used to open gaps and tint the slush.
fn snowfield(m: &mut Canvas, s: Scene, water: &[district::Cell], id: usize) {
    use district::{H, W};
    const SIDE: usize = 11;
    let [x, z] = center(id);
    let site = s.map.sites[id];
    let mut patch = [(Vec3::ZERO, Vec3::Y, Vec3::ZERO, false); SIDE * SIDE];
    let pale = ink(0xfafcff);
    let slush = ink(0x8a8981);
    // Every owner samples the same lattice. Integer decimetres keep edges
    // bit identical, including at negative coordinates.
    let ground =
        |u: f32, v: f32| super::terrain::datum(s.map, s.state, u, v, site.surface.height());
    for (i, value) in patch.iter_mut().enumerate() {
        let u = (x * 10. + (i % SIDE) as f32 * 4. - 20.).clamp(-HALF_X * 10., HALF_X * 10.) * 0.1;
        let v = (z * 10. + (i / SIDE) as f32 * 4. - 20.).clamp(-HALF_Z * 10., HALF_Z * 10.) * 0.1;
        let q = vec2(u, v);
        let r = (q + vec2(HALF_X, HALF_Z)) / CELL_M;
        let col = (r.x as usize).min(W - 2);
        let row = (r.y as usize).min(H - 2);
        let k = col + W * row;
        let a = r.x - col as f32;
        let b = r.y - row as f32;
        let mut store = 0.;
        let mut thickness = 0.;
        let mut soil = 0.;
        let mut margin = 2.0_f32;
        for (j, f) in [
            (k, (1. - a) * (1. - b)),
            (k + 1, a * (1. - b)),
            (k + W, (1. - a) * b),
            (k + W + 1, a * b),
        ] {
            let c = water[j];
            if c.snow < 0.1 || (s.map.sites[j].lot.is_some() && !c.exposed) {
                // Distance to the nearest snow-free ownership square.
                // A single bare neighbour at a corner must also close the
                // mesh. Roof water cannot thicken a street deposit.
                let offset = (q - Vec2::from_array(center(j))).abs() - Vec2::splat(0.5 * CELL_M);
                margin = margin.min(offset.max(Vec2::ZERO).length());
            } else {
                store += c.snow * f;
                thickness += c.snow_depth_mm() * f;
            }
            soil += f * (c.pool * 0.021 + c.litter * 0.27).min(0.63);
        }
        let drift = super::headlands::noise(q * vec2(0.32, 0.73) + vec2(40., 31.)) * 0.52
            + super::headlands::noise(q * 1.16 + vec2(92., -14.)) * 0.31
            + super::headlands::noise(q * 3.17) * 0.17;
        // Late melt opens the high patches first. A shallow groove over
        // each rail can close completely once there is enough snow.
        let rail = if site.surface == Surface::Tramway {
            0.026 * (1. - ((u.abs() - 0.79) / 0.32).abs()).max(0.)
        } else {
            0.
        };
        let hollow = (1. - store / 33.).clamp(0., 1.) * (0.54 - drift) * 0.187;
        let depth = (thickness * 0.001 * (0.67 + 0.66 * drift) - hollow - rail).min(0.65);
        let edge = (margin * (0.68 + drift * 1.6) - 0.18).clamp(0., 1.);
        let taper = (store * 0.67).min(1.) * edge * edge * (3. - 2. * edge);
        let depth = (depth + 0.004) * taper - 0.034 * (1. - taper);
        let inner = (u.abs() < HALF_X - 0.02) && (v.abs() < HALF_Z - 0.02);
        let level = if inner { depth.max(-0.035) } else { -0.035 };
        let tint =
            pale.lerp(slush, soil * (1. - 0.72 * (store / 38.).min(1.))) * (0.87 + drift * 0.21);
        let lift = ground(u, v);
        let mut height = lift + level;
        // Close the vertical side of the drift against an intact kerb.
        let curb = !site.surface.road()
            && site.lot.is_none()
            && site.neighbors.iter().any(|&j| {
                let b = s.map.sites[j];
                let [x, z] = center(j);
                b.surface.road() && (u - x).abs() <= 2.001 && (v - z).abs() <= 2.001
            });
        if curb {
            height = height.min(lift - 0.013);
        }
        *value = (vec3(u, height, v), Vec3::Y, tint, level > 0. && !curb);
    }
    for i in 0..patch.len() {
        let (u, v) = (i % SIDE, i / SIDE);
        let a = patch[i - usize::from(u > 0)].0;
        let b = patch[i + usize::from(u + 1 < SIDE)].0;
        let c = patch[i - SIDE * usize::from(v > 0)].0;
        let d = patch[i + SIDE * usize::from(v + 1 < SIDE)].0;
        patch[i].1 = (d - c).cross(b - a).normalize_or(Vec3::Y);
    }
    m.snow_grid(&patch, SIDE);
}

/// Crop the mask to its physical support, keeping its original UVs. In
/// particular a field split at a track, ridge or curb keeps a continuous edge.
fn drift(m: &mut Canvas, field: Rect, support: Rect, y: f32, slope: f32, tint: Vec3) {
    let a = field.min.max(support.min);
    let b = field.max.min(support.max);
    if (b - a).min_element() < 0.01 {
        return;
    }
    let corners = [vec2(a.x, b.y), b, vec2(b.x, a.y), a];
    let p = corners.map(|v| vec3(v.x, y + slope * (v.y - support.center().y), v.y));
    let uv = corners.map(|v| (v - field.min) / field.size());
    let normal = uv.map(|t| vec3(0.38 * (t.x - 0.5), 1., 0.38 * (t.y - 0.5) - slope).normalize());
    let color = uv.map(|t| tint * (1.06 - 0.42 * (t - Vec2::splat(0.5)).length_squared()));
    m.square(Finish::Snow, p, normal, uv, color);
}

/// A four-metre sample may straddle two bays. Clip its drift to each
/// surviving slab separately, following the same eaves as architecture::roof.
fn rooftop(m: &mut Canvas, s: Scene, lot: usize, field: Rect, rise: f32, tint: Vec3) {
    let l = &s.map.lots[lot];
    for (k, bay) in s.state.buildings[lot].iter().enumerate() {
        if s.state.version >= district::STRATA && bay.levels == 0 {
            continue;
        }
        let support = Rect::from_center_size(l.bay_center(k).into(), vec2(l.w, l.d));
        let mut h = CURB_M + FLOOR_M * bay.levels as f32 + rise;
        if s.state.version >= district::STRATA && bay.levels > 0 {
            h += district::terrace_m(l.x) - bay.frame.settlement_m;
        }
        let mut slope = 0.;
        if bay.levels == l.floors
            && matches!(l.style, Style::Market | Style::Foundry | Style::Terrace)
        {
            slope = -sign(k, 2) * 2.36 / (l.d + 0.12);
            h += 2.66 - slope.abs() * l.d * 0.5;
        }
        drift(m, field, support, h, slope, tint);
    }
}

fn street_bounds(p: Vec2, block: Vec2, surface: Surface) -> Rect {
    let extent = vec2(HALF_X, HALF_Z);
    let mut support = Rect::from_corners(-extent, extent);
    if surface.road() {
        for i in 0..2 {
            if p[i] - block[i] > 24. {
                support.min[i] = block[i] + 24.08;
            } else if block[i] - p[i] > 24. {
                support.max[i] = block[i] - 24.08;
            }
        }
    } else {
        support = Rect::from_center_size(block, Vec2::splat(47.7));
    }
    // Tracks are centred at ±0.79 m. Keep the steel heads and a thin
    // dark reveal visible even under heavy accumulation.
    if p.x < 0. {
        support.max.x = support.max.x.min(-0.91);
    } else if p.x > 0. {
        support.min.x = support.min.x.max(0.91);
    }
    support
}

pub fn build(m: &mut Canvas, s: Scene, water: &[district::Cell]) {
    let start = m.mark();
    let block = Vec2::from_array(block_center(s.block));
    let mut snowy = false;
    for &i in &s.map.chunks[s.block] {
        let c = &water[i];
        if c.snow < 0.1 {
            continue;
        }
        snowy = true;
        let site = s.map.sites[i];
        if s.state.version >= district::STRATA && (site.lot.is_none() || c.exposed) {
            snowfield(m, s, water, i);
            continue;
        }
        let p = Vec2::from_array(center(i));
        let mut bounds = street_bounds(p, block, site.surface);
        // Keep powder on the ground side of storefronts, including the
        // recessed doors and entrance steps of the near mesh.
        if !site.surface.road() && site.lot.is_none() {
            for neighbor in site.neighbors {
                if s.map.sites[neighbor].lot.is_some() {
                    let delta = Vec2::from_array(center(neighbor)) - p;
                    for axis in 0..2 {
                        if delta[axis] > 0. {
                            bounds.max[axis] = p[axis] + CELL_M * 0.5 - 0.17;
                        } else if delta[axis] < 0. {
                            bounds.min[axis] = p[axis] - CELL_M * 0.5 + 0.17;
                        }
                    }
                }
            }
        }
        let mut rng = Rng(site.key ^ 0x5a07);
        // Partial melt leaves smaller islands. A deep pack joins the
        // neighbouring islands, with slush lingering at pool edges.
        let fill = (c.snow / 38.).min(1.).sqrt();
        let soil = (c.pool * 0.022 + c.litter * 0.27).min(0.55) * (1. - fill * 0.69);
        let tint = ink(0xf1f7ff).lerp(ink(0x918e86), soil) * rng.range(0.89, 1.03);
        let depth = if s.state.version >= district::STRATA {
            (c.snow_depth_mm() * 0.001).min(0.65)
        } else {
            (c.snow * 0.0012).min(0.041)
        };
        let count = if s.near() {
            3
        } else if s.far() {
            1
        } else {
            2
        };
        for j in 0..count {
            let (offset, size) = if j == 0 {
                (0.91, CELL_M * 2.28)
            } else {
                (1.98, CELL_M * 1.04)
            };
            let origin = p + vec2(rng.range(-offset, offset), rng.range(-offset, offset));
            let span = vec2(rng.range(0.83, 1.18), rng.range(0.82, 1.14)) * size * fill;
            let field = Rect::from_center_size(origin, span);
            let rise = 0.027 + depth * rng.range(0.59, 1.) + rng.range(0., 0.008);
            if let Some(lot) = site.lot {
                rooftop(m, s, lot, field, rise, tint);
                continue;
            }
            let h = site.surface.height() + rise;
            if site.surface == Surface::Tramway {
                for (lo, hi) in [(-4., -0.91), (-0.67, 0.67), (0.91, 4.)] {
                    let mut lane = bounds;
                    lane.min.x = lo;
                    lane.max.x = hi;
                    drift(m, field, lane, h, 0., tint);
                }
            } else {
                drift(m, field, bounds, h, 0., tint);
            }
        }
    }
    if snowy {
        m.follow(start, &s.state.land, 1.);
        furniture(m, s, water);
    }
}

fn furniture(m: &mut Canvas, s: Scene, water: &[district::Cell]) {
    for prop in fixtures(s.block, s.map.seed) {
        let i = index(prop.base.x, prop.base.z);
        let c = water[i];
        if c.snow < 0.1 || !supports_cap(&prop, s) {
            continue;
        }
        let key = s.map.sites[i].key;
        m.local(
            super::terrain::fitting(s, prop.base),
            Quat::from_rotation_y(prop.angle),
            |m| {
                let mut cap = |z: f32, y, w, d, slope| {
                    let bounds = Rect::from_center_size(vec2(0., z), vec2(w, d));
                    let fill = (c.snow / 17.).min(1.).sqrt();
                    let field =
                        Rect::from_center_size(bounds.center(), bounds.size() * (fill * 1.84));
                    let rise = 0.007 + (0.0007 / 3. * c.snow_depth_mm()).min(0.018);
                    drift(m, field, bounds, y + rise, slope, ink(0xe5eff9));
                };
                match prop.what {
                    Fixture::Tram => cap(0., 3.55, 1.94, 10.48, 0.),
                    Fixture::Car => {
                        let rear = if key % 5 == 1 { -1.37 } else { -0.95 };
                        let sag = fixtures::tyre_drop(fixtures::rubber_wear(s.state, i));
                        // The tapered A and C pillar returns shed snow.
                        cap(
                            (rear + 0.53) * 0.5,
                            1.52 - sag,
                            1.13,
                            (0.53 - rear) * 0.63,
                            0.,
                        );
                        cap(
                            1.5,
                            0.957 - c.metal * 0.009 - sag,
                            1.33,
                            0.59,
                            -0.052 / 0.62,
                        );
                    }
                    Fixture::Shelter if !s.far() => cap(0., 2.735, 5., 1.8, 0.),
                    Fixture::Bench if !s.far() && c.metal <= 0.55 => {
                        cap(0.04, 0.52, 2.11, 0.56, 0.)
                    }
                    _ => {}
                }
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Detail;
    use bevy::mesh::VertexAttributeValues;
    use district::{DEFAULT_SEED, Timeline, block_at};

    #[test]
    fn snow_caps_need_surviving_roofs_even_before_the_chassis_disappears() {
        let mut t = Timeline::new(DEFAULT_SEED);
        let block = block_at(0., 0.);
        let caps = |t: &Timeline, detail| {
            let mut canvas = Canvas::default();
            furniture(
                &mut canvas,
                Scene {
                    block,
                    detail,
                    map: &t.map,
                    state: &t.now,
                },
                &t.now.cells,
            );
            canvas.bake()
        };
        for prop in fixtures(block, DEFAULT_SEED) {
            t.now.cells[index(prop.base.x, prop.base.z)].snow = 25.;
        }
        let levels = [Detail::Near, Detail::Middle, Detail::Far];
        for detail in levels {
            assert!(!caps(&t, detail).is_empty());
        }
        for prop in fixtures(block, DEFAULT_SEED) {
            t.now.remains[index(prop.base.x, prop.base.z)].loss_mm = 2.55;
        }
        for detail in levels {
            assert!(caps(&t, detail).is_empty());
        }
    }

    #[test]
    fn projected_snow_can_accumulate_and_thaw_before_the_next_checkpoint() {
        let mut t = Timeline::new(DEFAULT_SEED);
        let i = index(0., 0.);
        let block = block_at(0., 0.);
        let surface = |t: &Timeline, water: &[district::Cell]| {
            let mut m = Canvas::default();
            build(
                &mut m,
                Scene {
                    map: &t.map,
                    state: &t.now,
                    block,
                    detail: Detail::Near,
                },
                water,
            );
            m.bake()
        };
        let mut water = t.now.cells.clone();
        water[i].snow = 27.;
        assert!(!surface(&t, &water).is_empty());
        t.now.cells[i].snow = 37.;
        water[i].snow = 0.;
        assert!(surface(&t, &water).is_empty());
        assert_eq!(t.now.cells[i].snow, 37.);
    }

    #[test]
    fn ground_snow_tapers_at_thaw_and_submerges_the_rails_during_a_heavy_fall() {
        let mut timeline = Timeline::new(DEFAULT_SEED);
        let block = block_at(0., 0.);
        let deposits = |t: &Timeline, detail| {
            let mut m = Canvas::default();
            build(
                &mut m,
                Scene {
                    block,
                    detail,
                    map: &t.map,
                    state: &t.now,
                },
                &t.now.cells,
            );
            m.bake()
        };
        assert!(deposits(&timeline, Detail::Near).is_empty());
        let i = index(0., 0.);
        let [x, z] = center(i);
        timeline.now.cells[i].snow = 55.;
        for detail in [Detail::Near, Detail::Middle, Detail::Far] {
            let parts = deposits(&timeline, detail);
            assert_eq!(parts.len(), 1);
            let (kind, mesh) = &parts[0];
            assert_eq!(*kind, Finish::Powder);
            assert!(mesh.count_vertices() <= 121);
            let Some(VertexAttributeValues::Float32x3(vertices)) =
                mesh.attribute(Mesh::ATTRIBUTE_POSITION)
            else {
                panic!("expected positions");
            };
            assert!(vertices.iter().all(|p| (-0.036..0.229).contains(&p[1])));
            assert!(vertices.iter().any(|p| p[1] < 0.001));
            assert!(
                vertices
                    .iter()
                    .filter(|p| (p[0] - x).abs().max((p[2] - z).abs()) > 1.99)
                    .all(|p| p[1] < 0.)
            );
            let centre = vertices.iter().find(|p| p[0] == x && p[2] == z).unwrap();
            assert!((0.11..0.225).contains(&centre[1]));
            assert!(
                vertices
                    .iter()
                    .any(|v| ((v[0] - x).abs() - 0.8).abs() < 0.01
                        && (v[2] - z).abs() < 0.1
                        && v[1] > 0.03)
            );
        }
        timeline.now.cells[i].snow = 0.;
        assert!(deposits(&timeline, Detail::Far).is_empty());
    }
}
