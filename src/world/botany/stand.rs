//! The trunk keeps its measured diameter while the instanced upper limbs
//! reach into free space. Scaling the whole tree to fit a suppressed crown
//! would make the stem shrink whenever a competitor put out leaves.
use super::*;
use district::{Species, Stand};

const STEM: [u32; 5] = [0x59473b, 0x695548, 0x493c33, 0x988779, 0x544534];
// Size of the authored branch skeleton, before sprigs at the tips.
pub(super) const HEIGHT: [f32; 5] = [9.2, 10.4, 10.2, 11.8, 8.6];
const RADIUS: [f32; 5] = [4.34, 4.07, 3.94, 2.77, 4.17];

// Fit a reusable crown once per detail level. The spray cards include
// transparent tips. Use the 10th percentile of sprig heights as the low
// live crown and the 93rd percentile of their radii as the drip line.
// Reproject normals and tangents through the same piecewise transform.
pub(super) fn fit_crown(meshes: &mut [(Finish, Mesh)], k: usize) {
    use bevy::mesh::VertexAttributeValues::{Float32x3, Float32x4};
    let leaf = meshes
        .iter()
        .find(|(f, _)| matches!(f, Leaf | Evergreen))
        .unwrap();
    let Some(Float32x3(positions)) = leaf.1.attribute(Mesh::ATTRIBUTE_POSITION) else {
        unreachable!()
    };
    let percentile = |get: fn(&[f32; 3]) -> f32, p: usize| {
        let mut v = positions.iter().map(get).collect::<Vec<_>>();
        v.sort_unstable_by(f32::total_cmp);
        v[(v.len() - 1) * p / 100]
    };
    let join = HEIGHT[k] * 0.2;
    let high = percentile(|p| p[1], 100);
    let limit = percentile(|p| p[1], 10).max(join + 0.54).min(high - 0.3);
    let r = percentile(|p| p[0].hypot(p[2]), 93);
    let base = district::crown_base(district::TREE_TYPES[k]) * HEIGHT[k];
    let horizontal = RADIUS[k] / r.max(0.08);
    // Clamp the lower derivative on young, low-branching or pendulous
    // forms. Compact shoots should not stretch into thin ribbons.
    let lower = ((base - join) / (limit - join)).clamp(0.55, 1.72);
    let mid = join + lower * (limit - join);
    let upper = (HEIGHT[k] - mid) / (high - limit);
    for (_, mesh) in meshes {
        let Some(Float32x3(v)) = mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION) else {
            unreachable!()
        };
        let mut slopes = Vec::with_capacity(v.len());
        for p in v {
            let (y, dy) = if p[1] < join {
                (p[1], 1.)
            } else if p[1] < limit {
                (join + (p[1] - join) * lower, lower)
            } else {
                (mid + (p[1] - limit) * upper, upper)
            };
            *p = [p[0] * horizontal, y, p[2] * horizontal];
            slopes.push(vec3(horizontal, dy, horizontal));
        }
        let Some(Float32x3(normals)) = mesh.attribute_mut(Mesh::ATTRIBUTE_NORMAL) else {
            unreachable!()
        };
        for (n, q) in normals.iter_mut().zip(&slopes) {
            *n = (Vec3::from(*n) / *q).normalize_or_zero().to_array();
        }
        let Some(Float32x4(tangents)) = mesh.attribute_mut(Mesh::ATTRIBUTE_TANGENT) else {
            unreachable!()
        };
        for (t, q) in tangents.iter_mut().zip(slopes) {
            *t = (Vec4::from(*t).truncate() * q)
                .normalize_or_zero()
                .extend(t[3])
                .to_array();
        }
    }
}

fn dimensions(stand: &Stand, kind: Species, base: Vec3, key: u64) -> (Transform, Vec3) {
    let k = kind as usize;
    let [west, east, north, south] = stand.crown;
    let height = stand.height_m(kind);
    let offset = vec3(east - west, 0., south - north) * 0.36;
    let mut radii = vec3((east + west) * 0.5, 0., (north + south) * 0.5);
    let turns = (hash(key ^ 557) % 4) as i32;
    if turns % 2 != 0 {
        radii = radii.zyx();
    }
    // Permit small yaw variation while keeping the competition axes.
    let angle = turns as f32 * TAU * 0.25 + (sample(key ^ 376) - 0.5) * 0.34;
    let spread = 1. / RADIUS[k];
    let t = Transform {
        translation: base + offset,
        rotation: Quat::from_rotation_y(angle),
        scale: vec3(
            radii.x.max(0.08) * spread,
            height.max(0.02) / HEIGHT[k],
            radii.z.max(0.08) * spread,
        ),
    };
    let neck = t.transform_point(Vec3::Y * HEIGHT[k] * 0.2);
    (t, neck)
}

