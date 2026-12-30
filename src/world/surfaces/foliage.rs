//! At startup, resample leaves, pine shoots, grass and fronds from CC0
//! model textures. The same two atlases supply every tree and understory
//! mesh, so a new specimen doesn't mean an extra draw per tree.
use super::super::mesh::Rng;
use super::{image, jpeg};
use bevy::{
    math::{vec2, vec3},
    prelude::*,
};
use std::f32::consts::TAU;

const TILE: usize = 512;
const SIDE: usize = TILE * 2;
const SOURCE: usize = 1024;

struct Sheet {
    rgb: Vec<u8>,
    alpha: Vec<u8>,
}

macro_rules! sheet {
    ($name:literal) => {{
        let read = |bytes: &[u8]| jpeg(bytes, SOURCE, SOURCE);
        Sheet {
            rgb: read(include_bytes!(concat!(
                "../../../assets/scans/foliage/",
                $name,
                "_diff_1k.jpg"
            ))),
            alpha: read(include_bytes!(concat!(
                "../../../assets/scans/foliage/",
                $name,
                "_alpha_1k.jpg"
            ))),
        }
    }};
}

/// Crops avoid unrelated UV islands, including opaque padding. Anchor
/// the petiole at the stem even when the leaf is asymmetric.
struct Specimen<'a> {
    sheet: &'a Sheet,
    origin: Vec2,
    span: Vec2,
    offset: f32,
    reference: Vec3,
}

impl Sheet {
    fn specimen(&self, bounds: [u32; 4], root: f32, reference: Vec3) -> Specimen<'_> {
        let [left, top, right, bottom] = bounds.map(|v| v as f32);
        Specimen {
            sheet: self,
            origin: vec2(left, bottom),
            span: vec2(right - left, top - bottom),
            offset: (root - left) / (right - left),
            reference,
        }
    }
}

struct Brush {
    pixels: Vec<u8>,
    origin: UVec2,
    order: Option<Vec<u8>>,
    rank: u8,
}

fn perp(v: Vec2) -> Vec2 {
    vec2(v.y, -v.x)
}

impl Brush {
    fn select(&mut self, slot: usize) {
        self.origin = UVec2::new((slot % 2) as u32, (slot / 2) as u32) * TILE as u32;
    }

    fn paint(&mut self, x: u32, y: u32, color: Vec3, opacity: f32) {
        let i = (((y + self.origin.y) as usize) * SIDE + (x + self.origin.x) as usize) * 4;
        let alpha = (opacity * 255.) as u8;
        if alpha == 0 || (alpha < self.pixels[i + 3] && alpha < 146) {
            return;
        }
        if let Some(order) = &mut self.order {
            order[i / 4] = self.rank;
        }
        self.pixels[i..i + 4].copy_from_slice(&[
            color.x as u8,
            color.y as u8,
            color.z as u8,
            alpha,
        ]);
    }

    /// Project from stem to tip. Signed width mirrors the individual
    /// leaflet. Average four premultiplied samples per texel to avoid
    /// pulling black borders into needles and serrated leaf edges.
    fn stamp(&mut self, leaf: &Specimen, a: Vec2, b: Vec2, width: f32, tone: f32) {
        let d = b - a;
        if d.length_squared() < 0.0001 {
            return;
        }
        // A release rank per stamped blade, independent of season or view.
        self.rank =
            district::hash((u64::from(a.x.to_bits()) << 32) | u64::from(b.y.to_bits())) as u8;
        let x_axis = perp(d.normalize()) * width;
        let base = a - x_axis * leaf.offset;
        let top = base + d;
        let lo = (base.min(top) + x_axis.min(Vec2::ZERO))
            .max(Vec2::splat(3.))
            .as_uvec2();
        let hi = (base.max(top) + x_axis.max(Vec2::ZERO))
            .ceil()
            .min(Vec2::splat(TILE as f32 - 3.))
            .as_uvec2();
        let u = x_axis / x_axis.length_squared();
        let v = d / d.length_squared();
        let du = vec2(u.x, v.x) * 0.25;
        let dv = vec2(u.y, v.y) * 0.25;
        for y in lo.y..hi.y {
            for x in lo.x..hi.x {
                let delta = vec2(x as f32 + 0.5, y as f32 + 0.5) - base;
                let uv = vec2(delta.dot(u), delta.dot(v));
                let mut rgb = Vec3::ZERO;
                let mut alpha = 0.;
                for p in [uv - du - dv, uv + du - dv, uv - du + dv, uv + du + dv] {
                    if p.min_element() < 0. || p.max_element() >= 1. {
                        continue;
                    }
                    let at = (leaf.origin + p * leaf.span).as_uvec2();
                    let i = (at.y as usize * SOURCE + at.x as usize) * 3;
                    let mask = leaf.sheet.alpha[i] as f32 / 255.;
                    let c = &leaf.sheet.rgb[i..];
                    alpha += mask;
                    rgb += vec3(c[0] as f32, c[1] as f32, c[2] as f32) * mask;
                }
                // Ignore weak JPEG ringing in the black matte. Since RGB
                // survives the mip reduction, leave those texels neutral.
                if alpha < 0.44 {
                    continue;
                }
                // The vertex palette supplies chlorophyll and autumn
                // colour. Retain local veins, weathering and hue shifts.
                let local = rgb / alpha - leaf.reference;
                let luma = local.dot(vec3(0.21, 0.72, 0.07));
                let relief = Vec3::splat(luma).lerp(local, 0.63);
                let tint = vec3(1.01, 1., 0.92) * tone + relief * 2.05;
                self.paint(x, y, tint, alpha * 0.25);
            }
        }
    }

