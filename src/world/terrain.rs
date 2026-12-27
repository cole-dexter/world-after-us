//! Continuous surfaces for occupied streets and the relief left by erosion.
//! The inner faces of a block share their vertices with the adjacent street.
//! Bilinear elevation and its gradient come from the actual two-by-two sites.
pub(super) mod basins;
pub(super) mod tide;
use super::{
    Canvas, Scene,
    mesh::{Finish::*, Tone, ink},
};
use bevy::{
    math::{vec2, vec3},
    prelude::*,
};
use district::{CELL_M, CURB_M, H, HALF_X, HALF_Z, Land, W};

/// Returns displacement and its two spatial derivatives. Keeping those
/// derivatives analytic avoids unstable normal differences on gentle slopes.
pub(super) fn ground(land: &Land, x: f32, z: f32) -> (f32, Vec2) {
    if land.bed.is_empty() {
        return (0., Vec2::ZERO);
    }
    let u = ((x + HALF_X) / CELL_M).clamp(0., (W - 1) as f32);
    let v = ((z + HALF_Z) / CELL_M).clamp(0., (H - 1) as f32);
    let i = (u as usize).min(W - 2);
    let j = (v as usize).min(H - 2);
    let a = u - i as f32;
    let b = v - j as f32;
    let id = j * W + i;
    let [nw, ne, sw, se] = [id, id + 1, id + W, id + 1 + W].map(|k| land.bed[k].rise_m);
    let north = nw * (1. - a) + ne * a;
    let south = sw * (1. - a) + se * a;
    let t = ((-x - 6.) / (HALF_X - 6.)).clamp(0., 1.);
    let slope = -2.35 * 6. * t * (1. - t) / (HALF_X - 6.);
    let gradient = vec2(
        ((ne - nw) * (1. - b) + (se - sw) * b) / CELL_M + slope,
        (south - north) / CELL_M,
    );
    (
        district::terrace_m(x) + north * (1. - b) + south * b,
        gradient,
    )
}

/// A crisp kerb remains during occupation. Once the wearing course breaks
/// up or becomes buried, interpolate the original 0/160 mm datum across its
/// neighbours too. At every model cell centre this is still the exact grade
/// used by the routing solver. Both drainage and substrate call this sampler.
pub(crate) fn datum(
    map: &district::District,
    state: &district::Snapshot,
    x: f32,
    z: f32,
    original: f32,
) -> f32 {
    if state.land.bed.is_empty() {
        return original;
    }
    let u = ((x + HALF_X) / CELL_M).clamp(0., (W - 1) as f32);
    let v = ((z + HALF_Z) / CELL_M).clamp(0., (H - 1) as f32);
    let i = (u as usize).min(W - 2);
    let j = (v as usize).min(H - 2);
    let a = u - i as f32;
    let b = v - j as f32;
    let k = j * W + i;
    let mut height = 0.;
    let mut worn = 0.;
    for (index, w) in [
        (k, (1. - a) * (1. - b)),
        (k + 1, a * (1. - b)),
        (k + W, (1. - a) * b),
        (k + W + 1, a * b),
    ] {
        let r = state.remains[index];
        height += w * map.sites[index].surface.height();
        worn += w * (1. - (1. - r.breakup) * (1. - (r.cover_mm / 110.).min(1.)));
    }
    let t = ((worn - 0.27) / 0.62).clamp(0., 1.);
    original + (height - original) * t * t * (3. - 2. * t)
}

