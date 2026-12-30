//! Embedded surface scans, procedural water and cutouts, filtered mip chains.
//! Nothing in this module is read from disk.
use super::mesh::{
    FINISHES,
    Finish::{self, *},
};
use crate::irradiance::{SiteLight, Surface};
use bevy::{
    asset::RenderAssetUsages,
    image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor},
    math::{vec2, vec3},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use district::sample;

#[derive(Resource)]
pub struct Palette {
    pub surfaces: [Handle<Surface>; FINISHES.len()],
    pub crowns: [Handle<Surface>; 5],
}

impl Palette {
    pub fn new(
        images: &mut Assets<Image>,
        materials: &mut Assets<Surface>,
        session: &crate::clock::Session,
    ) -> Self {
        let sky = images.add(crate::irradiance::field(session));
        let leaves = images.add(foliage(true));
        let mut make = |kind| {
            let surface = coating(kind, images, Some(&leaves));
            materials.add(Surface {
                base: surface,
                extension: SiteLight::new(kind, sky.clone()),
            })
        };
        let handles = FINISHES.map(&mut make);
        // Oak and evergreen use the existing palette entries. Maple, birch and
        // willow need individual colour and release timing, sharing one atlas.
        let crowns = std::array::from_fn(|i| match i {
            0 => handles[Leaf as usize].clone(),
            2 => handles[Evergreen as usize].clone(),
            _ => make(Leaf),
        });
        Self {
            surfaces: handles,
            crowns,
        }
    }
    pub fn handle(&self, f: Finish) -> Handle<Surface> {
        self.surfaces[f as usize].clone()
    }
}

/// Read the same measured maps for the raster and still renderers. Only
/// the resident material bank needs to share Bevy handles between species.
pub(crate) fn coating(
    kind: Finish,
    images: &mut Assets<Image>,
    leaves: Option<&Handle<Image>>,
) -> StandardMaterial {
    let mut surface = StandardMaterial {
        perceptual_roughness: 0.86,
        ..default()
    };
    match kind {
        Leaf | Herb | Evergreen => {
            surface.base_color_texture = Some(if kind == Herb {
                images.add(foliage(false))
            } else {
                leaves.cloned().unwrap_or_else(|| images.add(foliage(true)))
            });
            surface.alpha_mode = AlphaMode::Mask(if kind == Herb { 0.38 } else { 0.47 });
            surface.cull_mode = None;
            surface.reflectance = 0.24;
            surface.diffuse_transmission = if kind == Herb { 0.16 } else { 0.26 };
            surface.thickness = 0.001;
            surface.double_sided = false;
        }
        Pond => {
            surface.base_color_texture = Some(images.add(ground_cover()));
            surface.alpha_mode = AlphaMode::Blend;
            surface.perceptual_roughness = 0.14;
            surface.metallic = 0.;
            surface.reflectance = 0.357;
            surface.ior = 1.333;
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
            surface.metallic = 0.;
            surface.perceptual_roughness = 0.104;
            surface.reflectance = 0.51;
            if kind == Pane {
                surface.alpha_mode = AlphaMode::Blend;
                surface.base_color = Color::WHITE.with_alpha(0.36);
                surface.cull_mode = None;
            }
        }
        Rubber | Deadwood | Stock => object_material(kind, &mut surface, images),
        Stone | Road | Bark | Brick | Moss | Render | Ashlar | Spall | Enamel | Oxide | Silt
        | Varnish | Heath | Powder | Scree | Loam => {
            if let Some((depth, scale)) = masonry_depth(kind) {
                surface.depth_map = Some(images.add(depth));
                surface.parallax_depth_scale = scale;
                surface.max_parallax_layer_count = 0.;
            }
            if kind == Varnish {
                surface.clearcoat = 0.38;
                surface.clearcoat_perceptual_roughness = 0.245;
            }
            if kind == Enamel {
                surface.clearcoat = 0.61;
                surface.clearcoat_perceptual_roughness = 0.18;
                surface.metallic = 0.23;
            }
            if matches!(kind, Moss | Loam) {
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
                // Dielectric water. F0 = 0.16 × reflectance² ≈ 0.0204.
                surface.metallic = 0.;
                surface.reflectance = 0.357;
                surface.ior = 1.333;
                surface.perceptual_roughness = 0.17;
            }
        }
    }
    surface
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
                    // Low's static fallback. Integer oblique axes tile
                    // exactly, with no preferred texture row or column.
                    let bent = vec2(p.x + p.y, 1. + 2. * p.y - p.x);
                    let cross = vec2(2. * p.x + p.y, p.x + 2. * p.y);
                    (
                        0.951 + 0.068 * spots,
                        0.056 * noise(bent, 27) + 0.046 * noise(cross, 39),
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

mod foliage;
use foliage::foliage;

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

mod relief;
use relief::{masonry_depth, object_material};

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
        Varnish => maps!("red_oak_veneer", 2.7, 0.77),
        Silt => maps!("brown_mud", 1.86, 0.94),
        Powder => maps!("snow_02", 0.91, 0.57),
        Loam => maps!("mud_forest", 1.71, 0.87),
        Scree => maps!("rubble", 1.48, 1.03),
        Heath => maps!("aerial_grass_rock", 1.98, 1.04),
        Render => maps!("worn_cracked_plaster", 0.93, 0.88),
        Ashlar => maps!("stone_brick_wall_001", 2.15, 1.17),
        Spall => maps!("plaster_brick_01", 1.0, 1.12),
        Enamel => maps!("green_metal_rust", 3.1, 0.42),
        Oxide => maps!("rusty_metal_02", 1.0, 1.13),
        Moss => maps!("forest_leaves_02", 1.48, 0.94),
        Road => maps!("asphalt_01", 3.61, 1.25),
        Brick => maps!("brick_wall_005", 1.19, 0.96),
        Stone => maps!("concrete_floor_02", 1.02, 2.55),
        Bark => maps!("bark_brown_01", 1.64, 1.26),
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
    let mask = matches!(kind, Moss | Loam).then(ground_cover);
    let mut color = Vec::with_capacity(S * S * 4);
    let mut relief = Vec::with_capacity(S * S * 4);
    let mut response = Vec::with_capacity(S * S * 4);
    for i in (0..diffuse.len()).step_by(3) {
        let local = rgb(&diffuse[i..]) - means;
        let luma = local.dot(vec3(0.21, 0.72, 0.07));
        let tint = match kind {
            // Preserve the moss line and exposed brick colour.
            Spall => rgb(&diffuse[i..]) * vec3(1.31, 1.32, 1.56) + Vec3::splat(17.),
            Oxide => rgb(&diffuse[i..]) * vec3(0.83, 0.66, 0.71),
            // Keep the original scratches and streaks on a neutral base.
            Enamel => Vec3::splat(234. + luma * contrast),
            _ => Vec3::splat(luma).lerp(local, 0.5) * contrast + Vec3::splat(217.),
        };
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
        let r = match kind {
            Stone => rough[i].saturating_add(48),
            Enamel => rough[i].saturating_sub(45).max(50),
            Varnish => rough[i].clamp(81, 174),
            Heath => rough[i].max(152),
            Powder => rough[i].max(193),
            Scree => rough[i].max(153),
            Oxide => rough[i].saturating_add(84),
            _ => rough[i],
        };
        response.extend([255, r, if kind == Enamel { 255 } else { 0 }, 255]);
    }
    [
        image(S, color, false, matches!(kind, Moss | Loam)),
        image(S, relief, true, false),
        image(S, response, true, false),
    ]
}
