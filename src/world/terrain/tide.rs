//! Clip the instantaneous tidal surface to the solver's connected cells.
//! The open sea never extends underneath the inland ground. A raised water
//! level cannot appear in an isolated cellar simply because it is low.
use super::*;
use district::{District, MEAN_SEA_M, Snapshot, center};

/// Fade the shallow film through a two-centimetre interval around the
/// connected tidal front. Interpolate the same capped signed distances as
/// the polygon clipping pass to keep a flooded depression distinct from a
/// pond behind the intact sea wall.
pub(super) fn dry_fraction(state: &Snapshot, p: Vec2, stage: f32) -> f32 {
    let q = (p + vec2(HALF_X, HALF_Z)) / CELL_M;
    let k = (q.x as usize).min(W - 2);
    let j = (q.y as usize).min(H - 2);
    let a = q.x - k as f32;
    let b = q.y - j as f32;
    let edge = |i: usize| (state.land.bed[i].sill_m - stage).clamp(-0.17, 0.17);
    let row = |i| edge(i) * (1. - a) + edge(i + 1) * a;
    let id = j * W + k;
    ((row(id) * (1. - b) + row(id + W) * b) / 0.02).clamp(0., 1.)
}

/// Render a connected constant head at the actual stage, with planar UVs
/// shared by the exterior harbour. The marching squares saddle case keeps
/// diagonal wet corners separate, just like the four-neighbour spill graph.
pub(in crate::world) fn flood(m: &mut Canvas, state: &Snapshot, stage: f32) {
    if state.land.bed.is_empty()
        || !(state.climate.has_gauge() || state.climate == district::Climate::Exposed)
    {
        return;
    }
    let point = |i: usize| {
        let [x, z] = center(i);
        // Bound the distance field: buildings have a nominal 32 m sill.
        // Treating that as a linear slope places the shore far into a road.
        let signed = (stage - state.land.bed[i].sill_m).clamp(-0.17, 0.17);
        vec3(x, signed, z)
    };
    for j in 0..H - 1 {
        for i in 0..W - 1 {
            let k = j * W + i;
            let p = [k + W, k + W + 1, k + 1, k].map(point);
            let mask = p.map(|v| v.y >= 0.);
            if !mask.contains(&true) {
                continue;
            }
            if !mask.contains(&false) {
                face(m, stage, p);
                continue;
            }
            let cut = |a: Vec3, b: Vec3| a.lerp(b, a.y / (a.y - b.y));
            if mask[0] == mask[2] && mask[1] == mask[3] {
                for a in 0..4 {
                    if mask[a] {
                        let b = cut(p[a], p[(a + 1) % 4]);
                        let c = cut(p[a], p[(a + 3) % 4]);
                        face(m, stage, [p[a], b, c, c]);
                    }
                }
                continue;
            }
            let mut looped = [Vec3::ZERO; 5];
            let mut n = 0;
            for a in 0..4 {
                let b = (a + 1) % 4;
                if mask[a] {
                    looped[n] = p[a];
                    n += 1;
                }
                if mask[a] != mask[b] {
                    looped[n] = cut(p[a], p[b]);
                    n += 1;
                }
            }
            face(
                m,
                stage,
                [looped[0], looped[1], looped[2], looped[3.min(n - 1)]],
            );
            if n == 5 {
                face(m, stage, [looped[0], looped[3], looped[4], looped[4]]);
            }
        }
    }
}

fn face(m: &mut Canvas, stage: f32, p: [Vec3; 4]) {
    let positions = p.map(|v| v.with_y(stage));
    if (positions[1] - positions[0])
        .cross(positions[2] - positions[0])
        .length_squared()
        < 1e-12
        && (positions[2] - positions[0])
            .cross(positions[3] - positions[0])
            .length_squared()
            < 1e-12
    {
        return;
    }
    let uv = p.map(|v| v.xz() / 11.);
    // Match the colour at the open harbour exactly as the capstones
    // submerge. Distance from the sill is not water depth.
    let color = p.map(|v| {
        let deep = ((HALF_X - v.x) * 0.31).clamp(0., 1.);
        ink(0x496259).lerp(ink(0x2a4c4c), deep * (v.y * 4.7).clamp(0., 1.))
    });
    m.square(Water, positions, [Vec3::Y; 4], uv, color);
}

