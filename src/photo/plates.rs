//! First-hit debugging views. All channels describe the very same centre
//! ray. Neither jitter, lens blur, display transform nor denoising applies.
use super::{Engine, Progress, save, work};
use crate::world::{FINISHES, Finish};
use bevy::math::Vec3;
use image::{Rgb, RgbImage};
use std::{
    io::{self, Write},
    path::Path,
};

// Distinct sRGB swatches. These are object labels, not reflectances.
fn colour(kind: Finish) -> [u8; 3] {
    const PALETTE: [u32; FINISHES.len()] = [
        0xaba4a4, 0xc45e50, 0x434b5a, 0x665bca, 0x62bbc5, 0x095883, 0xd671fd, 0xedd5b9, 0x74cf68,
        0xc3d447, 0x98b537, 0x55dcff, 0x18633a, 0xe690b9, 0x482e34, 0x99bcd3, 0xed766d, 0x9a6a9b,
        0x636b79, 0xf3c433, 0xbf4120, 0xa8336d, 0x7c5552, 0xf7994b, 0xa433eb, 0xbc9658, 0x3e8135,
        0xffffff, 0xe9bda8, 0x8e561c,
    ];
    let [_, r, g, b] = PALETTE[kind as usize].to_be_bytes();
    [r, g, b]
}

fn unit(v: Vec3) -> [u8; 3] {
    v.to_array().map(|q| (q.clamp(0., 1.) * 255.).round() as u8)
}

const OUTPUTS: [&str; 7] = [
    "finish",
    "base_linear",
    "normal",
    "face",
    "rough_metal_opacity",
    "range_mm",
    "range_log",
];
type Pixel = [[u8; 3]; OUTPUTS.len()];

fn read(engine: &Engine, x: u32, y: u32) -> Pixel {
    let ray = engine.lens.chief(x, y);
    let Some(hit) = engine.district.hit(&engine.library, ray) else {
        return [[0; 3]; OUTPUTS.len()];
    };
    let s = engine.district.surface(ray, hit);
    let mat = engine
        .library
        .evaluate(&s, ray.d, hit.d * engine.lens.unit * 0.53);
    let range = (hit.d * 1000.).round().clamp(1., 16777215.) as u32;
    let [_, r, g, b] = range.to_be_bytes();
    let normal = |v| unit(v * 0.5 + Vec3::splat(0.5));
    [
        colour(s.kind),
        unit(mat.albedo),
        normal(mat.normal),
        normal(s.face),
        unit(Vec3::new(mat.rough, mat.metal, s.opacity)),
        [r, g, b],
        unit(Vec3::splat((hit.d + 1.).log2() * 0.1)),
    ]
}

pub(super) fn inspect(
    engine: &Engine,
    dir: &Path,
    progress: &Progress,
    workers: usize,
) -> io::Result<()> {
    std::fs::create_dir(dir)?;
    let (w, h) = (engine.settings.width, engine.settings.height);
    let lines = work(h as usize, workers, &progress.stop, |row| {
        (0..w)
            .map(|x| read(engine, x, row as u32))
            .collect::<Vec<_>>()
    })
    .ok_or_else(|| io::Error::new(io::ErrorKind::Interrupted, "Inspection cancelled"))?;
    for (id, name) in OUTPUTS.iter().enumerate() {
        let image = RgbImage::from_fn(w, h, |x, y| Rgb(lines[y as usize][x as usize][id]));
        save(&dir.join(format!("{name}.png")), image)?;
    }
    let mut file = std::fs::File::create_new(dir.join("legend.csv"))?;
    writeln!(file, "finish,r,g,b\nSky,0,0,0")?;
    for kind in FINISHES {
        let [r, g, b] = colour(kind);
        writeln!(file, "{kind:?},{r},{g},{b}")?;
    }
    file.sync_all()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finish_labels_are_unique_and_black_is_reserved_for_sky() {
        let mut known = std::collections::BTreeSet::from([[0; 3]]);
        for kind in FINISHES {
            assert!(known.insert(colour(kind)));
        }
    }
}
