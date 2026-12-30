//! The unplayable far shore. A continuous, periodically closed height mesh
//! gives the hills sloping faces and bays that can reflect in the channel.
//! This is static scenery. It contributes no runoff or seeds to the model.
use super::mesh::{Finish::*, *};
use bevy::math::{Vec2, Vec3, Vec3Swizzles, vec2, vec3};
use std::f32::consts::TAU;

const N: usize = 544;
const PROFILE: &[(f32, f32)] = &[
    (0., -7.),
    (6., -2.5),
    (9., -0.5),
    (13., 1.6),
    (17., 3.1),
    (21., 5.6),
    (26., 7.8),
    (32., 11.),
    (38., 14.5),
    (45., 17.6),
    (54., 20.),
    (65., 22.2),
    (76., 21.),
    (88., 18.),
    (101., 14.),
    (117., 11.),
    (132., 15.),
    (150., 21.),
    (169., 29.),
    (188., 39.),
    (209., 44.),
    (235., 50.),
    (259., 46.),
    (280., 42.),
    (307., 52.),
    (338., 68.),
    (376., 78.),
    (421., 91.),
    (463., 105.),
    (518., 91.),
    (562., 68.),
];

pub(super) fn noise(q: Vec2) -> f32 {
    let p = q.floor();
    let f = q - p;
    let k = f * f * (Vec2::splat(3.) - 2. * f);
    let sample = |dx: i32, dy: i32| {
        let v = p.as_ivec2();
        district::sample(((v.x + dx) as u32 as u64) << 32 | ((v.y + dy) as u32 as u64))
    };
    let row = |dy| sample(0, dy) * (1. - k.x) + sample(1, dy) * k.x;
    row(0) * (1. - k.y) + row(1) * k.y
}

#[derive(Clone, Copy)]
struct Point {
    p: Vec3,
    tint: Tone,
    wooded: f32,
}

fn relief(i: usize, j: usize) -> Point {
    let a = (i % N) as f32 * TAU / N as f32;
    let (sin, cos) = a.sin_cos();
    let radial = vec2(sin, cos);
    let cut = noise(radial * 2.1 + vec2(2.19, 2.84));
    let cove = 79. * cut + 19. * noise(radial * 8.1) + 5. * noise(radial * 32.);
    let (run, height) = PROFILE[j];
    let r = 254. + run + cove * (0.59 + 0.41 * (-0.012 * run).exp());
    let q = r * radial;
    let rock = noise(q * 0.077);
    let slope = noise(q * 0.024);
    let forest = noise(q * 0.0086);
    let dust = noise(q * 0.51);
    let range = noise(q * 0.0038 + vec2(3.71, 1.433));
    let outcrop = (height * 0.13).clamp(0., 1.);
    let wide = height.max(0.) * (0.13 + range * 1.22 + 0.31 * forest);
    let y = if height < 0. {
        height + 0.94 * (rock - 0.5)
    } else {
        wide + (slope - 0.5) * height.sqrt() * 1.65
            + (rock - 0.5) * (3.72 * outcrop + 0.75)
            + (dust - 0.5) * outcrop * 2.85
    };
    let wooded =
        ((forest * 0.46 + rock * 0.22 + slope * 0.32 - 0.22) * 3.91).clamp(0., 1.) * outcrop;
    let bare = ink(0x9c907b).lerp(ink(0x605f56), slope);
    let tree = ink(0x202e25).lerp(ink(0x415033), rock);
    let tint = bare.lerp(tree, wooded) * (0.72 + 0.51 * dust);
    Point {
        p: vec3(q.x, y, q.y),
        tint,
        wooded,
    }
}

/// The same trees also colonise the distant mill lots as their roofs open.
pub(super) fn fir(m: &mut Canvas, base: Vec3, height: f32, wide: f32, seed: u64) {
    conifer(
        m,
        base,
        height,
        wide,
        seed,
        true,
        district::sample(seed ^ 819),
    )
}

