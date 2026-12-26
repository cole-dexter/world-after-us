//! A shallow fan of fines follows the loss of masonry. Fragment meshes
//! sample the coarse inventory and cease protruding as it weathers down.
use super::*;
use crate::world::streets::lift;
use district::mineral_kg;
use std::f32::consts::TAU;

pub(super) fn build(m: &mut Canvas, s: Scene) {
    for (id, lot) in s
        .map
        .lots
        .iter()
        .enumerate()
        .filter(|(_, l)| l.block == s.block)
    {
        for (k, b) in s.state.buildings[id].iter().enumerate() {
            if b.levels != 0 {
                continue;
            }
            let [x, z] = lot.bay_center(k);
            let w = b.weathering;
            let total = mineral_kg(lot) * lot.floors as f32;
            let coarse = (w.rubble_kg / total).min(1.);
            let fine = (w.fines_kg / total).min(1.);
            let cover = s.state.remains[lot.roof[k]].cover_mm;
            let exposed = (1. - cover / 320.).max(0.);
            // A share of the mineral deposit forms visible relief. Most
            // of the mass remains within voids or below the rooting layer.
            let rise = (0.29 * coarse + 0.115 * fine) * exposed;
            if rise < 0.025 || (s.far() && rise < 0.135) {
                continue;
            }
            let key = lot.key ^ (k as u64 * 313);
            let mut rng = Rng(district::hash(key));
            let center = vec3(x, C + lift(s, x, z), z);
            let moss = s.state.cells[lot.roof[k]].litter;
            let tint = ink(0x8f8176)
                .lerp(ink(0x706047), fine)
                .lerp(ink(0x575536), moss)
                * rng.range(0.81, 1.18);
            let top = center + Vec3::Y * rise;
            let mut inner = [Vec3::ZERO; 10];
            let mut outer = inner;
            for j in 0..10 {
                let (sn, cs) = (TAU * j as f32 / 10.).sin_cos();
                let ray = vec3(lot.w * cs, 0., -lot.d * sn);
                outer[j] = center + ray * rng.range(0.39, 0.51) - Vec3::Y * 0.079;
                inner[j] =
                    center + ray * rng.range(0.2, 0.29) + Vec3::Y * rise * rng.range(0.49, 1.06);
            }
            for j in 0..10 {
                // Drawing an extra flake at close range must never shift
                // another rock as the camera moves or a chip is buried.
                let mut rng = Rng(district::hash(key ^ ((j + 1) as u64 * 713)));
                let n = (j + 1) % 10;
                m.gradient(
                    Road,
                    [outer[j], outer[n], inner[n], inner[j]],
                    [tint * 0.51, tint * 0.51, tint, tint],
                );
                m.tri(Road, inner[j], inner[n], top, tint * rng.range(0.92, 1.09));
                let size = rng.range(0.17, 0.69) * coarse * exposed;
                if s.far() || size < 0.062 || (!s.near() && size < 0.23) {
                    continue;
                }
                let q = inner[j].lerp(top, rng.range(-0.03, 0.7)) - Vec3::Y * (size * 0.118);
                mineral(
                    m,
                    q,
                    size,
                    key ^ (j as u64 * 151),
                    tint * rng.range(0.63, 1.29),
                );
                if s.near() {
                    // Flakes at the edges retain a trace of the brick tint.
                    for _ in 0..3 {
                        let p = inner[j].lerp(outer[j], rng.range(0.07, 0.52));
                        let chip = rng.range(0.07, 0.25) * size;
                        mineral(m, p, chip, rng.0, ink(0x9c6c51).lerp(tint, fine));
                    }
                }
            }
        }
    }
}

/// Two intact sawn sides meet torn facets where a deck split. A nonuniform
/// broken arris keeps neighbouring fragments from sharing the same outline.
pub(super) fn slab(m: &mut Canvas, key: u64, size: f32, tint: Tone) {
    let mut rng = Rng(district::hash(key));
    let mut lower = [Vec3::ZERO; 7];
    let mut upper = lower;
    for (j, (x, z)) in [
        (-1., 0.8),
        (0.42, 0.8),
        (1.05, 0.41),
        (0.76, 0.12),
        (1.08, -0.34),
        (0.37, -0.82),
        (-1., -0.82),
    ]
    .into_iter()
    .enumerate()
    {
        let broken = (1..=5).contains(&j);
        let offset = if broken { rng.range(-0.24, 0.23) } else { 0. };
        lower[j] = vec3(x, -0.62, z) * size;
        upper[j] = vec3(x + offset, 0.62, z) * size;
    }
    let crown = Vec3::Y * size * 0.62;
    for j in 0..7 {
        let n = (j + 1) % 7;
        let broken = (1..=4).contains(&j);
        let col = if broken {
            tint * rng.range(0.66, 1.28)
        } else {
            tint
        };
        m.gradient(
            Stone,
            [lower[j], lower[n], upper[n], upper[j]],
            [col * 0.64, col * 0.64, col, col],
        );
        m.tri(Stone, crown, upper[j], upper[n], tint);
        m.tri(Stone, -crown, lower[n], lower[j], tint * 0.51);
    }
}