/// Worn granite at the harbour. East capstones use the same crest and
/// abrasion as the model. Other edges are closed boundaries.
pub(in crate::world) fn perimeter(m: &mut Canvas, map: &District, state: &Snapshot, wear: f32) {
    let tide = MEAN_SEA_M;
    let tint = ink(0x30535a);
    for sign in [-1., 1.] {
        // The eastern water sheet is a moving mesh in swell::harbour.
        if sign < 0. {
            m.ground(
                Water,
                vec3((625. + HALF_X) * 0.5 * sign, tide, 0.),
                625. - HALF_X,
                1250.,
                tint,
            );
        }
        m.ground(
            Water,
            vec3(0., tide, (625. + HALF_Z) * 0.5 * sign),
            HALF_X * 2.,
            625. - HALF_Z,
            tint,
        );
    }
    for (out, extent, count) in [
        (Vec3::X, HALF_X, H),
        (Vec3::NEG_X, HALF_X, H),
        (Vec3::Z, HALF_Z, W),
        (Vec3::NEG_Z, HALF_Z, W),
    ] {
        let across = Vec3::Y.cross(out);
        let len = (count - 1) as f32 * CELL_M;
        let corner = out * extent - across * (len * 0.5);
        for i in 0..count {
            let mid = i as f32 * CELL_M;
            let a = (mid - CELL_M * 0.5).max(0.);
            let b = (mid + CELL_M * 0.5).min(len);
            let p = corner + across * ((a + b) * 0.5);
            let k = district::index(p.x, p.z);
            let site = map.sites[k];
            let bed = state.land.bed[k];
            let dy = state.land.elevation(p.x, p.z);
            let loss = state.remains[k].loss_mm;
            let crest = if out == Vec3::X
                && (state.climate.has_gauge() || state.climate == district::Climate::Exposed)
            {
                bed.quay_m(site.key).max(dy - 0.11)
            } else {
                dy + (0.55 + 0.23 * district::sample(site.key)) * (1. - wear).powi(2)
            };
            let key = district::sample(site.key ^ 573);
            let top = ink(0xb6ad94).lerp(ink(0x626550), wear) * (0.84 + key * 0.23);
            let rock = ink(0x71695d).lerp(ink(0x37392e), bed.brine);
            let y = (crest - 0.18).max(dy - 0.02);
            let low = (dy - 5.).min(-6.);
            m.facing(p, out, |m| {
                m.block(
                    Ashlar,
                    vec3(0., (low + y) * 0.5, -0.23),
                    vec3(b - a, y - low, 0.62),
                    rock,
                );
                // Staining just above mean water. On deeply eroded faces the
                // visible stone stops below the waterline.
                let stain = (tide + 0.92 + 0.28 * key).min(y);
                if stain > low {
                    m.rect(
                        Spall,
                        vec3(0., (low + stain) * 0.5, 0.085),
                        Vec3::X * (b - a),
                        Vec3::Y * (stain - low),
                        rock * 0.45,
                    );
                }
                if crest > y + 0.005 {
                    let n = ((b - a) * 0.75) as usize;
                    for j in 0..n {
                        let pitch = (b - a) / n as f32;
                        let x = (j as f32 + 0.5) * pitch - (b - a) * 0.5;
                        m.block(
                            Stone,
                            vec3(x, (y + crest) * 0.5, -0.18),
                            vec3(pitch - 0.011, crest - y, 0.77),
                            top * (0.94 + 0.17 * district::sample(site.key ^ j as u64)),
                        );
                    }
                }
                let rust = ink(0x494740).lerp(ink(0x824125), loss.min(1.));
                if loss < 1.2 + 1.4 * key && crest > dy {
                    let foot = vec3(0., crest, -0.18);
                    m.tube(Metal, foot, foot + Vec3::Y * 0.68, 0.062, 0.044, 7, rust);
                    m.tube(
                        Metal,
                        foot + Vec3::Y * 0.61,
                        foot + Vec3::Y * 0.69,
                        0.083,
                        0.083,
                        8,
                        rust * 0.93,
                    );
                    if key < 0.34 {
                        m.block(
                            Metal,
                            foot + Vec3::Y * 0.022,
                            vec3(0.28, 0.047, 0.31),
                            rust * 0.6,
                        );
                    }
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::mesh::VertexAttributeValues;
    #[test]
    fn incoming_tide_fades_rainwater_only_over_connected_ground() {
        let mut s = Snapshot::fresh(&District::new(10));
        let i = district::index(8., -18.);
        s.land.bed[i].sill_m = 0.6;
        s.land.bed[i + 1].sill_m = 8.;
        let p = Vec2::from_array(center(i));
        assert_eq!(dry_fraction(&s, p, 0.45), 1.);
        assert!((dry_fraction(&s, p, 0.59) - 0.5).abs() < 0.0001);
        assert_eq!(dry_fraction(&s, p, 0.77), 0.);
        assert_eq!(dry_fraction(&s, p + Vec2::X * 4., 0.77), 1.);
    }
    #[test]
    fn a_submerged_but_unconnected_depression_is_dry_and_diagonals_stay_separate() {
        let mut s = Snapshot::fresh(&District::new(8));
        s.climate = district::Climate::Exposed;
        for b in &mut s.land.bed {
            b.sill_m = 0.9;
            b.rise_m = -1.;
        }
        let mut m = Canvas::default();
        flood(&mut m, &s, 0.5);
        assert!(m.bake().is_empty());
        let i = district::index(0., 0.);
        s.land.bed[i].sill_m = 0.1;
        s.land.bed[i + 1 + W].sill_m = 0.1;
        let mut m = Canvas::default();
        flood(&mut m, &s, 0.5);
        let result = m.bake();
        assert_eq!(result.len(), 1);
        let (kind, mesh) = &result[0];
        assert_eq!(*kind, Water);
        let Some(VertexAttributeValues::Float32x3(vertices)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!()
        };
        let [x, z] = center(i);
        assert_eq!(vertices.len(), 32);
        for quad in vertices.as_chunks::<4>().0 {
            assert!(quad.iter().all(|p| p[1] == 0.5));
            assert!(
                quad.iter()
                    .all(|p| (p[0] - x).abs() + (p[2] - z).abs() <= 2.001)
                    || quad
                        .iter()
                        .all(|p| (p[0] - x - 4.).abs() + (p[2] - z - 4.).abs() <= 2.001)
            );
        }
    }
}