    fn stem(&mut self, a: Vec2, b: Vec2, r: f32, shade: f32) {
        self.rank = 244;
        let span = b - a;
        let len = span.length();
        if len < 0.01 {
            return;
        }
        let along = span / len;
        let margin = Vec2::splat(r + 1.);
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
                let width = r.lerp((r * 0.47).max(0.75), u);
                let dist = delta.dot(perp(along));
                let color = vec3(1.15, 0.93, 0.75) * shade * (1. - 0.19 * dist / width);
                self.paint(x, y, color, width + 0.7 - dist.abs());
            }
        }
    }

    fn twig(
        &mut self,
        rng: &mut Rng,
        a: Vec2,
        b: Vec2,
        slot: usize,
        light: f32,
        samples: &[Specimen],
    ) {
        self.stem(a, b, 1.45, light * 0.57);
        let dir = (b - a).normalize_or_zero();
        if slot == 2 {
            self.stamp(&samples[0], a, b + dir * 46., 51., light);
            return;
        }
        let (leaves, len, width) = match slot {
            1 => (10, 43., 13.),
            3 => (7, 39., 23.),
            4 => (8, 34., 23.),
            _ => (7, 41., 20.),
        };
        for j in 0..leaves {
            let t = (j as f32 + rng.range(0.17, 0.87)) / leaves as f32;
            let side = if j % 2 == 0 { 1. } else { -1. };
            let p = a.lerp(b, t);
            let rotate = rng.range(0.51, 1.46) * side;
            let d = dir * rotate.cos() + perp(dir) * rotate.sin();
            let size = (1.13 - 0.24 * t) * rng.range(0.72, 1.18);
            let q = p + d * len * size;
            let tone = light * (0.73 + 0.59 * rng.f().powi(2));
            self.stamp(&samples[j % samples.len()], p, q, width * size * side, tone);
        }
    }
    /// Four branching habits, with narrower drooping willow blades and
    /// dense combs of evergreen needles alongside two broadleaf varieties.
    fn shoot(&mut self, rng: &mut Rng, slot: usize, samples: &[Specimen]) {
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
                self.twig(rng, start, end, slot, light * (0.91 + t * 0.19), samples);
            }
        }
        self.twig(rng, point(0.83), tip, slot, 232., samples);
    }

    fn meadow(&mut self, rng: &mut Rng) {
        self.select(0);
        let grass = sheet!("grass_medium_01");
        let tufts = [
            grass.specimen([192, 759, 497, 905], 336., vec3(78., 86., 37.)),
            grass.specimen([601, 771, 813, 878], 710., vec3(82., 86., 42.)),
        ];
        // Tall blades sit behind two shorter, outward-leaning clumps.
        for (index, (x, lean, height, width, tone)) in [
            (241., -6., 367., 425., 165.),
            (182., -44., 229., 278., 199.),
            (331., 22., 206., -298., 189.),
        ]
        .into_iter()
        .enumerate()
        {
            self.stamp(
                &tufts[index % 2],
                vec2(x, 506.),
                vec2(x + lean, 506. - height),
                width,
                tone,
            );
        }
        // The panicle at the top right of the source grows from a
        // stalk which emerges near its left edge. Mirror some culms.
        let plume = grass.specimen([935, 16, 1008, 222], 947., vec3(114., 115., 89.));
        for i in 0..8 {
            let p = vec2(rng.range(110., 399.), 506.);
            let tip = p + vec2(rng.range(-72., 72.), rng.range(-477., -355.));
            let neck = p.lerp(tip, rng.range(0.59, 0.72));
            self.stem(p, neck, 1.51, 172.);
            let width = rng.range(44., 66.) * if i % 2 == 0 { 1. } else { -1. };
            self.stamp(&plume, neck, tip, width, 219.);
        }
    }

    fn fern(&mut self, rng: &mut Rng) {
        self.select(2);
        let fern = sheet!("fern_02");
        let fronds = [
            fern.specimen([85, 108, 245, 972], 172., vec3(66., 80., 31.)),
            fern.specimen([314, 20, 474, 784], 418., vec3(72., 87., 36.)),
            fern.specimen([517, 517, 653, 990], 591., vec3(76., 96., 26.)),
        ];
        for j in 0..11 {
            let x = j as f32 / 5. - 1.;
            let root = vec2(255. + x * 28., 506.);
            let h = (1. - 0.63 * x.abs()) * rng.range(364., 465.);
            let tip = root + vec2(186. * x, -h);
            let width = rng.range(71., 104.) * if j % 2 == 0 { 1. } else { -1. };
            let light = rng.range(159., 229.);
            self.stamp(&fronds[j % 3], root, tip, width, light);
        }
    }

    fn shrub(&mut self, rng: &mut Rng, bush: bool, samples: &[Specimen]) {
        self.select(if bush { 1 } else { 3 });
        let root = if bush {
            vec2(256., 503.)
        } else {
            Vec2::splat(256.)
        };
        let shoots = if bush { 17 } else { 12 };
        for j in 0..shoots {
            let (s, c) = (TAU * j as f32 / shoots as f32).sin_cos();
            let b = if bush {
                vec2(rng.range(87., 425.), rng.range(63., 344.))
            } else {
                root + vec2(c, s) * rng.range(72., 208.)
            };
            self.stem(root, b, 2.74, 119.);
            let forks = if bush { 5 } else { 4 };
            for k in 1..=forks {
                let p = root.lerp(b, k as f32 / forks as f32);
                let (s, c) = rng.range(0., TAU).sin_cos();
                let q = (p + vec2(c, s) * 79.).clamp(Vec2::splat(52.), Vec2::splat(460.));
                self.twig(rng, p, q, 4, 184., samples);
            }
        }
    }
}

