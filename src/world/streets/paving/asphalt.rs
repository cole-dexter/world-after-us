//! The historic traffic lanes, oil stains and repairs are baked into each
//! near street batch. No transparent stack of full-road overlays.
use super::*;

pub(in crate::world::streets) const INNER: f32 = 23.99;

// Metres from the block centre, followed by the relative dry albedo.
// Wheel paths are 1.55 m apart, with the darker inside edge of the track
// bed picked out separately on the two sides of the tramway.
const PROFILE: [(f32, f32); 12] = [
    (INNER, 0.47),
    (24.64, 0.84),
    (25.56, 1.04),
    (26.27, 0.98),
    (26.66, 0.66),
    (27.03, 0.98),
    (27.68, 1.02),
    (28.21, 0.72),
    (28.59, 0.97),
    (29.09, 1.),
    (29.43, 1.),
    (30., 1.),
];

/// Miter the four corners of the asphalt ring. Generate neighbouring
/// strips from the same samples, so the tracks can wander without seams.
pub(in crate::world::streets) fn lane(
    m: &mut Canvas,
    s: Scene,
    side: usize,
    seed: u64,
    tram: bool,
    road: Tone,
) {
    let phase = TAU * sample(seed);
    let section = |m: &Canvas, i: u64| {
        let x = i as f32 * 2. - 24.;
        let along = (0.125 * x + phase).sin();
        let straight = ((24. - x.abs()) * 0.24).min(1.);
        let offset = straight * (0.143 * along + 0.095 * (x * 0.32 + phase).cos());
        let mut rng = Rng(hash(seed ^ (1187 + i)));
        PROFILE.map(|(depth, light)| {
            let path = (26.2..28.7).contains(&depth);
            let z = if path { depth + offset } else { depth };
            let px = if i == 0 || i == 24 { x.signum() * z } else { x };
            let p = vec3(px, 0., z);
            let world = m.at(p);
            let idx = index(world.x, world.z);
            let c = s.state.cells[idx];
            let trace = straight * (1. - obscured(s.state.remains[idx]));
            let strength = trace * (1. - c.damage * 0.61);
            let mut tint = road * (1. + (light - 1.) * strength * (0.81 + along * 0.19));
            if tram && (28.95..29.5).contains(&z) {
                let rust = ink(0x493c32).lerp(ink(0x64391e), c.metal);
                tint = tint.lerp(rust, trace * (0.53 + 0.24 * c.metal));
            }
            let blend = straight * ((30. - depth) * 2.).min(1.);
            let grit = rng.range(-0.13, 0.16) - 0.12 * c.wet;
            tint *= 1. + blend * grit;
            // Gently distort the 2.08 m scan in world space. The centreline
            // stays in register with the flat mesh of a neighbouring block.
            let uv = (world.xz()
                + blend
                    * vec2(
                        0.24 * (0.59 * world.z + 0.18 * world.x).sin(),
                        0.18 * (0.63 * world.x - 0.31 * world.z).cos(),
                    ))
                / 2.08;
            // Suppress the infill at the bottom of a wholly buried road.
            // The smoother sediment skin is now continuous over the kerb.
            let amount = obscured(s.state.remains[idx]);
            let buried = if s.state.land.bed.is_empty() {
                0.
            } else {
                ((amount - 0.64) * 0.42).max(0.)
            };
            (p - Vec3::Y * buried, uv, tint)
        })
    };
    let mut prev = section(m, 0);
    for i in 1..=24 {
        let next = section(m, i);
        for j in 1..PROFILE.len() {
            let mut q = [prev[j], next[j], next[j - 1], prev[j - 1]];
            // Tangent follows world X on every rotated street.
            q.rotate_right(side);
            m.square(
                Road,
                q.map(|a| a.0),
                [Vec3::Y; 4],
                q.map(|a| a.1),
                q.map(|a| a.2),
            );
        }
        prev = next;
    }

    // Irregular dark runs where cars used to stand and brake. The
    // original location stays fixed while the trace fades with exposure.
    for j in 0..12 {
        let mut rng = Rng(hash(seed ^ (3629 + j)));
        let x = -22. + j as f32 * 4. + rng.range(-1.37, 1.37);
        let p = vec3(x, 0.003, rng.range(25.05, 27.95));
        let c = cell(m, s, p);
        let wear = (c.damage * 0.75 + obscured(remains(m, s, p))).min(1.);
        if wear > 0.8 || c.snow > 24. {
            continue;
        }
        let amount = (1. - wear) * (1. - c.snow / 28.);
        if rng.f() < 0.78 {
            let width = rng.range(0.31, 1.28);
            m.shade(p, width * 1.76, width, amount * 0.43);
            for spot in 0..rng.range(2., 6.) as usize {
                let q = p + rng.dir() * rng.range(0., width * 0.39);
                let r = rng.range(0.028, 0.14);
                let oil = road.lerp(ink(0x2c2724), rng.range(0.29, 0.76) * amount);
                m.patch(
                    Road,
                    q.with_y(0.001 + spot as f32 * 0.0004),
                    vec2(r * 1.24, r),
                    6,
                    rng.0,
                    oil,
                );
            }
        }
        if rng.f() < 0.41 {
            let d = vec3(rng.range(0.31, 0.78), 0., rng.range(-0.64, 0.64)).normalize();
            seam(m, p.with_y(0.007), d, &mut rng, road, amount);
        }
    }
}