/// An irregular closed hull provides depth, self-occlusion and a continuous
/// silhouette even when the individual needles fall below a pixel. Reserve
/// the masked sprays for the margins. Exposure varies over a stand, so a
/// compact windward tree can sit beside a thin spire on the lee slope.
fn conifer(
    m: &mut Canvas,
    base: Vec3,
    height: f32,
    wide: f32,
    seed: u64,
    near: bool,
    exposure: f32,
) {
    let mut rng = Rng(seed);
    let drift = vec3(0.78, 0., 0.62) * exposure * 0.14 + rng.dir() * rng.range(0.012, 0.087);
    let top = base + (Vec3::Y + drift) * height;
    let colour =
        rgb(&[0x405333, 0x344d3a, 0x586545, 0x516449, 0x324238], seed) * rng.range(0.81, 1.23);
    let shoulder = 0.22 + 0.23 * exposure + rng.range(-0.035, 0.061);
    let apex = base.lerp(top, 0.91 - 0.092 * exposure);
    let foot = base.lerp(top, 0.024);
    let sides = if near { 5 } else { 4 };
    let phase = rng.f() * TAU;
    let ring: [_; 5] = std::array::from_fn(|j| {
        let angle = phase + TAU * j as f32 / sides as f32 + rng.range(-0.26, 0.26);
        let (sn, cs) = angle.sin_cos();
        let out = vec3(sn, 0., cs);
        let level = shoulder + rng.range(-0.101, 0.11);
        let p = base.lerp(top, level) + out * wide * rng.range(0.48, 0.93);
        let normal = (out + Vec3::Y * rng.range(0.16, 0.45)).normalize();
        (p, normal, colour * rng.range(0.58, 0.98))
    });
    for j in 0..sides {
        let (p, a, ta) = ring[j];
        let (q, b, tb) = ring[(j + 1) % sides];
        let points = [p, foot, q, apex];
        m.square(
            Heath,
            points,
            [a, Vec3::NEG_Y, b, Vec3::Y],
            points.map(|r| vec2((r - p).dot((q - p).normalize()), -r.y) * 0.13),
            [ta, colour * 0.32, tb, colour * 1.32],
        );
    }

    // Fan needles away from a common interior axis. The lower tips sag,
    // while the terminal spray reaches into the wind above the solid core.
    let branches = if near {
        5
    } else {
        1 + usize::from(rng.f() < 0.38)
    };
    for j in 0..=branches {
        let (sn, cs) = (phase + j as f32 * 2.4 + rng.range(-0.25, 0.25)).sin_cos();
        let out = vec3(sn, 0., cs);
        let f = j as f32 / branches as f32;
        let (start, end) = if j == branches {
            (base.lerp(top, 0.61), top + out * wide * 0.21)
        } else {
            let root = base.lerp(top, shoulder + 0.43 * f);
            let arm = out * wide * rng.range(0.88, 1.38) * (1. - f * 0.42);
            let rise = height * (rng.range(-0.17, 0.13) + 0.29 * f);
            (root, root + arm + Vec3::Y * rise)
        };
        let side = out.cross(Vec3::Y);
        let w = wide * (if near { 0.68 } else { 0.86 }) * (1. - f * 0.31);
        let normal = (out * 0.51 + Vec3::Y).normalize();
        let u = side * w;
        let v = u * 0.75 + normal * w * rng.range(-0.32, 0.32);
        m.square(
            Evergreen,
            [start - u, start + u, end + v, end - v],
            [
                normal,
                normal,
                (normal + side * 0.42).normalize(),
                (normal - side * 0.42).normalize(),
            ],
            stamp(2, 2),
            [colour * 0.49, colour * 0.62, colour * 1.31, colour * 1.13],
        );
    }
}

