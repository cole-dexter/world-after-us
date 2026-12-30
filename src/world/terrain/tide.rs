//! Clip the instantaneous tidal surface to the solver's connected cells.
//! The open sea never extends underneath the inland ground. A raised water
//! level cannot appear in an isolated cellar simply because it is low.
use super::*;
use district::{District, MEAN_SEA_M, Snapshot, center};

/// Signed distance to hydraulic access, in metres above the local
/// spill threshold. These are not water depths. Cap the distance so a
/// 32 m exclusion sill does not pull the front far into an open road.
struct Front {
    h: [f32; 4], // north west, north east, south west, south east
    split: Option<bool>,
    axis: Vec2,
    binding: f32,
    salt: f32,
}

impl Front {
    fn new(state: &Snapshot, k: usize, stage: f32) -> Self {
        let ids = [k, k + 1, k + W, k + W + 1];
        let h = ids.map(|i| (stage - state.land.bed[i].sill_m).clamp(-0.17, 0.17));
        let [a, b, c, d] = h.map(|x| x >= 0.);
        let mut f = Self {
            h,
            split: None,
            axis: Vec2::ZERO,
            binding: 0.,
            salt: 0.,
        };
        if a == d && b == c {
            if a != b {
                // Triangulate a saddle through the *dry* pair. Bilinear
                // sampling would incorrectly join deep opposing corners.
                f.split = Some(!a);
            }
            return f;
        }
        if a == d || b == c {
            // One isolated corner. Clip it against the opposite pair.
            f.split = Some(a == d);
        }
        // Develop fine relief only along a mixed, mobile bank. Use one
        // axis across the shore, so every row still crosses it at most
        // once. An intact quay keeps the original straight edges.
        let mut grade: f32 = 0.;
        for (i, j, axis) in [
            (0, 1, Vec2::X),
            (2, 3, Vec2::X),
            (0, 2, Vec2::Y),
            (1, 3, Vec2::Y),
        ] {
            let dh = h[j] - h[i];
            if (h[i] >= 0.) != (h[j] >= 0.) && dh.abs() > grade {
                f.axis = axis * dh.signum();
                grade = dh.abs();
            }
        }
        for i in ids {
            let bed = &state.land.bed[i];
            let r = &state.remains[i];
            let worn = r
                .breakup
                .max(bed.brine)
                .max(r.cover_mm / 110.)
                .max(bed.thickness() / 0.10);
            f.binding += ((worn - 0.52) / 0.48).clamp(0., 1.) * 0.25;
            f.salt += bed.brine * 0.25;
        }
        f
    }

    fn signed(&self, p: Vec2, uv: Vec2) -> f32 {
        let mut q = uv;
        if self.binding > 0. {
            // Use the terrain's mineral furrows. Shift the sample by less
            // than half one fine step, tapering to zero at shared edges.
            // This preserves sample order and the exact sill at each site.
            let reach = 16. * uv.x * uv.y * (1. - uv.x) * (1. - uv.y);
            let relief = super::furrows(p, uv, self.binding, self.salt);
            let limit = 0.46 / district::TILES as f32;
            q -= self.axis * (reach * (relief * 2.7).clamp(-limit, limit));
        }
        let [a, b, c, d] = self.h;
        if let Some(flip) = self.split {
            let (x, [a, b, c, d]) = if flip {
                (1. - q.x, [b, a, d, c])
            } else {
                (q.x, self.h)
            };
            if x + q.y <= 1. {
                return a * (1. - x - q.y) + b * x + c * q.y;
            }
            return d * (x + q.y - 1.) + b * (1. - q.y) + c * (1. - x);
        }
        (a * (1. - q.x) + b * q.x) * (1. - q.y) + (c * (1. - q.x) + d * q.x) * q.y
    }
}

