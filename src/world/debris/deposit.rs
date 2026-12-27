//! A shallow fan of fines follows the loss of masonry. Fragment meshes
//! sample the coarse inventory and cease protruding as it weathers down.
use super::*;
use crate::world::streets::lift;
use district::mineral_kg;
use std::f32::consts::TAU;

/// The continuous terrain already accounts for the *volume* of the
/// rubble. Expose only the surviving angular fraction here. Individual
/// outcrops keep their locations through transport, burial and LOD.
fn talus(m: &mut Canvas, s: Scene) {
    for &i in &s.map.chunks[s.block] {
        let site = s.map.sites[i];
        let b = &s.state.land.bed[i];
        if b.blocks_kg < 17. || (site.lot.is_some() && !s.state.cells[i].exposed) {
            continue;
        }
        let [x, z] = district::center(i);
        let cover = s.state.remains[i].cover_mm * 0.001 + 0.005 * b.humus;
        let coarse = (b.blocks_kg / (b.blocks_kg + b.sand_kg + 80.)) as f32;
        let relief = (b.thickness() * coarse).sqrt().min(1.1);
        let concentration = (b.blocks_kg / (b.blocks_kg + 4500.)) as f32;
        let tone = ink(0x976858).lerp(ink(0x706961), 0.73 * coarse).lerp(
            ink(0x515035),
            s.state.cells[i].litter * 0.67 + b.fungi * 0.26,
        );
        let n = match s.detail {
            crate::world::Detail::Near => 34,
            crate::world::Detail::Middle => 10,
            _ => 2,
        };
        for j in 0..n {
            let key = district::hash(site.key ^ (7893 + j * 37));
            let mut rng = Rng(key);
            let p = vec3(x, 0., z) + rng.dir() * rng.range(0.12, 1.96);
            let (h, g) = super::super::terrain::ground(&s.state.land, p.x, p.z);
            // Coarser fragments stand proud on the stripped side of a slope.
            let size = (0.12 + 0.37 * relief) * concentration.sqrt() * rng.range(0.55, 1.47)
                / (1. + 0.13 * j as f32);
            let burial = cover * (0.33 + 0.44 * rng.range(0., 1.)) / (1. + g.length());
            if size - burial
                < if s.far() {
                    0.33
                } else if s.near() {
                    0.035
                } else {
                    0.18
                }
            {
                continue;
            }
            let at = p.with_y(
                h + crate::world::terrain::datum(s.map, s.state, p.x, p.z, site.surface.height())
                    - burial * 0.67,
            );
            let tint = tone * rng.range(0.61, 1.36);
            if j < 4 && s.near() && size > 0.14 && coarse > 0.28 {
                let turn = Quat::from_rotation_y(rng.range(0., TAU))
                    * Quat::from_rotation_z(rng.range(-0.49, 0.49));
                m.local(at, turn, |m| {
                    if j == 1 && size > 0.22 {
                        brickwork(m, key, size, 1. - coarse, tint)
                    } else {
                        slab(m, key, size, tint)
                    }
                });
            } else {
                mineral(m, at, size, key, tint);
            }
        }
    }
}
pub(super) fn build(m: &mut Canvas, s: Scene) {
    if s.state.version >= district::STRATA {
        return talus(m, s);
    }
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
            if broken { Scree } else { Stone },
            [lower[j], lower[n], upper[n], upper[j]],
            [col * 0.64, col * 0.64, col, col],
        );
        m.tri(Stone, crown, upper[j], upper[n], tint);
        m.tri(Stone, -crown, lower[n], lower[j], tint * 0.51);
    }
}

/// The same collision fragment retains interlocked lengths of wall until
/// enough mortar has gone for it to be rendered as mineral chips. Random
/// lengths belong to the fracture, not the current frame.
pub(super) fn brickwork(m: &mut Canvas, key: u64, r: f32, wear: f32, tint: Tone) {
    let original = r / (1. - wear).max(0.5);
    let courses = (1.24 * original / 0.108).round().clamp(2., 6.) as usize;
    let pitch = 1.24 * r / courses as f32;
    let mut rng = Rng(district::hash(key));
    let mortar = ink(0xab9b84).lerp(tint, 0.43);
    // Keep a packed core between the two broken faces.
    m.block(
        Brick,
        Vec3::NEG_Y * r * 0.083,
        vec3(1.38, 1.074, 0.82) * r,
        tint * 0.69,
    );
    for j in 0..courses {
        let y = -0.62 * r + j as f32 * pitch;
        let high = j + 1 == courses;
        let a = rng.range(-1.05, -0.7) * r;
        let b = rng.range(0.7, 1.05) * r;
        let crack = rng.range(-0.21, 0.21) * r;
        let stagger = if j % 2 == 0 { 0.17 } else { -0.17 };
        let split = crack + stagger * r;
        let joint = pitch * (0.052 + 0.16 * wear);
        let depth = if high { 0.56 } else { 0.72 };
        for (lo, hi) in [(a, split - joint), (split + joint, b)] {
            let z1 = rng.range(0.76, 1.08) * r * depth;
            let z2 = -rng.range(0.74, 1.13) * r * depth;
            let band = (hi - lo) * 0.12;
            let foot = [
                vec3(lo, y, z1),
                vec3(hi, y, z1),
                vec3(hi, y, z2),
                vec3(lo, y, z2),
            ];
            let mut cap = foot;
            for (id, p) in cap.iter_mut().enumerate() {
                p.y += pitch * rng.range(if high { 0.53 } else { 0.87 }, 0.99);
                p.x += if id == 0 || id == 3 { band } else { -band } * rng.f();
                p.z *= rng.range(0.89, 1.07);
            }
            let clay = ink(0xb26849).lerp(tint, 0.53 + wear * 0.51) * rng.range(0.63, 1.32);
            for i in 0..4 {
                let n = (i + 1) % 4;
                m.gradient(
                    Stone,
                    [foot[i], foot[n], cap[n], cap[i]],
                    [clay * 0.51, clay * 0.51, clay, clay],
                );
            }
            m.quad(
                Stone,
                cap,
                if high && rng.f() > 0.5 { clay } else { mortar },
            );
            m.quad(Stone, [foot[0], foot[3], foot[2], foot[1]], clay * 0.51);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::mesh::VertexAttributeValues;

    #[test]
    fn masonry_stays_within_the_fallen_fragment() {
        for seed in 0..24 {
            let size = 0.17 + sample(seed) * 0.47;
            let mut m = Canvas::default();
            brickwork(&mut m, seed, size, 0.24, Vec3::ONE);
            let mut count = 0;
            for (_, mesh) in m.bake() {
                let Some(VertexAttributeValues::Float32x3(points)) =
                    mesh.attribute(Mesh::ATTRIBUTE_POSITION)
                else {
                    panic!("missing fragment positions")
                };
                count += points.len();
                for p in points {
                    assert!(p[0].abs() <= size * 1.08);
                    assert!(p[1].abs() <= size * 0.64);
                    assert!(p[2].abs() <= size * 0.89);
                }
            }
            assert!((120..=312).contains(&count));
        }
    }
}
