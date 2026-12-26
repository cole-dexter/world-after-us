//! Procedural albedo, tangent normals, cutout foliage and filtered mip chains.
//! Nothing in this module is read from disk.
use super::mesh::{
    FINISHES,
    Finish::{self, *},
    Rng,
};
use bevy::{
    asset::RenderAssetUsages,
    image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor},
    math::{vec2, vec3},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use district::sample;
use std::f32::consts::TAU;

#[derive(Resource)]
pub struct Palette(pub [Handle<StandardMaterial>; FINISHES.len()]);

impl Palette {
    pub fn new(images: &mut Assets<Image>, materials: &mut Assets<StandardMaterial>) -> Self {
        let leaves = images.add(foliage(true));
        let mut make = |kind| {
            let mut surface = StandardMaterial {
                perceptual_roughness: 0.86,
                ..default()
            };
            match kind {
                Leaf | Herb | Evergreen => {
                    surface.base_color_texture = Some(if kind == Herb {
                        images.add(foliage(false))
                    } else {
                        leaves.clone()
                    });
                    surface.alpha_mode = AlphaMode::Mask(0.38);
                    surface.cull_mode = None;
                    surface.reflectance = 0.24;
                    surface.double_sided = false;
                }
                Pond => {
                    surface.base_color_texture = Some(images.add(ground_cover(true)));
                    surface.normal_map_texture = Some(images.add(surface_maps(Water).1));
                    surface.alpha_mode = AlphaMode::Blend;
                    surface.perceptual_roughness = 0.14;
                    surface.metallic = 0.12;
                    surface.reflectance = 0.65;
                }
                Moss => {
                    surface.base_color_texture = Some(images.add(ground_cover(false)));
                    surface.alpha_mode = AlphaMode::Mask(0.46);
                    surface.reflectance = 0.14;
                }
                Shade => {
                    surface.base_color_texture = Some(images.add(radial()));
                    surface.alpha_mode = AlphaMode::Blend;
                    surface.unlit = true;
                }
                Glass | Pane => {
                    surface.metallic = 0.22;
                    surface.perceptual_roughness = 0.21;
                    surface.reflectance = 0.64;
                    if kind == Pane {
                        surface.alpha_mode = AlphaMode::Blend;
                        surface.base_color = Color::WHITE.with_alpha(0.29);
                        surface.cull_mode = None;
                    }
                }
                Sign => {
                    surface.perceptual_roughness = 0.67;
                }
                _ => {
                    let (map, normal) = surface_maps(kind);
                    surface.base_color_texture = Some(images.add(map));
                    surface.normal_map_texture = Some(images.add(normal));
                    if kind == Metal {
                        surface.metallic = 0.39;
                        surface.perceptual_roughness = 0.5;
                    } else if kind == Water {
                        surface.metallic = 0.19;
                        surface.reflectance = 0.75;
                        surface.perceptual_roughness = 0.17;
                    }
                }
            }
            materials.add(surface)
        };
        Self(FINISHES.map(&mut make))
    }
    pub fn handle(&self, f: Finish) -> Handle<StandardMaterial> {
        self.0[f as usize].clone()
    }
}