pub(super) fn specimen(
    m: &mut Canvas,
    s: Scene,
    i: usize,
    p: Vec3,
    detail: Detail,
    key: u64,
) -> Tree {
    let c = &s.state.cells[i];
    let b = &s.state.land.bed[i];
    let stand = &b.stand;
    let kind = c.species(&s.map.sites[i]);
    let variety = kind as usize;
    let (transform, joint) = dimensions(stand, kind, p, key);
    let r = (stand.dbh_cm * 0.005).max(0.001);
    let bark = ink(STEM[variety]) * (0.88 + 0.21 * sample(key ^ 0x419));
    let crown_base = (0.133 * (transform.scale.x + transform.scale.z) * 0.5)
        .max(r * 0.39)
        .min(1.02 * r);
    let flare = p - Vec3::Y * (r * 0.42 + 0.008);
    let length = joint.y - p.y;
    let bend = transform.rotation * Vec3::X * r * 0.48;
    let ring = |h: f32| {
        let part = (h / length.max(0.001)).clamp(0., 1.);
        let lean = part.powf(2.4);
        p.lerp(joint, lean).with_y(p.y + h) + bend * part * (1. - part) * 2.3
    };
    if detail == Detail::Far || length < 0.72 {
        m.tube(Bark, flare, joint, 1.35 * r, crown_base, 4, bark);
    } else {
        let h = 1.3_f32.min(length * 0.84);
        let breast = ring(h);
        let ankle = ring(h * 0.24);
        let sides = if detail == Detail::Near { 12 } else { 6 };
        // Join at the exact centreline of the instanced upper trunk.
        for (a, b, r0, r1) in [
            (flare, ankle, 1.62 * r, 1.146 * r),
            (ankle, breast, 1.146 * r, r),
            (breast, joint, r, crown_base),
        ] {
            let overlap = (b - a).normalize_or_zero() * (r * 0.087);
            m.tube(Bark, a - overlap, b + overlap, r0, r1, sides, bark);
        }
        if detail == Detail::Near && r > 0.039 {
            buttress(m, s, ring(h * 0.39), p, r, c.roots, bark, key);
            if stand.injury > 0.15 {
                let direction = transform.rotation * Vec3::X;
                let n = direction * r * 0.94;
                let exposed = ink(0xb29771).lerp(ink(0x5b4635), b.fungi);
                m.tube(
                    Deadwood,
                    ring(h * 0.75) + n,
                    ring(h * 1.05) + n,
                    0.41 * r * stand.injury,
                    0.07 * r,
                    7,
                    exposed,
                );
            }
        }
    }
    if !s.far() {
        let r = (r * 8.9).clamp(0.12, 1.65);
        m.shade(p + Vec3::Y * 0.036, 1.24 * r, 1.13 * r, 0.73);
    }
    Tree {
        variety,
        transform,
        detail,
        variant: 1 + (hash(key ^ 6177) as usize % (FORMS - 1)),
    }
}

fn buttress(
    m: &mut Canvas,
    s: Scene,
    start: Vec3,
    p: Vec3,
    r: f32,
    roots: f32,
    bark: Vec3,
    key: u64,
) {
    let mut rng = Rng(hash(key ^ 323));
    let turn = rng.range(0., TAU);
    for j in 0..6 {
        let (sn, cs) = (turn + TAU * j as f32 / 6. + rng.range(-0.38, 0.38)).sin_cos();
        let out = vec3(sn, 0., cs);
        let cross = Vec3::Y.cross(out);
        let v = p + out * rng.range(1.64, 2.8) * r;
        let to_ground = |q: Vec3| {
            q.with_y(
                s.state.land.elevation(q.x, q.z)
                    + crate::world::terrain::datum(
                        s.map,
                        s.state,
                        q.x,
                        q.z,
                        s.map.sites[district::index(q.x, q.z)].surface.height(),
                    ),
            )
        };
        let base = to_ground(v) + Vec3::Y * 0.22 * r;
        let reach = out * rng.range(3.1, 9.2) * r * (0.23 + 0.77 * roots);
        let mid =
            to_ground(v + reach * 0.47 + cross * rng.range(-1.4, 1.4) * r) + Vec3::Y * 0.08 * r;
        let tip = to_ground(v + reach) - Vec3::Y * r * 0.23;
        let a = r * rng.range(0.29, 0.45);
        let tone = bark * rng.range(0.75, 1.05);
        for (a0, a1, r0, r1) in [
            (start, base, r * 0.84, a),
            (base, mid, a, a * 0.58),
            (mid, tip, a * 0.58, a * 0.08),
        ] {
            m.tube(Bark, a0, a1, r0, r1, 6, tone);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn competition_deflects_crowns_and_never_shortens_the_leader() {
        let mut b = Stand {
            dbh_cm: 33.,
            crown: [3.; 4],
            ..default()
        };
        let (before, _) = dimensions(&b, Species::Oak, Vec3::ZERO, 89);
        b.crown[0] = 0.38;
        let (after, neck) = dimensions(&b, Species::Oak, Vec3::ZERO, 89);
        assert!(after.translation.x > 0.8);
        assert!(after.scale.x * after.scale.z < before.scale.x * before.scale.z);
        assert_eq!(before.scale.y, after.scale.y);
        assert!((neck.y - b.height_m(Species::Oak) * 0.2).abs() < 0.0001);
    }
}
