//! Height fields and the glTF material sets.
use super::*;

const N: usize = 1024;

/// Poly Haven supplies height with white peaks. Bevy expects depth below
/// the surface. Store scalar data as linear R8, including all mip levels.
pub(super) fn masonry_depth(kind: Finish) -> Option<(Image, f32)> {
    macro_rules! height {
        ($id:literal) => {
            include_bytes!(concat!("../../../assets/scans/", $id, "_disp_1k.jpg")).as_slice()
        };
    }
    let (source, scale, range) = match kind {
        Brick => (height!("brick_wall_005"), 0.011, 1.),
        Ashlar => (height!("stone_brick_wall_001"), 0.009, 2.8),
        Render => (height!("worn_cracked_plaster"), 0.003, 1.6),
        Spall => (height!("plaster_brick_01"), 0.008, 1.),
        _ => return None,
    };
    let heights = jpeg(source, N, N);
    let mut pixels = Vec::with_capacity(N * N * 4);
    for pixel in heights.as_chunks::<3>().0 {
        let depth = (127.5 + (127.5 - pixel[0] as f32) * range) as u8;
        pixels.extend([depth; 4]);
    }
    let mut map = image(N, pixels, true, false);
    map.texture_descriptor.format = TextureFormat::R8Unorm;
    let data = map.data.take().unwrap();
    map.data = Some(data.into_iter().step_by(4).collect());
    Some((map, scale))
}

/// Use the donor UVs with their original albedo, normal and packed
/// occlusion/roughness/metallic maps. The latter two carry linear data.
pub(super) fn object_material(
    kind: Finish,
    mat: &mut StandardMaterial,
    images: &mut Assets<Image>,
) {
    macro_rules! channel {
        ($name:literal,$channel:literal) => {
            include_bytes!(concat!(
                "../../../assets/scans/objects/",
                $name,
                "/textures/",
                $name,
                "_",
                $channel,
                "_1k.jpg"
            ))
            .as_slice()
        };
    }
    macro_rules! set {
        ($name:literal) => {
            [
                channel!($name, "diff"),
                channel!($name, "nor_gl"),
                channel!($name, "arm"),
            ]
        };
    }
    if kind == Stock {
        // Downsample each 1K source into a 512px quadrant, reusing the
        // same material for cabinets, counter tables and pastries.
        let sources = [
            set!("croissant"),
            set!("carrot_cake"),
            set!("Shelf_01"),
            set!("WoodenTable_01"),
        ];
        let mut atlas = |channel: usize| {
            let mut out = vec![255; N * N * 4];
            for (slot, maps) in sources.iter().enumerate() {
                let src = jpeg(maps[channel], N, N);
                let origin = (slot / 2 * N + slot % 2) * N / 2;
                for y in 0..N / 2 {
                    for x in 0..N / 2 {
                        let i = 6 * (y * N + x);
                        let base = 4 * (origin + y * N + x);
                        for c in 0..3 {
                            let p = i + c;
                            let sum = u16::from(src[p])
                                + u16::from(src[p + 3])
                                + u16::from(src[p + 3 * N])
                                + u16::from(src[p + 3 * N + 3]);
                            out[base + c] = (sum / 4) as u8;
                        }
                    }
                }
            }
            images.add(image(N, out, channel != 0, false))
        };
        mat.base_color_texture = Some(atlas(0));
        mat.normal_map_texture = Some(atlas(1));
        let packed = atlas(2);
        mat.occlusion_texture = Some(packed.clone());
        mat.metallic_roughness_texture = Some(packed);
        mat.perceptual_roughness = 1.;
        mat.reflectance = 0.32;
        return;
    }
    let [base, normal, arm] = match kind {
        Rubber => set!("old_tyre"),
        Deadwood => set!("dry_branches_medium_01"),
        _ => unreachable!(),
    };
    let mut add = |bytes: &[u8], linear| {
        let rgb = jpeg(bytes, N, N);
        let mut rgba = Vec::with_capacity(N * N * 4);
        for p in rgb.as_chunks::<3>().0 {
            rgba.extend([p[0], p[1], p[2], 255]);
        }
        images.add(image(N, rgba, linear, false))
    };
    mat.base_color_texture = Some(add(base, false));
    mat.normal_map_texture = Some(add(normal, true));
    let packed = add(arm, true);
    mat.occlusion_texture = Some(packed.clone());
    mat.metallic_roughness_texture = Some(packed);
    mat.perceptual_roughness = 1.;
    mat.reflectance = if kind == Rubber { 0.34 } else { 0.24 };
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn depth_is_linear_and_matches_the_mip_extent() {
        for finish in [Brick, Render, Spall, Ashlar] {
            let (map, scale) = masonry_depth(finish).unwrap();
            assert_eq!(map.texture_descriptor.format, TextureFormat::R8Unorm);
            assert_eq!(map.texture_descriptor.mip_level_count, 11);
            assert!(scale > 0. && scale < 0.02);
            let data = map.data.unwrap();
            assert_eq!(data.len(), (4 * N * N - 1) / 3);
            assert!(data.iter().max().unwrap() - data.iter().min().unwrap() > 80);
        }
        assert!(masonry_depth(Enamel).is_none());
    }
}