/// Adaptive detail is in the individual wearing surfaces. Use the same
/// two-metre underlay at all distances to keep the perimeter watertight.
pub(super) fn apron(m: &mut Canvas, s: Scene, road: Tone, concrete: Tone) {
    let [x, z] = district::block_center(s.block);
    for j in 0..30 {
        for i in 0..30 {
            let x0 = i as f32 * 2. - 29.;
            let z0 = j as f32 * 2. - 29.;
            let extent = x0.abs().max(z0.abs());
            let centre = vec3(x + x0, 0., z + z0);
            if extent < 24. {
                let dirt = extent < 20.;
                let tint = if dirt {
                    ink(0x6c7543)
                } else {
                    concrete * if s.near() { 0.37 } else { 0.73 }
                };
                let quad = super::mesh::points(centre, Vec3::X * 2., Vec3::NEG_Z * 2.);
                m.quad(
                    if dirt { Silt } else { Stone },
                    quad.map(|v| {
                        v.with_y(
                            datum(s.map, s.state, v.x, v.z, CURB_M) + if dirt { 0.002 } else { 0. },
                        )
                    }),
                    tint,
                );
            } else {
                let y = if s.near() { -0.022 } else { 0. };
                let quad = super::mesh::points(centre, Vec3::X * 2., Vec3::NEG_Z * 2.);
                m.quad(
                    Road,
                    quad.map(|v| v.with_y(datum(s.map, s.state, v.x, v.z, 0.) + y)),
                    road,
                );
            }
        }
    }
    for k in 0..4 {
        let axis = [Vec3::X, Vec3::Z, Vec3::NEG_X, Vec3::NEG_Z][k];
        let along = axis.cross(Vec3::Y);
        for i in 0..24 {
            let mid = vec3(x, 0., z) + axis * 24. + along * (2. * i as f32 - 23.);
            let start = mid + along;
            let end = mid - along;
            let top = |p: Vec3| p.with_y(datum(s.map, s.state, p.x, p.z, CURB_M));
            m.quad(
                Stone,
                [
                    start.with_y(-0.052),
                    end.with_y(-0.052),
                    top(end),
                    top(start),
                ],
                concrete * 0.57,
            );
        }
    }
}

/// The steel does not grow upwards with its blanket of deposited soil.
pub(super) fn fitting(s: Scene, p: Vec3) -> Vec3 {
    if s.state.land.bed.is_empty() {
        return p;
    }
    let i = district::index(p.x, p.z);
    let b = s.state.land.bed[i];
    p + Vec3::Y * (district::terrace_m(p.x) + b.heave_m * 0.67 - b.sag_m - b.abrasion_m)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn buried_kerbs_match_the_hydrology_datum_and_join_both_edges() {
        let mut t = district::Timeline::new(887);
        let pair = (0..district::CELLS - 1)
            .find(|i| {
                (i + 1) % W != 0
                    && t.map.sites[*i].surface.height() != t.map.sites[*i + 1].surface.height()
            })
            .unwrap();
        let [x, z] = district::center(pair);
        let a = t.map.sites[pair].surface.height();
        let b = t.map.sites[pair + 1].surface.height();
        for r in &mut t.now.remains {
            r.cover_mm = 0.;
            r.breakup = 0.;
        }
        assert_eq!(datum(&t.map, &t.now, x + 2., z, a), a);
        assert_eq!(datum(&t.map, &t.now, x + 2., z, b), b);
        for r in &mut t.now.remains {
            r.cover_mm = 116.;
        }
        for (i, site) in t.map.sites.iter().enumerate() {
            let [x, z] = district::center(i);
            let reference = site.surface.height();
            assert_eq!(datum(&t.map, &t.now, x, z, reference), reference);
        }
        for y in [a, b] {
            assert_eq!(datum(&t.map, &t.now, x + 2., z, y), (a + b) / 2.);
        }
    }
    #[test]
    fn analytic_surface_and_camera_follow_the_same_land() {
        let mut world = district::Timeline::new(2);
        for (i, b) in world.now.land.bed.iter_mut().enumerate() {
            b.rise_m = district::sample(i as u64) * 2. - 1.;
        }
        let land = &world.now.land;
        for i in 0..900 {
            let x = district::sample(i + 771) * 239.99 - 119.995;
            let z = district::sample(i + 1230) * 299.99 - 149.995;
            let (h, g) = ground(land, x, z);
            assert!((h - land.elevation(x, z)).abs() < 0.000001);
            assert!(g.is_finite());
            if (x % 4.).abs() > 0.02 && (x % 4.).abs() < 3.98 {
                let d = (land.elevation(x + 0.01, z) - land.elevation(x - 0.01, z)) / 0.02;
                assert!((d - g.x).abs() < 0.0011);
            }
        }
    }
}