fn image(size: usize, pixels: Vec<u8>, normal: bool, cutout: bool) -> Image {
    let extent = Extent3d {
        width: size as u32,
        height: size as u32,
        depth_or_array_layers: 1,
    };
    let fmt = if normal {
        TextureFormat::Rgba8Unorm
    } else {
        TextureFormat::Rgba8UnormSrgb
    };
    let mut im = Image::new(
        extent,
        TextureDimension::D2,
        pixels,
        fmt,
        RenderAssetUsages::RENDER_WORLD,
    );
    let mut sampler = ImageSamplerDescriptor::linear();
    if !cutout {
        sampler.set_address_mode(ImageAddressMode::Repeat);
    }
    sampler.set_anisotropic_filter(if cutout { 1 } else { 4 });
    im.sampler = ImageSampler::Descriptor(sampler);
    let data = im.data.as_mut().unwrap();
    let mut s = size;
    let mut offset = 0;
    while s > 1 {
        for y in (0..s).step_by(2) {
            for x in (0..s).step_by(2) {
                let i = offset + (y * s + x) * 4;
                let ids = [i, i + 4, i + 4 * s, i + 4 * s + 4];
                let mut total = [0; 4];
                for p in ids {
                    for k in 0..4 {
                        total[k] += data[p + k] as u32;
                    }
                }
                // Keep the density of tiny leaves as cards recede.
                if cutout {
                    total[3] = (total[3] * 112 / 100).min(1020);
                }
                data.extend(total.map(|v| (v / 4) as u8));
            }
        }
        im.texture_descriptor.mip_level_count += 1;
        offset += s * s * 4;
        s /= 2;
    }
    im
}

fn noise(p: Vec2, tiles: u32) -> f32 {
    let v = p * tiles as f32;
    let base = v.floor().as_uvec2();
    let f = v - v.floor();
    let t = f * f * (3. - 2. * f);
    let n = |x: u32, y: u32| {
        sample(u64::from((base.x + x) % tiles) + 1373 * u64::from((base.y + y) % tiles))
    };
    let a = n(0, 0).lerp(n(1, 0), t.x);
    let b = n(0, 1).lerp(n(1, 1), t.x);
    a.lerp(b, t.y)
}

fn surface_maps(kind: Finish) -> (Image, Image) {
    let s = if matches!(kind, Brick | Road) {
        512
    } else {
        256
    };
    let mut pixels = Vec::with_capacity(s * s * 4);
    let mut heights = Vec::with_capacity(s * s);
    for y in 0..s {
        for x in 0..s {
            let p = vec2(x as f32 + 0.5, y as f32 + 0.5) / s as f32;
            let grain = sample((x + y * s) as u64) - 0.5;
            let spots = noise(p, 5) * 0.58 + noise(p, 16) * 0.24 + noise(p, 42) * 0.18;
            let wear = noise(p, 128);
            let (value, height) = match kind {
                Brick => {
                    let row = (p.y * 24.).floor();
                    let offset = (row % 2.) * 0.5;
                    let a = p.x * 10. + offset + 0.022 * (wear - 0.5);
                    let b = p.y * 24. + 0.054 * (noise(p, 64) - 0.5);
                    let seam = ((a.fract() - 0.5).abs() * 2. - 0.91)
                        .max(((b.fract() - 0.5).abs() * 2. - 0.78) * 0.48);
                    let mortar = (0.6 + seam * 11.).clamp(0., 1.);
                    let kiln = sample((a.floor() as u64) % 10 + 31 * row as u64);
                    let r = 0.61 + 0.21 * kiln + spots * 0.24 + grain * 0.09;
                    (
                        r.lerp(0.57 + wear * 0.26, mortar),
                        0.03 * grain + 0.055 * wear - 0.31 * mortar,
                    )
                }
                Road => {
                    let pit = (wear - 0.8).max(0.);
                    (
                        0.68 + 0.31 * spots + 0.23 * grain + 0.11 * wear - pit * 1.3,
                        0.11 * grain + 0.05 * wear - pit,
                    )
                }
                Water => {
                    let riffle = noise(vec2(p.x, p.y * 5.), 19);
                    (
                        0.87 + 0.18 * spots,
                        0.11 * riffle + 0.14 * noise(p, 30) + grain * 0.018,
                    )
                }
                Metal => {
                    let streak = noise(vec2(p.x * 8., p.y), 12);
                    (
                        0.76 + 0.2 * spots + 0.07 * grain + 0.08 * streak,
                        0.016 * grain + 0.02 * streak,
                    )
                }
                _ => (
                    0.73 + 0.28 * spots + grain * 0.13 + wear * 0.09,
                    0.05 * grain + 0.053 * wear + 0.07 * spots,
                ),
            };
            let v = (value * 255.) as u8;
            pixels.extend([v, v, v, 255]);
            heights.push(height);
        }
    }
    let mut normals = Vec::with_capacity(s * s * 4);
    for y in 0..s {
        for x in 0..s {
            let at = |u: usize, v: usize| heights[(v % s) * s + u % s];
            let dx = at(x + s - 1, y) - at(x + 1, y);
            let dy = at(x, y + s - 1) - at(x, y + 1);
            let n = (vec3(dx, dy, 1.).normalize() + Vec3::ONE) * 127.5;
            normals.extend([n.x as u8, n.y as u8, n.z as u8, 255]);
        }
    }
    (
        image(s, pixels, false, false),
        image(s, normals, true, false),
    )
}

