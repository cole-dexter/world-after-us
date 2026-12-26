//! Embedded surface scans, procedural water and cutouts, filtered mip chains.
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
                    surface.alpha_mode = AlphaMode::Mask(if kind == Herb { 0.38 } else { 0.47 });
                    surface.cull_mode = None;
                    surface.reflectance = 0.24;
                    surface.double_sided = false;
                }
                Pond => {
                    surface.base_color_texture = Some(images.add(ground_cover()));
                    surface.normal_map_texture = Some(images.add(surface_maps(Water).1));
                    surface.alpha_mode = AlphaMode::Blend;
                    surface.perceptual_roughness = 0.14;
                    surface.metallic = 0.12;
                    surface.reflectance = 0.65;
                }
                Snow => {
                    surface.base_color_texture = Some(images.add(ground_cover()));
                    surface.alpha_mode = AlphaMode::Mask(0.5);
                    surface.perceptual_roughness = 0.88;
                    surface.reflectance = 0.36;
                }
                Shade => {
                    surface.base_color_texture = Some(images.add(radial()));
                    surface.alpha_mode = AlphaMode::Blend;
                    surface.unlit = true;
                }
                Glass | Pane => {
                    surface.metallic = 0.32;
                    surface.perceptual_roughness = 0.104;
                    surface.reflectance = 0.73;
                    if kind == Pane {
                        surface.alpha_mode = AlphaMode::Blend;
                        surface.base_color = Color::WHITE.with_alpha(0.36);
                        surface.cull_mode = None;
                    }
                }
                Stone | Road | Bark | Brick | Moss => {
                    if kind == Moss {
                        surface.alpha_mode = AlphaMode::Mask(0.46);
                        surface.reflectance = 0.18;
                    }
                    let [albedo, normals, roughness] = scan(kind);
                    surface.base_color_texture = Some(images.add(albedo));
                    surface.normal_map_texture = Some(images.add(normals));
                    surface.metallic_roughness_texture = Some(images.add(roughness));
                    surface.perceptual_roughness = 1.;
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
                    total[3] = (total[3] * 103 / 100).min(1020);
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
    let s = 256;
    let mut pixels = Vec::with_capacity(s * s * 4);
    let mut heights = Vec::with_capacity(s * s);
    for y in 0..s {
        for x in 0..s {
            let p = vec2(x as f32 + 0.5, y as f32 + 0.5) / s as f32;
            let grain = sample((x + y * s) as u64) - 0.5;
            let spots = noise(p, 5) * 0.58 + noise(p, 16) * 0.24 + noise(p, 42) * 0.18;
            let wear = noise(p, 128);
            let (value, height) = match kind {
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

// Shared edge profile for standing water, snow and leaf litter.
fn ground_cover() -> Image {
    const S: usize = 256;
    let mut data = Vec::with_capacity(S * S * 4);
    for y in 0..S {
        for x in 0..S {
            let p = vec2(x as f32 + 0.5, y as f32 + 0.5) / S as f32;
            let edge = 1. - (p * 2. - Vec2::ONE).length();
            let wet = noise(p, 7);
            let clump = noise(p, 23);
            let twig = noise(p, 76);
            let meniscus = (0.5
                + 4.3
                    * (edge + 0.57 * (wet - 0.5) + 0.24 * (clump - 0.5) + 0.06 * (twig - 0.5)
                        - 0.29))
                .clamp(0., 1.);
            let a = (225. * meniscus * (10. * edge).clamp(0., 1.)) as u8;
            let c = (205. + 29. * wet + 12. * clump) as u8;
            data.extend([c, c, c, a]);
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
                let leaf = r > 2.2 && tone > 100.;
                // Pointed lamina, serrated silhouette, and a pale midrib.
                let edge = if leaf {
                    0.92 - 0.16 * u.abs() + 0.08 * (u * 22.).sin()
                } else {
                    1.
                };
                if u * u + w * w < edge {
                    let i = (y as usize * SIDE + x as usize) * 4;
                    let vein = if leaf && w.abs() < 0.11 { 0.19 } else { 0. };
                    let n = (tone * (1. + vein - 0.21 * w - 0.09 * u.abs())) as u8;
                    let opacity = (117. + tone * 0.61) as u8;
                    self.pixels[i..i + 4].copy_from_slice(&[
                        n,
                        n,
                        if leaf { n.saturating_sub(18) } else { n },
                        opacity,
                    ]);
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
            self.stroke(a, b, rng.range(2.5, 6.6), rng.range(138., 260.));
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
        // Terminal twigs with alternating petioles. Gaps between sprays
        // let sun through the canopy and break up distant silhouettes.
        for i in 0..14 {
            let p = vec2(256., 256.);
            let (s, c) = (i as f32 * 2.39996).sin_cos();
            let dir = vec2(c, s);
            let perp = vec2(s, -c);
            let reach = rng.range(122., 229.);
            let q = p + dir * reach;
            brush.stroke(p, q, 2.2, 92.);
            for k in 0..7 {
                let u = 0.23 + 0.117 * k as f32;
                let a = p.lerp(q, u);
                let sign = if k % 2 == 0 { -1. } else { 1. };
                let b = (a
                    + perp * sign * (1.2 - u) * rng.range(31., 112.)
                    + dir * rng.range(12., 48.))
                .clamp(Vec2::splat(34.), Vec2::splat(478.));
                brush.stroke(a, b, 1.12, 117.);
                let twig = (b - a).normalize_or_zero();
                let side = vec2(twig.y, -twig.x);
                let tone = rng.range(147., 255.);
                for j in 1..=11 {
                    let root = a.lerp(b, j as f32 / 11.);
                    let facing = if j % 2 == 0 { -1. } else { 1. };
                    let end =
                        root + side * (facing * rng.range(7., 20.)) + twig * rng.range(4., 18.);
                    brush.stroke(root, end, rng.range(2.8, 6.8), tone * rng.range(0.76, 1.14));
                }
                brush.spray(&mut rng, b, 19., 7);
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

// The bundled maps include both grayscale and RGB inputs.
pub(crate) fn jpeg(input: &[u8], width: usize, height: usize) -> Vec<u8> {
    use zune_jpeg::{JpegDecoder, zune_core::bytestream::ZCursor};
    let mut reader = JpegDecoder::new(ZCursor::new(input));
    let data = reader.decode().expect("bundled JPEG");
    let info = reader.info().unwrap();
    assert_eq!(
        (usize::from(info.width), usize::from(info.height)),
        (width, height)
    );
    match data.len() / (width * height) {
        1 => data.into_iter().flat_map(|v| [v; 3]).collect(),
        3 => data,
        _ => panic!("unsupported scan format"),
    }
}

fn scan(kind: Finish) -> [Image; 3] {
    const S: usize = 1024;
    macro_rules! maps {
        ($id:literal, $contrast:literal, $strength:literal) => {
            (
                include_bytes!(concat!("../../assets/scans/", $id, "_diff_1k.jpg")).as_slice(),
                include_bytes!(concat!("../../assets/scans/", $id, "_nor_gl_1k.jpg")).as_slice(),
                include_bytes!(concat!("../../assets/scans/", $id, "_rough_1k.jpg")).as_slice(),
                $contrast,
                $strength,
            )
        };
    }
    let (albedo, normals, roughness, contrast, strength) = match kind {
        Moss => maps!("forest_leaves_02", 1.48, 0.94),
        Road => maps!("asphalt_01", 3.61, 1.25),
        Brick => maps!("brick_wall_005", 1.19, 0.96),
        Stone => maps!("concrete_floor_02", 1.02, 2.55),
        Bark => maps!("bark_brown_01", 1.32, 1.05),
        _ => unreachable!(),
    };
    let diffuse = jpeg(albedo, S, S);
    let normal = jpeg(normals, S, S);
    let rough = jpeg(roughness, S, S);
    // Vertex paint supplies the local hue. Centre each channel so
    // the same relief can be reused on limestone and stained render.
    let mut means = Vec3::ZERO;
    let rgb = |v: &[u8]| vec3(v[0] as f32, v[1] as f32, v[2] as f32);
    for p in diffuse.as_chunks::<3>().0.iter().step_by(13) {
        means += rgb(p);
    }
    means /= (S * S).div_ceil(13) as f32;
    let mask = (kind == Moss).then(ground_cover);
    let mut color = Vec::with_capacity(S * S * 4);
    let mut relief = Vec::with_capacity(S * S * 4);
    let mut response = Vec::with_capacity(S * S * 4);
    for i in (0..diffuse.len()).step_by(3) {
        let local = rgb(&diffuse[i..]) - means;
        let luma = local.dot(vec3(0.21, 0.72, 0.07));
        let tint = Vec3::splat(luma).lerp(local, 0.5) * contrast + Vec3::splat(217.);
        let mut alpha = 255;
        if let Some(im) = &mask {
            let x = i / 3 % S;
            let y = i / 3 / S;
            let a = im.data.as_ref().unwrap()[((y / 4) * 256 + x / 4) * 4 + 3];
            alpha = (a as f32 + luma * 0.65) as u8;
        }
        color.extend([tint.x as u8, tint.y as u8, tint.z as u8, alpha]);
        let n = (rgb(&normal[i..]) - Vec3::splat(127.5)) * vec3(strength, strength, 1.);
        let n = (n.normalize_or_zero() + Vec3::ONE) * 127.5;
        relief.extend([n.x as u8, n.y as u8, n.z as u8, 255]);
        // glTF convention. G is perceptual roughness, B is metallic.
        let r = if kind == Stone {
            rough[i].saturating_add(48)
        } else {
            rough[i]
        };
        response.extend([255, r, 0, 255]);
    }
    [
        image(S, color, false, kind == Moss),
        image(S, relief, true, false),
        image(S, response, true, false),
    ]
}