/// Fade the shallow film over the last two centimetres of freeboard,
/// through the same field that clips the sea at half-metre vertices.
pub(super) fn dry_fraction(state: &Snapshot, p: Vec2, stage: f32) -> f32 {
    let q = (p + vec2(HALF_X, HALF_Z)) / CELL_M;
    let i = (q.x as usize).min(W - 2);
    let j = (q.y as usize).min(H - 2);
    let uv = q - vec2(i as f32, j as f32);
    (-Front::new(state, j * W + i, stage).signed(p, uv) / 0.02).clamp(0., 1.)
}

/// Render a connected constant head at the actual stage. The four-metre
/// graph still owns access. Only the visual shoreline needs refinement.
pub(in crate::world) fn flood(m: &mut Canvas, state: &Snapshot, stage: f32) {
    if state.land.bed.is_empty()
        || !(state.climate.has_gauge() || state.climate == district::Climate::Exposed)
    {
        return;
    }
    const N: usize = district::TILES;
    for j in 0..H - 1 {
        for i in 0..W - 1 {
            let k = j * W + i;
            let f = Front::new(state, k, stage);
            if f.h.iter().all(|h| *h < 0.) {
                continue;
            }
            let origin = Vec2::from_array(center(k));
            let [a, b, c, d] = f.h;
            let curved = f.axis != Vec2::ZERO && f.split.is_none() && (a - b - c + d).abs() > 0.001;
            if f.binding == 0. && !curved {
                let [x, z] = origin.to_array();
                clip(
                    m,
                    stage,
                    [
                        vec3(x, c, z + CELL_M),
                        vec3(x + CELL_M, d, z + CELL_M),
                        vec3(x + CELL_M, b, z),
                        vec3(x, a, z),
                    ],
                );
                continue;
            }
            let row = |v: usize| -> [Vec3; N + 1] {
                std::array::from_fn(|u| {
                    let uv = vec2(u as f32, v as f32) / N as f32;
                    let p = origin + uv * CELL_M;
                    vec3(p.x, f.signed(p, uv), p.y)
                })
            };
            let mut prev = row(0);
            for z in 1..=N {
                let next = row(z);
                for x in 0..N {
                    clip(m, stage, [next[x], next[x + 1], prev[x + 1], prev[x]]);
                }
                prev = next;
            }
        }
    }
}