/// Tar repairs follow the old cracks. The ribbon shares both edges at
/// bends and tapers to a hairline at the end.
fn seam(m: &mut Canvas, p: Vec3, dir: Vec3, rng: &mut Rng, road: Tone, amount: f32) {
    let tar = road.lerp(ink(0x211e1d), 0.79 * amount);
    let mut a = p;
    let mut last = Vec3::Y.cross(dir) * 0.007;
    for j in 0..10 {
        let v = (dir + rng.dir() * 0.49).normalize();
        let b = a + v * rng.range(0.102, 0.284);
        let size = rng.range(0.012, 0.029) * (1. - (j as f32 - 4.5).abs() * 0.19);
        let side = Vec3::Y.cross(v) * size;
        m.gradient(
            Road,
            [a - last, b - side, b + side, a + last],
            [tar, tar, tar * 1.46, tar * 1.36],
        );
        if j == 3 || j == 6 {
            let branch = if j == 3 { -1. } else { 1. };
            let start = a + Vec3::Y * 0.0005;
            let tip = start + branch * side * 9. + v * 0.22;
            m.tri(Road, start + side * 0.49, start - side * 0.49, tip, tar);
        }
        a = b;
        last = side;
    }
}

/// A gully is seated in a patched cutout, with deep transverse ribs,
/// retaining bars, recessed bolt heads and debris caught on the upstream edge.
pub(in crate::world::streets) fn drain(
    m: &mut Canvas,
    c: district::Cell,
    seed: u64,
    road: Tone,
    near: bool,
) {
    let mut rng = Rng(hash(seed ^ 4971));
    let iron = ink(0x555657).lerp(ink(0x733f26), c.metal);
    let soot = ink(0x151617).lerp(ink(0x342a21), c.metal);
    if near {
        m.shade(Vec3::Y * 0.009, 3.15, 1.71, 0.73);
        let repair = road * 0.55;
        let rim = points(Vec3::Y * 0.005, Vec3::X * 1.77, Vec3::NEG_Z * 0.91);
        m.gradient(Road, rim, [repair * 0.84, repair, repair * 1.17, repair]);
        for i in 0..4 {
            let p = rim[i];
            let mut a = p;
            let b = rim[(i + 1) % 4];
            let side = (b - p).cross(Vec3::Y).normalize();
            for j in 1..=6 {
                let q = p.lerp(b, j as f32 / 6.);
                m.tri(
                    Road,
                    q,
                    a,
                    a.lerp(q, 0.4) + side * rng.range(0.017, 0.095),
                    repair,
                );
                a = q;
            }
        }
        let d = if rng.f() < 0.5 { 1. } else { -1. };
        seam(
            m,
            vec3(d * 0.83, 0.008, 0.44),
            vec3(d, 0., 0.41),
            &mut rng,
            road,
            1. - c.damage * 0.71,
        );
    }
    m.ground(Stone, Vec3::Y * 0.013, 1.51, 0.69, soot);
    for dir in [-1., 1.] {
        m.ground(Metal, vec3(0., 0.022, 0.331 * dir), 1.56, 0.069, iron);
        m.ground(Metal, vec3(0.747 * dir, 0.022, 0.), 0.066, 0.592, iron);
        if near {
            m.ground(
                Metal,
                vec3(0., 0.023, 0.149 * dir),
                1.43,
                0.027,
                iron * 0.57,
            );
            for z in [-0.247, 0.247] {
                let a = vec3(dir * 0.747, 0.024, z);
                m.ground(Metal, a, 0.051, 0.051, soot);
                let head = points(
                    a + Vec3::Y * 0.003,
                    vec3(0.026, 0., 0.016),
                    vec3(0.016, 0., -0.026),
                );
                m.gradient(Metal, head, [iron * 0.84, iron, iron * 1.58, iron * 1.37]);
            }
        }
    }
    for j in -7..=7 {
        let x = j as f32 * 0.099;
        let tint = iron * rng.range(0.75, 1.31);
        m.ground(Metal, vec3(x, 0.027, 0.), 0.036, 0.604, tint);
        if near {
            for d in [-1., 1.] {
                let mid = vec3(x + d * 0.024, 0.019, 0.);
                m.rect(
                    Metal,
                    mid,
                    vec3(0.012, -d * 0.016, 0.),
                    Vec3::NEG_Z * 0.604,
                    tint * 0.59,
                );
            }
        }
    }
    if c.clog > 0.16 {
        m.patch(
            Stone,
            Vec3::Y * 0.031,
            vec2(1., 0.51) * c.clog,
            9,
            seed,
            ink(0x594936),
        );
    }
    if near {
        for i in 0..(4. + c.clog * 16.) as usize {
            let p = vec3(
                rng.range(-0.74, 0.74),
                0.029 + i as f32 * 0.0002,
                rng.range(-0.31, 0.31),
            );
            leaf(m, p, &mut rng, c.wet);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Detail;
    use bevy::mesh::VertexAttributeValues;
    use district::{DEFAULT_SEED, Timeline};

    #[test]
    fn buried_lanes_keep_only_the_physical_datum_with_upward_winding() {
        let mut t = Timeline::new(DEFAULT_SEED);
        for r in &mut t.now.remains {
            r.cover_mm = 180.;
        }
        let s = Scene {
            block: 9,
            detail: Detail::Near,
            map: &t.map,
            state: &t.now,
        };
        let mut m = Canvas::default();
        for side in 0..4 {
            m.local(
                vec3(-30., 0., 0.),
                Quat::from_rotation_y(side as f32 * FRAC_PI_2),
                |m| {
                    lane(m, s, side, hash(side as u64), side == 1, Vec3::ONE);
                },
            );
        }
        let batches = m.bake();
        assert_eq!(batches.len(), 1);
        let (kind, mesh) = &batches[0];
        assert_eq!(*kind, Road);
        let Some(VertexAttributeValues::Float32x3(p)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("expected positions");
        };
        let mut area = 0_f64;
        for q in p.as_chunks::<4>().0 {
            let [a, b, c, d] = [q[0], q[1], q[2], q[3]].map(Vec3::from_array);
            for twice in [(b - a).cross(c - a).y, (c - a).cross(d - a).y] {
                assert!(twice > 0.);
                area += 0.5 * f64::from(twice);
            }
        }
        let expected = 60_f64.powi(2) - (2. * f64::from(INNER)).powi(2);
        assert!((area - expected).abs() < 0.02);
    }
}
