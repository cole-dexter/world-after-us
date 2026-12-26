//! Two small atlases drawn at startup. Each crown tile is a shoot, with
//! the stem at bottom centre. Branches fan out from actual limb tips.
use super::super::mesh::Rng;
use super::image;
use bevy::{math::vec2, prelude::*};
use std::f32::consts::TAU;

const TILE: usize = 512;
const SIDE: usize = TILE * 2;

struct Brush {
    pixels: Vec<u8>,
    origin: UVec2,
}

fn perp(v: Vec2) -> Vec2 {
    vec2(v.y, -v.x)
}

impl Brush {
    /// Tapered segments for stalks and blades. A leaf has a pointed tip,
    /// asymmetric halves, a pale central vein and faint branching veins.
    fn stroke(&mut self, a: Vec2, b: Vec2, base: f32, end: f32, tone: f32, leaf: bool) {
        let span = b - a;
        let len = span.length();
        if len < 0.01 {
            return;
        }
        let along = span / len;
        let margin = Vec2::splat(base.max(end) + 1.);
        let lo = (a.min(b) - margin).max(Vec2::splat(3.)).as_uvec2();
        let hi = (a.max(b) + margin)
            .min(Vec2::splat(TILE as f32 - 3.))
            .as_uvec2();
        for y in lo.y..hi.y {
            for x in lo.x..hi.x {
                let delta = vec2(x as f32 + 0.5, y as f32 + 0.5) - a;
                let u = delta.dot(along) / len;
                if !(0. ..=1.).contains(&u) {
                    continue;
                }
                let width = if leaf {
                    let blade = u * (1. - u) * (4.4 - u);
                    let tooth = 0.96 + 0.045 * (u * 13.).fract();
                    base * (blade * 0.7 + blade.sqrt() * 0.3) * tooth
                } else {
                    base + (end - base) * u
                };
                let dist = delta.dot(perp(along));
                let alpha = width + 0.7 - dist.abs();
                if alpha <= 0. {
                    continue;
                }
                let w = dist / width.max(0.9);
                let (shade, warm) = if leaf {
                    let rib = ((u - w.abs() * 0.24 + 1.) * 6.).fract();
                    let vein = if dist.abs() < 0.82 {
                        0.22
                    } else if rib < 0.14 {
                        0.067
                    } else {
                        0.
                    };
                    (0.86 + 0.23 * u + vein - w * 0.26 - 0.08 * w.abs(), u * 0.14)
                } else {
                    (0.97 - 0.19 * w + u * 0.074, 0.056)
                };
                let value = tone * shade;
                let i = (((y + self.origin.y) as usize) * SIDE + (x + self.origin.x) as usize) * 4;
                let opacity = (alpha * 255.) as u8;
                if opacity < self.pixels[i + 3] && opacity < 146 {
                    continue;
                }
                self.pixels[i..i + 4].copy_from_slice(&[
                    (value * (0.95 + warm)) as u8,
                    value as u8,
                    (value * (1. - warm)) as u8,
                    opacity,
                ]);
            }
        }
    }

    fn stem(&mut self, a: Vec2, b: Vec2, r: f32, shade: f32) {
        self.stroke(a, b, r, (r * 0.47).max(0.75), shade, false);
    }

    /// Alternating leaf pairs, with smaller leaves on the growing tip.
    fn twig(&mut self, rng: &mut Rng, a: Vec2, b: Vec2, slot: usize, light: f32) {
        self.stem(a, b, 1.45, light * 0.57);
        let dir = (b - a).normalize_or_zero();
        let (leaves, len, width) = match slot {
            1 => (10, 38., 5.1),
            2 => (18, 26., 2.34),
            3 => (7, 31., 8.6),
            4 => (10, 29., 9.6), // denser ground shrubs and ivy
            _ => (7, 34., 8.3),
        };
        for j in 0..leaves {
            let t = (j as f32 + rng.range(0.17, 0.87)) / leaves as f32;
            let side = if j % 2 == 0 { 1. } else { -1. };
            let p = a.lerp(b, t);
            let rotate = rng.range(0.51, 1.46) * side;
            let d = dir * rotate.cos() + perp(dir) * rotate.sin();
            let size = (1.13 - 0.24 * t) * rng.range(0.72, 1.18);
            let q = p + d * len * size;
            // Keep flecks of light on individual leaves rather than
            // bleaching a whole spray when a neighbouring branch is bright.
            let tone = light * (0.71 + 0.64 * rng.f().powi(2));
            if slot == 2 {
                self.stroke(p, q, width * size, 0.34, tone, false);
            } else {
                self.stroke(p, q, width * size, 0., tone, true);
            }
        }
    }

