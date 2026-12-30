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

/// Only a fraction of a tree-pit cell is the iron grate and loose soil.
/// Its surrounding flags age with neighbouring hard surfaces. The pit's
/// own soil never acquires simulated asphalt damage. This is a display
/// interpolation and leaves the ground and fixture inventories unchanged.
pub(super) fn paving(
    map: &district::District,
    state: &district::Snapshot,
    i: usize,
) -> district::Remains {
    let mut r = state.remains[i];
    let site = &map.sites[i];
    let Some(bed) = state.land.bed.get(i) else {
        return r;
    };
    // Imported sediment can bury a still coherent wearing course.
    // This is visible depth only. Never put tidal solids in the rubble ledger.
    r.cover_mm = r.cover_mm.max(bed.marsh.sediment_mm as f32);
    if !site.surface.soil() {
        return r;
    }
    if site.surface == district::Surface::Planter {
        let mut hard = 0;
        let mut wear = 0.;
        for n in site.neighbors {
            let material = map.sites[n].surface;
            if material.road() || material == district::Surface::Pavement {
                wear += state.remains[n].breakup;
                hard += 1;
            }
        }
        if hard > 0 {
            r.breakup = r.breakup.max(wear / hard as f32);
        }
    }
    // Loss of soil structure on consistently saline ground. A single
    // overwash episode cannot dissolve the surviving paved surrounds.
    r.breakup = r
        .breakup
        .max(((state.land.bed[i].brine - 0.24) * 1.47).clamp(0., 1.));
    r
}

/// A coat of mobile sediment large enough to justify a continuous
/// half-metre bed. This also covers collapsed lots with exposed slabs.
pub(super) fn mobile(map: &district::District, state: &district::Snapshot, i: usize) -> bool {
    let r = paving(map, state, i);
    (map.sites[i].lot.is_none() || state.cells[i].exposed)
        && (r.breakup > 0.82 || r.cover_mm > 101. || state.land.bed[i].thickness() > 0.096)
}

/// Sub-cell relief of the eroded mantle. It is identically zero at every
/// measured grade, on the boundary of any intact site and outside the map.
/// Magnitudes come from the mineral layer, frost heave and salt exposure.
/// This interpolation never enters the conservative four-metre balance.
fn furrows(p: Vec2, fraction: Vec2, binding: f32, salt: f32) -> f32 {
    use super::headlands::noise;
    if binding <= 0. {
        return 0.;
    }
    let dist = fraction.min(Vec2::ONE - fraction).length() * CELL_M;
    let t = (dist * 1.44).min(1.);
    let reach = t * t * (3. - 2. * t);
    let broad = noise(p * vec2(0.34, 0.49) + vec2(41.7, 8.25));
    let channel = vec2(p.x * 0.41 - p.y * 0.19, p.x * 0.32 + p.y * 0.83);
    let cross = noise(channel + vec2(19.4, broad * 1.7));
    let riffle = noise(p * 1.33 + vec2(-35.1, 64.02));
    let shape = (broad - 0.5) * 0.46 + (cross - 0.5) * 0.36 + (riffle - 0.5) * 0.18;
    reach * shape * binding * (0.16 + 0.28 * salt)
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
    profile(map, state, x, z, original, false)
}

fn profile(
    map: &district::District,
    state: &district::Snapshot,
    x: f32,
    z: f32,
    original: f32,
    subfloor: bool,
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
    let mut mobile_share = 0.;
    let mut binding = 0.;
    let mut salt = 0.;
    for (index, w) in [
        (k, (1. - a) * (1. - b)),
        (k + 1, a * (1. - b)),
        (k + W, (1. - a) * b),
        (k + W + 1, a * b),
    ] {
        let r = paving(map, state, index);
        height += w * map.sites[index].surface.height();
        if w > 0. && mobile(map, state, index) {
            let b = &state.land.bed[index];
            mobile_share += w;
            salt += w * b.brine;
            binding += w
                * (1.6 * b.brine
                    + b.rise_m.abs() * 1.1
                    + b.heave_m * 2.1
                    + b.sag_m * 0.63
                    + b.thickness() * 1.15)
                    .min(1.);
        }
        worn += w * (1. - (1. - r.breakup) * (1. - (r.cover_mm / 110.).min(1.)));
    }
    let t = ((worn - 0.27) / 0.62).clamp(0., 1.);
    let base = original + (height - original) * t * t * (3. - 2. * t);
    // A neighbouring centre carries >= 1/4 weight at any point on
    // its ownership square. Bring the fine term to zero at that seam.
    let f = ((mobile_share - 0.75) * 4.).clamp(0., 1.);
    let strength = binding * f * f * (3. - 2. * f);
    if subfloor {
        base - 0.24 * strength
    } else {
        base + furrows(vec2(x, z), vec2(a, b), strength, salt.clamp(0., 1.))
    }
}