/// An irregular mat of soil and moss. Its alpha-tested edge avoids sorting
/// several thousand overlapping translucent decals across block boundaries.
fn ground_cover(water: bool) -> Image {
    const S: usize = 256;
    let mut data = Vec::with_capacity(S * S * 4);
    for y in 0..S {
        for x in 0..S {
            let p = vec2(x as f32 + 0.5, y as f32 + 0.5) / S as f32;
            let edge = 1. - (p * 2. - Vec2::ONE).length();
            let wet = noise(p, 7);
            let clump = noise(p, 23);
            let twig = noise(p, 76);
            let grain = sample((x + y * S) as u64);
            let density = edge
                + (wet - 0.5) * 0.56
                + (clump - 0.5) * 0.38
                + (twig - 0.5) * 0.25
                + (grain - 0.5) * 0.29;
            let alpha = (0.5 + 6. * (density - 0.22)).clamp(0., 1.) * (edge * 20.).clamp(0., 1.);
            if water {
                let meniscus = (0.5
                    + 4.3
                        * (edge + 0.57 * (wet - 0.5) + 0.24 * (clump - 0.5) + 0.06 * (twig - 0.5)
                            - 0.29))
                    .clamp(0., 1.);
                let a = (225. * meniscus * (10. * edge).clamp(0., 1.)) as u8;
                let c = (205. + 29. * wet + 12. * clump) as u8;
                data.extend([c, c, c, a]);
                continue;
            }
            let value = 103. + wet * 44. + clump * 49. + twig * 35. + grain * 54.;
            data.extend([
                (value + 19. * wet) as u8,
                value as u8,
                (value * 0.9) as u8,
                (255. * alpha) as u8,
            ]);
        }
    }
    image(S, data, false, true)
}

fn radial() -> Image {
    let mut pixels = Vec::new();
    for y in 0..64 {
        for x in 0..64 {
            let p = vec2(x as f32 - 31.5, y as f32 - 31.5) / 31.5;
            let a = (1. - p.length_squared()).max(0.).powi(2);
            pixels.extend([255, 255, 255, (255. * a) as u8]);
        }
    }
    image(64, pixels, false, true)
}