    /// Four branching habits, with narrower drooping willow blades and
    /// dense combs of evergreen needles alongside two broadleaf varieties.
    fn shoot(&mut self, rng: &mut Rng, slot: usize) {
        let root = vec2(256., 507.);
        let tip = vec2(rng.range(211., 306.), 64.);
        let curve = rng.range(-35., 35.);
        let point = |t: f32| root.lerp(tip, t) + Vec2::X * (curve * 4. * t * (1. - t));
        let mut previous = root;
        // Leave spaces wider than a few pixels even after four mip
        // reductions. Varying the internodes keeps those gaps irregular.
        let branches = if slot == 2 { 9 } else { 8 };
        for j in 0..branches {
            let u = (j as f32 + 1. + rng.range(-0.28, 0.28)) / branches as f32;
            let p = point(u);
            self.stem(previous, p, 4.9 - 3.24 * u, 91. + 46. * u);
            previous = p;
            let side = if j % 2 == 0 { 1. } else { -1. };
            let reach = 179. * (1.13 - 0.64 * u) * rng.range(0.64, 1.26);
            let rise = if slot == 2 {
                rng.range(-22., 72.)
            } else {
                rng.range(38., 121.)
            };
            let q = (p + vec2(reach * side, -rise)).clamp(Vec2::splat(59.), Vec2::splat(453.));
            self.stem(p, q, 2.6, 121.);
            let light = rng.range(174., 219.) * (0.91 + 0.14 * u);
            let shoots = if slot == 2 { 4 } else { 3 };
            for k in 0..shoots {
                let t = (k as f32 + rng.range(0.39, 0.82)) / shoots as f32;
                let start = p.lerp(q, t);
                let sign = if k % 2 == 0 { -1. } else { 1. };
                let end = (start + vec2(side * rng.range(21., 76.), sign * rng.range(24., 68.)))
                    .clamp(Vec2::splat(44.), Vec2::splat(468.));
                self.twig(rng, start, end, slot, light * (0.91 + t * 0.19));
            }
        }
        self.twig(rng, point(0.83), tip, slot, 232.);
    }

    fn meadow(&mut self, rng: &mut Rng) {
        // Swept blades. Tall culms bear alternating spikelets. Broad
        // foreground blades shade the darker stems behind them.
        for j in 0..106 {
            let a = vec2(rng.range(93., 419.), 508.);
            let seed = j % 12 == 0;
            let h = if seed {
                rng.range(330., 423.)
            } else {
                rng.range(86., 398.)
            };
            let lean = (a.x - 256.) * 0.54 + rng.range(-114., 114.);
            let w = if seed { 1.68 } else { rng.range(1.73, 4.9) };
            let light = if seed { 241. } else { rng.range(142., 236.) };
            let mut p = a;
            for k in 1..=7 {
                let t = k as f32 / 7.;
                let z = if seed { 0. } else { 0.28 * t * t };
                let q = vec2((a.x + lean * t * t).clamp(9., 503.), a.y - h * t * (1. - z));
                let radius = |u: f32| w * (1. - u * u * 0.95);
                self.stroke(
                    p,
                    q + (q - p).normalize_or_zero(),
                    radius(t - 1. / 7.),
                    radius(t),
                    light * (0.57 + t * 0.51),
                    false,
                );
                p = q;
            }
            if seed {
                let dir = vec2(lean * 0.41, -h).normalize();
                self.stem(p, p + dir * 52., 1.36, light);
                for i in 0..10 {
                    let node = p + dir * (i as f32 * 5.);
                    let spike = perp(dir) * if i % 2 == 0 { 8. } else { -8. };
                    self.stroke(node, node + dir * 15. + spike, 2.64, 0., light, true);
                }
            }
        }
    }

