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

/// Uneven coastal conifers. Nearby and far-facing silhouettes come from
/// interleaved tiers of the same measured pine sprays as the street trees.
pub(super) fn fir(m: &mut Canvas, base: Vec3, height: f32, wide: f32, seed: u64) {
    let mut rng = Rng(seed);
    let lean = rng.dir() * height * rng.range(0.012, 0.116);
    let colour =
        rgb(&[0x405333, 0x344d3a, 0x586545, 0x516449, 0x324238], seed) * rng.range(0.81, 1.33);
    let top = base + Vec3::Y * height + lean;
    let d = rng.dir();
    m.tri(
        Heath,
        base - d * (wide * 0.12),
        base + d * (wide * 0.12),
        top,
        colour * 0.47,
    );
    for tier in 0..3 {
        let f = tier as f32 / 3.;
        let p = base.lerp(top, 0.27 + 0.32 * tier as f32);
        let broad = wide * (1. - 0.78 * f);
        let climb = Vec3::Y * height * (0.62 - 0.32 * f);
        let side = rng.dir();
        for v in [side, side.cross(Vec3::Y)] {
            let n = v.cross(Vec3::Y);
            let tint = colour * (0.76 + f * 0.57);
            let w = v * broad;
            let half = climb * 0.5;
            m.square(
                Evergreen,
                [
                    p - half - w,
                    p - half + w,
                    p + half + w * 0.37,
                    p + half - w * 0.37,
                ],
                [(n + Vec3::Y * 0.45).normalize(); 4],
                stamp(2, 2),
                [tint * 0.57, tint * 0.71, tint * 1.12, tint],
            );
        }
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
                let height = rng.range(5.3, 17.9) * (0.58 + 0.49 * mass);
                let width = height * rng.range(0.18, 0.32);
                let base = base - Vec3::Y;
                if j < 11 {
                    fir(m, base, height, width, rng.0 ^ 47);
                } else {
                    let top = base + Vec3::Y * height + rng.dir() * height * 0.06;
                    let d = rng.dir();
                    let c = rgb(&[0x394331, 0x454e37, 0x2a3726, 0x263b2e, 0x586344], rng.0);
                    for axis in [d, d.cross(Vec3::Y)] {
                        let v = axis * width;
                        let start = base.lerp(top, 0.11);
                        m.tri(Heath, start - v * 0.62, start + v * 0.62, top, c * 0.64);
                        m.square(
                            Evergreen,
                            [start - v, start + v, top + v * 0.15, top - v * 0.15],
                            [(axis.cross(Vec3::Y) + Vec3::Y).normalize(); 4],
                            stamp(2, 2),
                            [c * 0.54, c * 0.76, c * 1.2, c * 1.28],
                        );
                    }
                }
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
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