/// Adaptive detail is in the individual wearing surfaces. Use the same
/// two-metre underlay at all distances to keep the perimeter watertight.
pub(super) fn apron(m: &mut Canvas, s: Scene, road: Tone, concrete: Tone) {
    let [x, z] = district::block_center(s.block);
    let below = |v: Vec3, old| profile(s.map, s.state, v.x, v.z, old, true);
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
                    quad.map(|v| v.with_y(below(v, CURB_M) + if dirt { 0.002 } else { 0. })),
                    tint,
                );
            } else {
                let y = if s.near() { -0.022 } else { 0. };
                let quad = super::mesh::points(centre, Vec3::X * 2., Vec3::NEG_Z * 2.);
                m.quad(Road, quad.map(|v| v.with_y(below(v, 0.) + y)), road);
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
            let top = |p: Vec3| p.with_y(below(p, CURB_M));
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
    fn failed_flags_do_not_survive_around_intact_pit_soil() {
        let mut t = district::Timeline::new(1979);
        let pit = t
            .map
            .sites
            .iter()
            .position(|s| s.surface == district::Surface::Planter)
            .unwrap();
        assert_eq!(paving(&t.map, &t.now, pit).breakup, 0.);
        for k in t.map.sites[pit].neighbors {
            t.now.remains[k].breakup = 1.;
        }
        assert_eq!(paving(&t.map, &t.now, pit).breakup, 1.);
        assert_eq!(t.now.remains[pit].breakup, 0.);
        let garden = t
            .map
            .sites
            .iter()
            .position(|s| s.surface == district::Surface::Garden)
            .unwrap();
        t.now.land.bed[garden].brine = 0.009;
        assert_eq!(paving(&t.map, &t.now, garden).breakup, 0.);
        t.now.land.bed[garden].brine = 0.98;
        assert_eq!(paving(&t.map, &t.now, garden).breakup, 1.);
    }
    #[test]
    fn eroded_mantle_conserves_the_measured_grade_and_meets_intact_ground() {
        let mut t = district::Timeline::new(34);
        for (i, r) in t.now.remains.iter_mut().enumerate() {
            r.breakup = 1.;
            t.now.land.bed[i].brine = 1.;
            t.now.cells[i].exposed = true;
        }
        let mut max = 0.0_f32;
        for (i, site) in t.map.sites.iter().enumerate() {
            let [x, z] = district::center(i);
            let base = site.surface.height();
            assert_eq!(datum(&t.map, &t.now, x, z, base), base);
            let p = vec2(x + 1.5, z + 0.5);
            let h = datum(&t.map, &t.now, p.x, p.y, base);
            let lo = profile(&t.map, &t.now, p.x, p.y, base, true);
            assert!(h >= lo - 1e-6 && h <= CURB_M + 0.22);
            max = max.max(h - lo);
        }
        assert!(max > 0.30);
        let k = district::index(0., 0.);
        t.now.remains[k].breakup = 0.;
        t.now.remains[k].cover_mm = 0.;
        let [x, z] = district::center(k);
        for x in [x - 2., x + 2.] {
            for j in -4..=4 {
                let z = z + j as f32 * 0.5;
                let y = datum(&t.map, &t.now, x, z, 0.);
                assert_eq!(y, profile(&t.map, &t.now, x, z, 0., true));
            }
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