pub fn build(m: &mut Canvas) {
    let grid = (0..PROFILE.len())
        .flat_map(|j| (0..N).map(move |i| relief(i, j)))
        .collect::<Vec<_>>();
    let at = |i: usize, j: usize| grid[j * N + i % N];
    let normal = |i: usize, j: usize| {
        let tangent = at(i + N - 1, j).p - at(i + 1, j).p;
        let gradient = at(i, (j + 1).min(PROFILE.len() - 1)).p - at(i, j.saturating_sub(1)).p;
        tangent.cross(gradient).normalize_or(Vec3::Y)
    };
    let mut rng = Rng(421453);
    for j in 0..PROFILE.len() - 1 {
        for i in 0..N {
            let quad = [(i + 1, j), (i, j), (i, j + 1), (i + 1, j + 1)];
            let vertices = quad.map(|(i, j)| at(i, j));
            let pos = vertices.map(|v| v.p);
            let normals = quad.map(|(i, j)| normal(i, j));
            let uv = pos.map(|p| {
                let offset = vec2(noise(p.xz() * 0.034), noise(p.zx() * 0.048));
                p.xz() * vec2(1., -1.) / 25. + 0.35 * offset
            });
            m.square(Heath, pos, normals, uv, vertices.map(|v| v.tint));
            if !(3..=29).contains(&j) {
                continue;
            }
            // Sample both faces rather than anchoring trees to the grid.
            // Interior stands lie on wider faces than the near shoreline.
            let stems = if j < 12 { 2 } else { 3 };
            for _ in 0..stems {
                let r = 1. - rng.f().sqrt();
                let a = rng.f();
                let (b, c) = if rng.f() < 0.5 { (1, 2) } else { (2, 3) };
                let [f, g, h] = [r, (1. - r) * a, (1. - r) * (1. - a)];
                let base = pos[0] * f + pos[b] * g + pos[c] * h;
                let mass = vertices[0].wooded * f + vertices[b].wooded * g + vertices[c].wooded * h;
                if base.y < 1.6 || rng.f() > mass * 0.89 {
                    continue;
                }
                let exposure = noise(base.xz() * 0.024 + vec2(41.23, 27.91));
                let height = rng.range(7.3, 17.9) * (0.58 + 0.49 * mass) * (1.29 - 0.61 * exposure);
                let width = height * (rng.range(0.11, 0.24) + exposure * 0.16);
                conifer(
                    m,
                    base - Vec3::Y,
                    height,
                    width,
                    rng.0 ^ 47,
                    j < 11,
                    exposure,
                );
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn coastal_crowns_enclose_volume_and_limit_masked_sprays() {
        use bevy::mesh::{Mesh, VertexAttributeValues::Float32x3};
        for near in [true, false] {
            for seed in 1..=16 {
                let mut m = Canvas::default();
                conifer(&mut m, Vec3::ZERO, 13., 3., seed, near, seed as f32 / 16.);
                let parts = m.bake();
                let mesh = |kind| &parts.iter().find(|p| p.0 == kind).unwrap().1;
                let Some(Float32x3(p)) = mesh(Heath).attribute(Mesh::ATTRIBUTE_POSITION) else {
                    unreachable!()
                };
                let faces = p.as_chunks::<4>().0;
                for (j, face) in faces.iter().enumerate() {
                    let next = faces[(j + 1) % faces.len()];
                    assert_eq!(face[1..], [next[1], next[0], next[3]]);
                    let [a, foot, b, apex] = face.map(Vec3::from);
                    let volume = (a - foot).cross(b - foot).dot(apex - foot) / 6.;
                    assert!(volume > 0.1);
                }
                let limit = if near { 24 } else { 12 };
                assert!(mesh(Evergreen).count_vertices() <= limit);
            }
        }
    }

    #[test]
    fn far_coast_is_wooded_with_two_bounded_draw_batches() {
        let mut m = Canvas::default();
        build(&mut m);
        let parts = m.bake();
        assert_eq!(parts.len(), 2);
        let b = parts.iter().find(|p| p.0 == Evergreen).unwrap();
        assert!((55000..500000).contains(&b.1.count_vertices()));
    }
    #[test]
    fn distant_shore_has_no_longitude_crack_or_encroachment() {
        for j in 0..PROFILE.len() {
            assert_eq!(relief(0, j).p, relief(N, j).p);
            for i in 0..N {
                let p = relief(i, j).p;
                assert!(p.is_finite() && p.xz().length() > 235.);
                if j > 0 {
                    assert!(p.xz().length() > relief(i, j - 1).p.xz().length());
                }
            }
        }
    }
}