    fn fern(&mut self, rng: &mut Rng) {
        for j in 0..9 {
            let x = j as f32 / 4. - 1.;
            let a = vec2(255., 506.);
            let width = 209. * x;
            let height = (1. - 0.52 * x.abs()) * rng.range(388., 482.);
            let mut prev = a;
            for i in 1..=14 {
                let t = i as f32 / 14.;
                let b = a + vec2(
                    width * t,
                    -height * t * (1.22 - 0.32 * t - 0.32 * t * x.abs()),
                );
                self.stem(prev, b, 3.1 - t * 1.64, 139. + 82. * t);
                let dir = (b - prev).normalize();
                prev = b;
                if i <= 2 {
                    continue;
                }
                for side in [-1., 1.] {
                    let len = (1.18 - t) * 53.;
                    let q = b + (perp(dir) * side + dir * 0.84) * len;
                    self.stroke(b, q, 9.6 - 3.3 * t, 0., rng.range(156., 240.), true);
                }
            }
        }
    }
}

pub(super) fn foliage(tree: bool) -> Image {
    let mut brush = Brush {
        pixels: [198u8, 200, 184, 0].repeat(SIDE * SIDE),
        origin: UVec2::ZERO,
    };
    let mut rng = Rng(948);
    for slot in 0..4 {
        brush.origin = UVec2::new((slot % 2) as u32, (slot / 2) as u32) * TILE as u32;
        if tree {
            brush.shoot(&mut rng, slot);
        } else {
            match slot {
                0 => brush.meadow(&mut rng),
                2 => brush.fern(&mut rng),
                _ => {
                    let bush = slot == 1;
                    let root = if bush {
                        vec2(256., 503.)
                    } else {
                        Vec2::splat(256.)
                    };
                    for j in 0..19 {
                        let (s, c) = (TAU * j as f32 / 19.).sin_cos();
                        let b = if bush {
                            vec2(rng.range(87., 425.), rng.range(63., 344.))
                        } else {
                            root + vec2(c, s) * rng.range(116., 200.)
                        };
                        brush.stem(root, b, 2.74, 119.);
                        for k in 1..=5 {
                            let p = root.lerp(b, k as f32 / 5.);
                            let (s, c) = rng.range(0., TAU).sin_cos();
                            let q =
                                (p + vec2(c, s) * 79.).clamp(Vec2::splat(52.), Vec2::splat(460.));
                            brush.twig(&mut rng, p, q, 4, 184.);
                        }
                    }
                }
            }
        }
    }
    image(SIDE, brush.pixels, false, true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canopy_stays_open_at_common_viewing_distances() {
        let atlas = foliage(true);
        let data = atlas.data.as_ref().unwrap();
        let mut start = 0;
        let mut side = SIDE;
        while side >= 64 {
            let tile = side / 2;
            if tile <= 64 {
                for k in 0..4 {
                    let origin = (k / 2 * side + k % 2) * tile;
                    let mut leaves = 0;
                    for y in 0..tile {
                        for x in 0..tile {
                            let alpha = data[start + (origin + y * side + x) * 4 + 3];
                            leaves += usize::from(alpha >= 120);
                        }
                    }
                    let fraction = leaves as f32 / (tile * tile) as f32;
                    assert!(
                        (0.12..0.36).contains(&fraction),
                        "tile {k} at {tile}px has {fraction} cover"
                    );
                }
            }
            start += side * side * 4;
            side /= 2;
        }
    }

    #[test]
    fn each_tile_has_foliage_and_air_at_the_material_cutoff() {
        for tree in [true, false] {
            let atlas = foliage(tree);
            let rgba = atlas.data.as_ref().unwrap();
            let cutoff = if tree { 120 } else { 97 };
            for k in 0..4 {
                let origin = (k / 2 * SIDE + k % 2) * TILE;
                let mut count = 0;
                for y in 0..TILE {
                    for x in 0..TILE {
                        if rgba[(origin + y * SIDE + x) * 4 + 3] >= cutoff {
                            count += 1;
                            assert!(x > 0 && x < TILE - 1 && y > 0 && y < TILE - 1);
                        }
                    }
                }
                assert!((TILE * TILE / 20..TILE * TILE * 9 / 10).contains(&count));
            }
        }
    }
}