fn clip(m: &mut Canvas, stage: f32, p: [Vec3; 4]) {
    let mask = p.map(|v| v.y >= 0.);
    if !mask.contains(&true) {
        return;
    }
    if !mask.contains(&false) {
        face(m, stage, p);
        return;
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
        return;
    }
    let mut looped = [Vec3::ZERO; 5];
    let mut n = 0;
    for a in 0..4 {
        let b = (a + 1) % 4;
        if mask[a] {
            looped[n] = p[a];
            n += 1;
        }
        // An edge meeting a gauge-exact corner already has that
        // vertex. Duplicating it would give the quad a zero tangent.
        if mask[a] != mask[b] && p[a].y != 0. && p[b].y != 0. {
            looped[n] = cut(p[a], p[b]);
            n += 1;
        }
    }
    if n < 3 {
        return;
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

/// Long-lived wetting marks on the sea-facing masonry. The band stays
/// attached to the wall as the tide moves. Exposure and salt shift its
/// upper margin, erosion clips it to the surviving face.
fn splash_line(m: &mut Canvas, width: f32, low: f32, top: f32, key: u64, brine: f32) {
    let sample = |n: u64| district::sample(key ^ n);
    let line = |j: u64| {
        let x = width * (j as f32 / 8. - 0.5);
        let high = MEAN_SEA_M + 0.79 + 0.43 * sample(8 + j) + 0.41 * brine;
        let mid = MEAN_SEA_M + 0.38 + 0.22 * sample(26 + j);
        [low, mid.min(top), high.min(top)].map(|y| vec3(x, y, 0.087))
    };
    let dark = ink(0x262924);
    let algae = ink(0x3c432e).lerp(ink(0x303225), brine);
    let dry = ink(0x6c614d);
    for j in 0..8 {
        let a = line(j);
        let b = line(j + 1);
        let tint = 0.77 + 0.36 * sample(j);
        m.gradient(
            Spall,
            [a[0], b[0], b[1], a[1]],
            [dark, dark, algae * tint, algae],
        );
        if a[2] != a[1] && b[2] != b[1] {
            m.gradient(
                Spall,
                [a[1], b[1], b[2], a[2]],
                [algae, algae * tint, dry * tint, dry],
            );
        } else if a[2] != a[1] {
            m.tri(Spall, a[1], b[1], a[2], algae);
        } else if b[2] != b[1] {
            m.tri(Spall, a[1], b[1], b[2], algae * tint);
        }
    }
    // Tight clumps of shells, large enough to break up the grazing
    // silhouette, with recessed mouths. Do not grow above a lost cap.
    let x = width * 0.68 * (sample(47) - 0.5);
    let y = MEAN_SEA_M + 0.17 + 0.62 * sample(49);
    for i in 0..5 {
        let radius = 0.018 + 0.029 * sample(55 + i);
        let center = vec3(
            x + (sample(65 + i) - 0.5) * 0.41,
            y + 0.29 * (sample(75 + i) - 0.5),
            0.086,
        );
        if center.y + radius > top || center.y - radius < low {
            continue;
        }
        let shell = ink(0xa69676) * (0.59 + 0.54 * sample(85 + i));
        let ring = |k: u64| {
            let v = Vec2::from_angle((k % 5) as f32 * std::f32::consts::TAU / 5.);
            [
                center + v.extend(0.) * radius,
                center + (v * 0.41).extend(0.71) * radius,
            ]
        };
        for k in 0..5 {
            let [a, b] = ring(k);
            let [c, d] = ring(k + 1);
            m.quad(Stone, [a, c, d, b], shell);
            m.tri(Stone, center, b, d, dark);
        }
    }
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
                if out == Vec3::X {
                    splash_line(m, b - a, low, y, site.key, bed.brine);
                } else if stain > low {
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
                    if out == Vec3::X {
                        // A bolted foot sits over an uneven rust halo on
                        // the coping. Both disappear with the post.
                        let stain = ink(0x574133).lerp(ink(0x813c21), loss.min(1.));
                        m.patch(
                            Stone,
                            foot + Vec3::Y * 0.0016,
                            vec2(0.21, 0.18) * (1. + 0.37 * loss.min(1.)),
                            11,
                            site.key,
                            stain,
                        );
                        m.block(
                            Metal,
                            foot + Vec3::Y * 0.019,
                            vec3(0.29, 0.04, 0.25),
                            rust * 0.72,
                        );
                        for x in [-0.102, 0.102] {
                            for z in [-0.088, 0.088] {
                                let bolt = foot + vec3(x, 0.049, z);
                                m.block(Metal, bolt, vec3(0.032, 0.021, 0.032), rust * 1.31);
                            }
                        }
                    } else if key < 0.34 {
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
    fn a_gauge_exact_corner_only_appears_once_on_the_clipped_edge() {
        let mut m = Canvas::default();
        clip(
            &mut m,
            0.,
            [
                vec3(0., 0., 1.),
                vec3(1., -0.1, 1.),
                vec3(1., -0.1, 0.),
                vec3(0., 0.1, 0.),
            ],
        );
        let parts = m.bake();
        let mesh = &parts[0].1;
        let Some(VertexAttributeValues::Float32x4(tangents)) =
            mesh.attribute(Mesh::ATTRIBUTE_TANGENT)
        else {
            panic!()
        };
        assert_eq!(tangents.len(), 4);
        for t in tangents {
            assert!(vec3(t[0], t[1], t[2]).is_normalized());
        }
    }

    #[test]
    fn shell_clumps_stay_below_the_local_crest_and_disappear_with_the_wall() {
        for top in [MEAN_SEA_M - 0.12, MEAN_SEA_M + 0.52, 0.2] {
            let mut m = Canvas::default();
            splash_line(&mut m, 4., -6., top, 119, 0.7);
            let parts = m.bake();
            assert!(parts.iter().any(|(f, _)| *f == Spall));
            if top < MEAN_SEA_M {
                assert_eq!(parts.len(), 1);
            }
            if top > 0. {
                assert_eq!(parts.len(), 2);
            }
            for (_, mesh) in parts {
                let Some(VertexAttributeValues::Float32x3(vertices)) =
                    mesh.attribute(Mesh::ATTRIBUTE_POSITION)
                else {
                    panic!()
                };
                assert!(
                    vertices
                        .iter()
                        .all(|p| p[0].abs() <= 2. && (-6.0..=top).contains(&p[1]))
                );
                assert!(vertices.len() <= 175);
            }
        }
    }

    #[test]
    fn a_dry_spill_diagonal_keeps_its_rain_film_even_between_deep_wet_sites() {
        let mut s = Snapshot::fresh(&District::new(10));
        let k = district::index(0., 0.);
        let origin = Vec2::from_array(center(k));
        for reverse in [false, true] {
            for i in [k, k + 1, k + W, k + W + 1] {
                let wet = (i == k || i == k + W + 1) != reverse;
                s.land.bed[i].sill_m = if wet { -2. } else { 0.04 };
                s.land.bed[i].brine = 1.;
            }
            for j in 0..=district::TILES {
                let z = CELL_M * j as f32 / district::TILES as f32;
                let x = if reverse { z } else { CELL_M - z };
                let p = origin + vec2(x, z);
                assert_eq!(dry_fraction(&s, p, 0.), 1.);
            }
        }
    }

    #[test]
    fn eroded_front_keeps_shared_edges_and_all_sixteen_connection_masks() {
        let mut s = Snapshot::fresh(&District::new(10));
        let k = district::index(0., 0.);
        let origin = Vec2::from_array(center(k));
        let mut moved = false;
        for mask in 0..16 {
            for (bit, i) in [k, k + 1, k + W, k + W + 1].into_iter().enumerate() {
                s.land.bed[i].sill_m = if mask & (1 << bit) != 0 { -0.1 } else { 0.1 };
                s.land.bed[i].brine = 1.;
            }
            let f = Front::new(&s, k, 0.);
            let east = Front::new(&s, k + 1, 0.);
            let south = Front::new(&s, k + W, 0.);
            let n = district::TILES;
            for row in 0..=n {
                let v = row as f32 / n as f32;
                for (uv, local, other) in [
                    (vec2(1., v), vec2(0., v), &east),
                    (vec2(v, 1.), vec2(v, 0.), &south),
                ] {
                    let p = origin + uv * CELL_M;
                    assert!((f.signed(p, uv) - other.signed(p, local)).abs() < 1e-6);
                }
                let mut previous = None;
                let mut changes = 0;
                for col in 0..=n {
                    let u = col as f32 / n as f32;
                    let uv = if f.axis.y != 0. {
                        vec2(v, u)
                    } else {
                        vec2(u, v)
                    };
                    let p = origin + uv * CELL_M;
                    let wet = f.signed(p, uv) >= 0.;
                    assert_eq!(wet, dry_fraction(&s, p, 0.) == 0.);
                    if (col == 0 || col == n) && (row == 0 || row == n) {
                        assert_eq!(wet, s.land.bed[district::index(p.x, p.y)].sill_m <= 0.);
                    }
                    if previous.is_some_and(|was| was != wet) {
                        changes += 1;
                    }
                    previous = Some(wet);
                    if mask == 5 && col == n / 2 {
                        moved |= f.signed(p, uv).abs() > 0.0001;
                    }
                }
                // Only a hydraulic saddle can have two wet patches.
                if mask != 6 && mask != 9 {
                    assert!(changes <= 1);
                }
            }
        }
        assert!(moved, "weathered relief must affect the in-between samples");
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