pub(super) fn foliage(tree: bool) -> Image {
    let mut brush = Brush {
        pixels: [198u8, 200, 184, 0].repeat(SIDE * SIDE),
        origin: UVec2::ZERO,
        rank: 0,
        order: tree.then(|| vec![0; SIDE * SIDE]),
    };
    let mut rng = Rng(948);
    let shrub = sheet!("shrub_01");
    let heart = [
        shrub.specimen([434, 0, 711, 373], 602., vec3(110., 137., 57.)),
        shrub.specimen([55, 76, 208, 306], 144., vec3(155., 147., 57.)),
    ];
    if tree {
        {
            let tree = sheet!("island_tree_01_leaves");
            let blades = [
                tree.specimen([15, 16, 156, 410], 96., vec3(84., 99., 32.)),
                tree.specimen([163, 16, 350, 401], 282., vec3(66., 81., 24.)),
                tree.specimen([520, 40, 673, 371], 610., vec3(83., 93., 28.)),
            ];
            for slot in [0, 1] {
                brush.select(slot);
                brush.shoot(&mut rng, slot, &blades);
            }
        }
        let pine = sheet!("pine_tree_01_twig");
        let twig = pine.specimen([31, 38, 228, 350], 136., vec3(81., 80., 53.));
        brush.select(2);
        brush.shoot(&mut rng, 2, &[twig]);
        brush.select(3);
        brush.shoot(&mut rng, 3, &heart);
    } else {
        brush.meadow(&mut rng);
        brush.shrub(&mut rng, true, &heart);
        brush.fern(&mut rng);
        brush.shrub(&mut rng, false, &heart);
    }
    let mut atlas = image(SIDE, brush.pixels, false, true);
    if let Some(order) = brush.order {
        encode_release(atlas.data.as_mut().unwrap(), order);
    }
    atlas
}

// Reuse the alpha test shared by the colour, depth and shadow passes. Encode
// retention only in covered texels after generating all mips. Each coarser
// texel inherits the rank of the strongest child, so averaging does not make
// distant crowns lose all their leaves at the midpoint of the season.
fn encode_release(rgba: &mut [u8], mut order: Vec<u8>) {
    let mut side = SIDE;
    let mut offset = 0;
    while side > 1 {
        let mut next = vec![0; side * side / 4];
        let plane = &mut rgba[offset..offset + 4 * side * side];
        for y in (0..side).step_by(2) {
            for x in (0..side).step_by(2) {
                let i = y * side + x;
                let ids = [i, i + 1, i + side, i + side + 1];
                // Tile 2 is pine. It retains its original optical alpha.
                let strongest = ids.into_iter().max_by_key(|&j| plane[4 * j + 3]).unwrap();
                next[(y / 2) * (side / 2) + x / 2] = order[strongest];
                for j in ids {
                    let a = &mut plane[4 * j + 3];
                    if *a >= 120 && (j / side < side / 2 || j % side >= side / 2) {
                        *a = 121 + (u16::from(order[j]) * 133 / 255) as u8;
                    }
                }
            }
        }
        order = next;
        offset += 4 * side * side;
        side /= 2;
    }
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
            if tile <= 64 || side == SIDE {
                for k in 0..4 {
                    let origin = (k / 2 * side + k % 2) * tile;
                    let mut leaves = 0;
                    let mut retained = 0;
                    for y in 0..tile {
                        for x in 0..tile {
                            let alpha = data[start + (origin + y * side + x) * 4 + 3];
                            leaves += usize::from(alpha >= 120);
                            if k != 2 {
                                assert!(alpha < 255);
                                retained += usize::from(alpha >= 187);
                            }
                        }
                    }
                    if k != 2 {
                        let ratio = retained as f32 / leaves as f32;
                        assert!(
                            (0.1..0.93).contains(&ratio),
                            "tile {k} at {tile}px retains {ratio}"
                        );
                    }
                    if tile > 64 {
                        continue;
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