const SIDE: usize = 512;
struct Brush {
    pixels: Vec<u8>,
    offset: Vec2,
}
impl Brush {
    /// Elliptical strokes in local pixel coordinates.
    fn stroke(&mut self, a: Vec2, b: Vec2, r: f32, tone: f32) {
        let p = (a + b) * 0.5 + self.offset;
        let v = b - a;
        let t = v.normalize_or_zero();
        let j = vec2(t.y, -t.x);
        let h = (0.5 * v.length()).max(0.5);
        let size = v.abs() * 0.5 + Vec2::splat(r + 1.);
        let lo = (p - size).max(Vec2::ZERO).as_uvec2();
        let hi = (p + size).min(Vec2::splat(SIDE as f32)).as_uvec2();
        for y in lo.y..hi.y {
            for x in lo.x..hi.x {
                let d = vec2(x as f32, y as f32) - p;
                let u = d.dot(t) / h;
                let w = d.dot(j) / r;
                if u * u + w * w < 1. {
                    let i = (y as usize * SIDE + x as usize) * 4;
                    let n = (tone * (1. - 0.11 * w - 0.06 * u.abs())) as u8;
                    let opacity = (117. + tone * 0.61) as u8;
                    self.pixels[i..i + 4].copy_from_slice(&[n, n, n, opacity]);
                }
            }
        }
    }
    fn spray(&mut self, rng: &mut Rng, p: Vec2, r: f32, count: usize) {
        for _ in 0..count {
            let theta = rng.range(0., TAU);
            let (s, c) = theta.sin_cos();
            let a = p + vec2(c, s) * (rng.f().sqrt() * r);
            let (s, c) = (theta + rng.range(-1., 1.)).sin_cos();
            let b = a + vec2(c, s) * rng.range(8., 20.);
            self.stroke(a, b, rng.range(2., 6.), rng.range(138., 260.));
        }
    }
}
fn foliage(tree: bool) -> Image {
    let mut brush = Brush {
        pixels: [200u8, 200, 200, 0].repeat(SIDE * SIDE),
        offset: Vec2::ZERO,
    };
    let mut rng = Rng(948);
    if tree {
        // Irregular crown with light gaps and sprays projecting past its perimeter.
        for i in 0..23 {
            let p = vec2(256., 256.);
            let (s, c) = (i as f32 * 2.39996).sin_cos();
            let q = p + vec2(c, s) * rng.range(30., 177.);
            brush.stroke(p, q, 2.4, 96.);
            brush.spray(&mut rng, q, 62., 91);
            for _ in 0..3 {
                let tilt = rng.range(0., TAU);
                let (sn, cs) = tilt.sin_cos();
                let r = (q + vec2(cs, sn) * 68.).clamp(Vec2::splat(40.), Vec2::splat(472.));
                brush.stroke(q, r, 1.65, 89.);
                brush.spray(&mut rng, r, 23., 23);
            }
        }
    } else {
        for i in 0..56 {
            let p = vec2(rng.range(44., 201.), 253.);
            let q = vec2(
                (p.x + rng.range(-66., 66.)).clamp(6., 247.),
                rng.range(22., 194.),
            );
            let m = vec2(p.x * 0.7 + q.x * 0.3, p.y * 0.4 + q.y * 0.6);
            let k = rng.range(147., 261.);
            brush.stroke(p, m, 1.86, k * 0.82);
            brush.stroke(m + (p - m) * 0.31, q, rng.range(0.75, 2.1), k);
            if i % 7 == 0 {
                brush.stroke(q, q + (q - m).normalize_or_zero() * 15., 2.5, 255.);
            }
        }
        brush.offset = vec2(256., 0.);
        for i in 0..13 {
            let p = vec2(128., 247.);
            let q = vec2(49. + (i % 5) as f32 * 39., rng.range(51., 184.));
            brush.stroke(p, q, 2., 142.);
            brush.spray(&mut rng, q, 27., 43);
        }
        brush.offset = vec2(0., 256.);
        for i in 0..7 {
            let a = vec2(128., 246.);
            let b = vec2(28. + i as f32 * 33., rng.range(30., 124.));
            brush.stroke(a, b, 1.7, 152.);
            for k in 1..=8 {
                let p = a.lerp(b, k as f32 / 9.);
                let m = (b - a).normalize();
                let r = vec2(m.y, -m.x);
                let len = 38. - k as f32 * 2.2;
                for sign in [-1., 1.] {
                    brush.stroke(
                        p,
                        p + (r * sign + m * 0.65) * len,
                        4.,
                        rng.range(151., 255.),
                    );
                }
            }
        }
        brush.offset = vec2(256., 256.);
        for i in 0..11 {
            let (s, c) = (TAU * i as f32 / 11.).sin_cos();
            let p = vec2(128., 128.) + vec2(c, s) * rng.range(26., 76.);
            brush.spray(&mut rng, p, 32., 46);
        }
    }
    image(SIDE, brush.pixels, false, true)
}
