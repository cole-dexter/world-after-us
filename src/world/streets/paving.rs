//! Built in each street's rotated frame, looking out from its block (+Z).
//! Samples are in district coordinates so weathering agrees with the
//! inspector. No global random stream or independent clock.
pub(super) mod asphalt;
use super::*;

fn cell(m: &Canvas, scene: Scene, p: Vec3) -> district::Cell {
    let at = m.at(p);
    scene.state.cells[index(at.x, at.z)]
}

fn remains(m: &Canvas, scene: Scene, p: Vec3) -> district::Remains {
    let q = m.at(p);
    super::super::terrain::paving(scene.map, scene.state, index(q.x, q.z))
}

/// Fraction of original surface no longer visible. A continuous cover
/// can hide a sound slab, and roots can split a slab with little soil.
fn obscured(r: district::Remains) -> f32 {
    1. - (1. - r.breakup) * (1. - (r.cover_mm / 110.).min(1.))
}

pub(super) fn visible(m: &Canvas, s: Scene, p: Vec3, limit: f32) -> bool {
    let r = remains(m, s, p);
    obscured(r) <= limit && r.loss_mm < 3.2
}

// The rubble layer can cover an otherwise sound road. The ratios here
// describe exposed area, separate from the conserved inventory in Land.
fn talus(s: Scene, i: usize) -> (f32, Tone) {
    let Some(b) = s.state.land.bed.get(i) else {
        return (0., Vec3::ZERO);
    };
    let thick = b.thickness();
    let cover = s.state.remains[i].cover_mm * 0.001 + b.humus * 0.005 + b.marsh.soil_m();
    let fresh = (thick / 0.076).min(1.) / (1. + cover * 12.);
    let coarse = (b.blocks_kg / (b.blocks_kg + b.sand_kg + 1.)) as f32;
    let tint = ink(0xb59b79)
        .lerp(ink(0x99827a), coarse)
        .lerp(ink(0x715349), sample(s.map.sites[i].key ^ 0x231) * 0.63);
    (fresh, tint)
}

/// Shared corners blend the four adjoining samples, including across
/// chunk boundaries. Moist shade, leaf litter and pioneer grass affect
/// the colour of the new ground independently of the hard surface below.
fn earth(s: Scene, v: Vec3, original: Tone) -> Tone {
    let mut sum = Vec3::ZERO;
    for x in [-1., 1.] {
        for z in [-1., 1.] {
            let i = index(v.x + x, v.z + z);
            let c = s.state.cells[i];
            let r = super::super::terrain::paving(s.map, s.state, i);
            let tint = ink(0xa08056)
                .lerp(ink(0x54412b), (c.litter + c.wet * 0.46).min(1.))
                .lerp(ink(0x6d783f), c.grass * 0.82);
            let (cover, mineral) = talus(s, i);
            let exposed = original
                .lerp(
                    tint * (0.71 + sample(s.map.sites[i].key) * 0.54),
                    obscured(r),
                )
                .lerp(mineral, cover);
            let turf = s.state.land.bed.get(i).map(|b| b.marsh).unwrap_or_default();
            sum += if turf.cover() > 0. {
                let w = s.state.weather();
                let day = (w.month * 30 + w.date as usize - 1) as f32;
                exposed.lerp(crate::world::botany::marsh::thatch(turf, day), turf.cover())
            } else {
                exposed
            };
        }
    }
    sum * 0.25
}

/// Shared elevations on the two-metre lattice. Compress deep cover into
/// the wearing course as well as above it; avoid burying the entire understory.
pub(crate) fn lift(s: Scene, x: f32, z: f32) -> f32 {
    if s.state.version >= district::STRATA {
        return s.state.land.elevation(x, z);
    }
    if s.state.version < 5 {
        return 0.;
    }
    let mut h = 0.;
    for dx in [-0.5, 0.5] {
        for dz in [-0.5, 0.5] {
            let i = index(x + dx, z + dz);
            let site = s.map.sites[i];
            let r = super::super::terrain::paving(s.map, s.state, i);
            let c = s.state.cells[i];
            let root_lift = 0.053 * c.damage * c.roots * sample(site.key ^ 355);
            h += 0.25 * (0.00068 * r.cover_mm + root_lift).min(0.124);
        }
    }
    h
}

fn mantle_finish(turf: district::Marsh, rocks: f32, blocks: f64) -> Finish {
    if turf.cover() > 0.50 {
        Heath
    } else if rocks > 0.40 && blocks > 30. {
        Scree
    } else {
        Silt
    }
}

/// Resolve the mobile mantle at the spacing of the hypsometry. A halo
/// supplies matching gradients in adjacent chunks and at LOD transitions.
/// All heights here are relative to the further land deformation in follow().
fn mantle(m: &mut Canvas, s: Scene, i: usize, lo: Vec3, hi: Vec3, base: Tone, kind: Finish) {
    use crate::world::{headlands::noise, terrain};
    let [cx, cz] = district::center(i);
    let surface = s.map.sites[i].surface.height();
    let grid = |x: f32, z: f32| terrain::datum(s.map, s.state, x, z, surface) + 0.004;
    let cols = (2. * (hi.x - lo.x)) as usize + 1;
    let rows = (2. * (hi.z - lo.z)) as usize + 1;
    let mut samples = [0.0; 121];
    for row in 0..rows + 2 {
        for col in 0..cols + 2 {
            samples[row * 11 + col] = grid(
                lo.x + (col as f32 - 1.) * 0.5,
                lo.z + (row as f32 - 1.) * 0.5,
            );
        }
    }
    let corners = [(-2., -2.), (2., -2.), (-2., 2.), (2., 2.)]
        .map(|(u, v)| earth(s, vec3(cx + u, 0., cz + v), base));
    let mut patch = [(Vec3::ZERO, Vec3::Y, Vec2::ZERO, Vec3::ONE); 81];
    for row in 0..rows {
        for col in 0..cols {
            let n = (row + 1) * 11 + col + 1;
            let x = lo.x + col as f32 * 0.5;
            let z = lo.z + row as f32 * 0.5;
            let g = vec3(
                samples[n - 1] - samples[n + 1],
                1.,
                samples[n - 11] - samples[n + 11],
            );
            let p = vec2(x, z);
            let a = (x - cx + 2.) * 0.25;
            let b = (z - cz + 2.) * 0.25;
            let earth = corners[0]
                .lerp(corners[1], a)
                .lerp(corners[2].lerp(corners[3], a), b);
            let tone = earth * (0.74 + 0.52 * noise(p * 0.88 + vec2(-25., -67.)));
            let uv =
                p / 1.3 + vec2((z * 0.25 + x * 0.32).sin(), (x * 0.37 - z * 0.25).cos()) * 0.065;
            let (uv, tone) = match kind {
                Scree => (uv * 0.65, tone),
                Heath => {
                    // Broad stands with wind-laid streaks across chunk edges.
                    let bank = noise(p * vec2(0.14, 0.081) + vec2(18.2, -41.));
                    let seam = noise(vec2(x * 0.67 + 0.17 * z, z * 0.38 - x * 0.13) + bank);
                    (uv * 0.67, tone * (0.51 + 0.55 * bank + 0.43 * seam))
                }
                _ => (uv, tone),
            };
            patch[row * cols + col] = (vec3(x, samples[n], z), g.normalize(), uv, tone);
        }
    }
    m.bed_grid(kind, cols, &patch[..cols * rows]);
}

/// The original road and raised slab remain the physical datum. Clip
/// half-samples at the edge of the block, not at the centre of the street.
pub(super) fn substrate(m: &mut Canvas, s: Scene, road: Tone, concrete: Tone) {
    // In recent models the entire street, including these details, gets
    // one continuous deformation after all four corners have been joined.
    let raised = |x, z| {
        if s.state.version >= district::STRATA {
            0.
        } else {
            lift(s, x, z)
        }
    };
    let [bx, bz] = block_center(s.block);
    for j in 0..=15 {
        for k in 0..=15 {
            let x = bx - 30. + j as f32 * 4.;
            let z = bz - 30. + k as f32 * 4.;
            let i = index(x, z);
            let site = s.map.sites[i];
            let c = s.state.cells[i];
            let r = super::super::terrain::paving(s.map, s.state, i);
            let (rocks, _) = talus(s, i);
            let amount = obscured(r).max(rocks);
            if amount < 0.012 || (site.lot.is_some() && !c.exposed) {
                continue;
            }
            let base = match site.surface {
                Surface::Asphalt | Surface::Tramway => road,
                Surface::Pavement | Surface::Planter => {
                    concrete * if s.near() { 0.37 } else { 0.73 }
                }
                _ => ink(0x6c7543),
            };
            let lo = vec3(
                (x - 2.).max(bx - 30.),
                site.surface.height() + 0.004,
                (z - 2.).max(bz - 30.),
            );
            let hi = vec3((x + 2.).min(bx + 30.), lo.y, (z + 2.).min(bz + 30.));
            let displacement = raised(x, z);
            let mobile = s.state.version >= district::STRATA
                && super::super::terrain::mobile(s.map, s.state, i);
            if mobile {
                let bed = &s.state.land.bed[i];
                let kind = mantle_finish(bed.marsh, rocks, bed.blocks_kg);
                mantle(m, s, i, lo, hi, base, kind);
            } else if s.state.version >= 5 {
                // Split the substrate on site centres and block borders.
                // Adjacent meshes evaluate the same shared edge positions.
                for a in 0..((hi.x - lo.x) as usize / 2) {
                    let u = lo.x + 2. * a as f32;
                    for b in 0..((hi.z - lo.z) as usize / 2) {
                        let v = lo.z + 2. * b as f32;
                        let p = |a, b| {
                            let datum = super::super::terrain::datum(
                                s.map,
                                s.state,
                                a,
                                b,
                                site.surface.height(),
                            );
                            vec3(a, datum + 0.004 + raised(a, b), b)
                        };
                        let corners = [p(u, v + 2.), p(u + 2., v + 2.), p(u + 2., v), p(u, v)];
                        let tint = corners.map(|v| earth(s, v, base));
                        if amount > 0.39 && s.state.version >= district::STRATA {
                            // Sediment and rubble share one continuous, gently
                            // distorted world projection. A different spall map
                            // per catchment leaves a visible grid at low tide.
                            let uv = corners.map(|p| {
                                let c = p.xz();
                                c / 1.3
                                    + vec2(
                                        (c.y * 0.25 + c.x * 0.32).sin(),
                                        (c.x * 0.37 - c.y * 0.25).cos(),
                                    ) * 0.065
                            });
                            let relief = corners.map(|p| {
                                let h = |x, z| {
                                    super::super::terrain::datum(
                                        s.map,
                                        s.state,
                                        x,
                                        z,
                                        site.surface.height(),
                                    )
                                };
                                vec3(
                                    h(p.x - 0.23, p.z) - h(p.x + 0.23, p.z),
                                    0.46,
                                    h(p.x, p.z - 0.23) - h(p.x, p.z + 0.23),
                                )
                                .normalize()
                            });
                            if rocks > 0.40 && s.state.land.bed[i].blocks_kg > 30. {
                                m.square(Scree, corners, relief, uv.map(|v| v * 0.65), tint);
                            } else {
                                m.square(Silt, corners, relief, uv, tint);
                            }
                        } else {
                            m.gradient(if rocks > 0.36 { Spall } else { Road }, corners, tint);
                        }
                    }
                }
            } else {
                let corners = [lo.with_z(hi.z), hi, hi.with_z(lo.z), lo];
                m.gradient(Road, corners, corners.map(|v| earth(s, v, base)));
            }
            // One deterministic owner for details on shared boundaries.
            if district::block_at(x, z) != s.block
                || amount < 0.055
                || x.abs() >= district::HALF_X
                || z.abs() >= district::HALF_Z
                || rocks > 0.54
            {
                continue;
            }
            let mut rng = Rng(hash(site.key ^ 0xa12));
            let mut p = vec3(x, lo.y + displacement, z);
            let salt = s.state.land.bed.get(i).map_or(0., |b| b.brine);
            let growth = (c.litter + 1.32 * c.grass + 0.62 * c.scrub + c.tree * 0.78).clamp(0., 1.);
            // Wrack can persist over sand but a saline, stripped tidal flat
            // does not support the same opaque moss islands as a woodland.
            let mat_scale = if mobile {
                (0.48 + 0.52 * growth) * (1. - salt * 0.92)
            } else {
                1.
            };
            let count = if s.near() { 3 } else { 1 };
            for _ in 0..count {
                let axis = rng.dir();
                let size = rng.range(1.7, 4.1) * amount.sqrt() * mat_scale;
                let h = rng.range(0.004, 0.014);
                let q = p + rng.dir() * rng.range(0.04, 1.03) + Vec3::Y * h;
                // A rotated leaf mat must not project over the old step.
                let inset = 24. - (q.x - bx).abs().max((q.z - bz).abs());
                let size = if site.surface.road() {
                    size
                } else {
                    size.min(1.59 * inset)
                };
                let soil = ink(0x806443)
                    .lerp(ink(0x514531), c.wet)
                    .lerp(ink(0x718344), c.grass);
                if size <= 0.02 || mat_scale < 0.19 {
                    continue;
                }
                let forest = s.state.version >= district::STRATA && c.litter + 0.68 * c.tree > 0.53;
                let mat = if forest { Loam } else { Moss };
                let mut corners = points(q, axis * size, Vec3::Y.cross(axis) * (size * 0.72));
                if s.state.version >= district::STRATA {
                    for v in &mut corners {
                        v.y += super::super::terrain::datum(
                            s.map,
                            s.state,
                            v.x,
                            v.z,
                            site.surface.height(),
                        ) - site.surface.height();
                    }
                }
                m.square(
                    mat,
                    corners,
                    [Vec3::Y; 4],
                    stamp(0, 1),
                    [soil * 0.71, soil, soil * 1.15, soil],
                );
            }
            if s.far() || site.surface.soil() || r.breakup < 0.12 {
                continue;
            }
            // Chips are progressively buried. A few large pieces still
            // protrude on scoured patches while neighbouring areas go dark.
            p += rng.dir() * rng.range(0.13, 0.63);
            let count = if s.near() { 7 } else { 1 };
            for _ in 0..count {
                let burial = rng.range(28., 280.);
                let extent = rng.range(0.08, 0.63) * (1. - r.cover_mm / burial);
                let mut q = p + rng.dir() * rng.range(0.1, 0.53);
                if mobile {
                    q.y = super::super::terrain::datum(
                        s.map,
                        s.state,
                        q.x,
                        q.z,
                        site.surface.height(),
                    ) + 0.003;
                }
                let u = rng.dir() * extent;
                let v = Vec3::Y.cross(u) * rng.range(0.39, 0.88);
                let tint = concrete * rng.range(0.46, 0.91);
                if extent < 0.046 {
                    continue;
                }
                let top = q + Vec3::Y * (0.016 + extent * 0.12);
                let a = q - u * 0.74 - v;
                let b = q + u - v * 0.65;
                let d = q - u * 0.46 + v;
                m.tri(Stone, a, b, top, tint);
                m.tri(Stone, b, d, top, tint * 0.81);
                m.tri(Stone, d, a, top, tint * 0.71);
            }
        }
    }
}

/// Slumped, root-bound earth bridges the old step. Both adjacent wedges
/// share their toe position, even when one course of kerbs is gone.
pub(super) fn bank(m: &mut Canvas, s: Scene, key: u64) {
    let point = |i: u64| {
        let x = -24. + i as f32 * 2.;
        let v = vec3(x, 0., 23.84);
        let t = obscured(remains(m, s, v));
        let shade = ink(0x806548).lerp(ink(0x535732), cell(m, s, v).grass)
            * (0.72 + sample(key ^ (i + 822)) * 0.48);
        let corner = if i == 0 || i == 24 { x.signum() } else { 0. };
        let width = if corner == 0. {
            0.14 + t * (0.39 + sample(key ^ i) * 0.73)
        } else {
            0.46
        };
        (
            vec3(x + corner * 0.02, C + 0.006, 24.02),
            vec3(x + corner * width, 0.003, 24. + width),
            shade,
            t,
        )
    };
    let edge: [_; 25] = std::array::from_fn(|i| point(i as u64));
    for pair in edge.windows(2) {
        let (a, b, u, ta) = pair[0];
        let (c, d, v, tb) = pair[1];
        if ta.max(tb) < 0.09 || (!s.state.land.bed.is_empty() && ta.min(tb) > 0.87) {
            continue;
        }
        m.gradient(Road, [b, d, c, a], [u * 0.62, v * 0.62, v, u]);
        let inner = |p: Vec3| vec3(p.x.clamp(-23.71, 23.71), p.y, 23.71);
        m.gradient(Road, [a, c, inner(c), inner(a)], [u, v, v, u]);
    }
}

/// A span only reaches into a neighbour whose own supports survive.
pub(super) fn wired(m: &Canvas, s: Scene, offset: f32) -> bool {
    [-17., 17.].into_iter().all(|local| {
        let x = offset + local;
        let wire = vec3(x, 0., 30.);
        m.at(wire).z.abs() <= district::HALF_Z
            && cell(m, s, wire).metal < 0.84
            && remains(m, s, wire).loss_mm < 0.71
            && [23.27, 36.73]
                .into_iter()
                .all(|z| super::fixtures::post_standing(m, vec3(x, C, z), s))
    })
}

/// A single layer of paint. Short trapezoids leave ragged margins and gaps
/// where the underlying asphalt has failed, without coplanar decals.
pub(super) fn marking(m: &mut Canvas, scene: Scene, p: Vec3, size: Vec2, paint: Tone, road: Tone) {
    let q = m.at(p);
    let decimetres = |v: f32| (10. * v).round() as i32 as u32 as u64;
    let seed = hash(decimetres(q.x) | decimetres(q.z) << 32);
    let n = if scene.near() {
        (size.x * 3.4).ceil() as usize
    } else {
        1
    };
    let dx = size.x / n as f32;
    for j in 0..n {
        let mut rng = Rng(hash(seed ^ j as u64));
        let x = p.x - size.x * 0.5 + dx * (j as f32 + 0.5);
        let damage = cell(m, scene, p.with_x(x)).damage;
        if damage > 0.91 || !visible(m, scene, p.with_x(x), sample(seed ^ j as u64) * 0.35) {
            continue;
        }
        let fade = if scene.near() {
            rng.range(0.04, 0.31)
        } else {
            0.17
        };
        let tint = paint.lerp(road, (damage + fade).min(1.));
        if !scene.near() {
            m.ground(Road, p, size.x, size.y, tint);
            continue;
        }
        if rng.f() < damage * 0.76 {
            continue;
        }
        let mut section = points(p.with_x(x), Vec3::X * dx, Vec3::NEG_Z * size.y);
        for v in &mut section {
            v.z += (p.z - v.z) * rng.f() * (0.22 + 0.65 * damage);
            v.x += (x - v.x) * rng.f().powi(4) * (0.17 + 0.67 * damage);
        }
        m.gradient(Road, section, [tint * 0.86, tint, tint * 0.94, tint * 0.79]);
    }
}

/// Shallow chamfers catch grazing light. The end stones on the two
/// transverse edges own the corners, so there are no overlapping caps.
pub(super) fn walk(
    m: &mut Canvas,
    scene: Scene,
    transverse: bool,
    seed: u64,
    concrete: Tone,
    road: Tone,
) {
    let edge = if transverse { 24.09 } else { 23.73 };
    let flags = if transverse { 23.73 } else { 20. };
    for i in 0..24 {
        let x = -23. + i as f32 * 2.;
        let key = hash(seed ^ i);
        let mut rng = Rng(key);
        let edge_point = vec3(x, 0., 23.9);
        let fraction = obscured(remains(m, scene, edge_point));
        if fraction > 0.08 + sample(seed ^ i) * 0.79 {
            continue;
        }
        let curb = cell(m, scene, edge_point);
        let street = cell(m, scene, vec3(x, 0., 24.7));
        let tint = concrete * rng.range(0.76, 1.12);
        let tilt = if i == 0 || i == 23 { 0. } else { curb.damage };
        let front = 24.09 + rng.range(-0.057, 0.097) * tilt + fraction * 0.16;
        let top = C + 0.026 + rng.range(-0.024, 0.068) * tilt;
        let cut = 0.025 + rng.range(0., 0.049) * curb.damage;
        let left = if i == 0 { -edge } else { x - 1. };
        let right = if i == 23 { edge } else { x + 1. };
        let step = Vec3::X * (right - left - 0.014);
        let cross = [
            vec3(left + 0.007, 0., front),
            vec3(left + 0.007, top - cut, front),
            vec3(left + 0.007, top, front - cut),
            vec3(left + 0.007, top, 23.73),
        ];
        for (part, ends) in cross.windows(2).enumerate() {
            let [a, b] = [ends[0], ends[1]];
            let levels = [0.29, 0.83, 1.07, 0.94];
            let (u, v) = (tint * levels[part], tint * levels[part + 1]);
            m.gradient(Stone, [a, a + step, b + step, b], [u, u, v, v]);
            if part > 0 {
                m.tri(Stone, cross[0], a, b, tint * 0.46);
                m.tri(Stone, cross[0] + step, b + step, a + step, tint * 0.46);
            }
        }
        // Two metres of continuous gutter. Shade fades toward the road,
        // and windblown fragments collect against the lip.
        let sediment = ink(0x70533b).lerp(ink(0x394526), street.grass);
        let stain = (0.13 + street.litter * 0.69 + street.clog * 0.51).min(1.);
        let shade = road.lerp(sediment, stain) * (0.41 - 0.17 * street.wet);
        let deep = shade * 0.42;
        let a = vec3(x - 1., 0.006, front - 0.014);
        let b = a.with_x(x + 1.);
        let c = b.with_z(24.34 + 0.12 * sample(seed ^ (119 + i)));
        let d = a.with_z(24.34 + 0.12 * sample(seed ^ (118 + i)));
        m.gradient(Road, [d, c, b, a], [shade, shade, deep, deep]);
        m.gradient(
            Road,
            [d.with_z(24.64), c.with_z(24.64), c, d],
            [road * 0.84, road * 0.84, shade, shade],
        );
        litter(m, x, front, street, key);
    }

    // Stagger the joints of large concrete flags. Fine gaps expose the
    // darker continuous slab below.
    for row in 0..2 {
        let z = 20. + row as f32 * 1.865;
        for i in 0..49 {
            let x = -24. + i as f32 - row as f32 * 0.5;
            let left = x.max(-flags) + 0.009;
            let right = (x + 1.).min(flags) - 0.009;
            if right - left < 0.05 {
                continue;
            }
            let p = vec3((left + right) * 0.5, C + 0.014, z + 0.9325);
            let wear = cell(m, scene, p).damage;
            let mut rng = Rng(hash(seed ^ (421 + row * 53 + i)));
            let r = remains(m, scene, p);
            let split = obscured(r);
            if (scene.state.version >= district::STRATA && split >= 0.981)
                || split > island_threshold(seed ^ (421 + row * 53 + i), r.cover_mm)
            {
                continue;
            }
            let tint = concrete * rng.range(0.72, 1.06);
            let mut corners = points(p, Vec3::X * (right - left), Vec3::NEG_Z * 1.845);
            for v in &mut corners {
                v.y += rng.range(-0.009, 0.012) * wear;
                if split > 0.02 {
                    v.x += (p.x - v.x) * split * rng.range(0.12, 0.84);
                    v.z += (p.z - v.z) * split * rng.range(0.07, 0.88);
                    v.y += rng.range(-0.012, 0.125) * split;
                }
            }
            // Each slab has its own cut of the stone scan. Moisture and
            // foot traffic collect unevenly along the outer joints.
            let damp = cell(m, scene, p).wet;
            let stain = tint.lerp(ink(0x574c38), 0.17 + 0.46 * damp);
            let tones = [
                stain * rng.range(0.57, 1.16),
                tint * rng.range(0.77, 1.01),
                tint * rng.range(0.83, 1.12),
                stain * rng.range(0.84, 1.19),
            ];
            let [a, b, _, d] = corners;
            let normal = (b - a).cross(d - a).normalize_or_zero();
            let uv = vec2(rng.f(), rng.f());
            m.square(
                Stone,
                corners,
                [normal; 4],
                corners.map(|v| uv + (v - p).xz() * 0.5),
                tones,
            );
            if split < 0.02 && rng.f() < 0.13 {
                let q = p + Vec3::Y * 0.007 + rng.dir() * 0.21;
                m.shade(q, 0.82, 0.47, rng.range(0.15, 0.36));
                if rng.f() < 0.56 {
                    leaf(m, q, &mut rng, damp);
                }
            }
            let [a, b, c, d] = corners;
            if split > 0.02 {
                for (u, v) in [(b, c), (c, d), (d, a)] {
                    m.quad(Stone, [u.with_y(C), v.with_y(C), v, u], tint * 0.55);
                }
            }
            m.quad(Stone, [a.with_y(C), b.with_y(C), b, a], tint * 0.43);
        }
    }
}

// The highest islands stand proud until even their broken edges are buried.
fn island_threshold(key: u64, cover_mm: f32) -> f32 {
    (sample(key) * 1.08 + 0.025 - cover_mm * 0.00064).max(0.)
}

/// Folded ochre leaves and the smaller chips gathered around them.
fn leaf(m: &mut Canvas, p: Vec3, rng: &mut Rng, wet: f32) {
    let dir = rng.dir();
    let len = rng.range(0.046, 0.113);
    let side = Vec3::Y.cross(dir) * len * rng.range(0.27, 0.53);
    let a = p - dir * len;
    let b = p + dir * len + Vec3::Y * rng.range(0.002, 0.017);
    let color = rgb(&[0xad773f, 0x806032, 0x59412a, 0x655a39, 0xb69756], rng.0)
        .lerp(ink(0x44351f), wet * 0.65);
    let curl = Vec3::Y * rng.range(0.006, 0.019);
    m.gradient(
        Stone,
        [a, b, p + side + curl, p + side * 0.79 - dir * len * 0.59],
        [color * 0.48, color * 1.23, color, color * 0.81],
    );
    m.tri(Stone, b, a, p - side + curl * 0.67, color * 0.65);
}

fn litter(m: &mut Canvas, x: f32, front: f32, c: district::Cell, seed: u64) {
    let mut rng = Rng(hash(seed ^ 5124));
    let density = (c.litter * 0.84 + c.clog * 0.61 + c.damage * 0.25).min(1.);
    let count = (rng.range(0., 6.) + density * 8.) as usize;
    let center = x + rng.range(-0.51, 0.51);
    for j in 0..count {
        let p = vec3(
            center + rng.range(-0.44, 0.44),
            rng.range(0.012, 0.02),
            front + 0.063 + 0.69 * rng.f().powi(2),
        );
        if j % 3 == 1 {
            let dir = rng.dir();
            let tip = p + dir * rng.range(0.083, 0.274);
            let width = Vec3::Y.cross(dir) * 0.008;
            m.quad(
                Stone,
                [p - width, tip - width * 0.48, tip + width * 0.48, p + width],
                ink(0x51432f),
            );
            m.tri(
                Stone,
                p + width,
                p,
                tip - dir * 0.047 + width * 7.,
                ink(0x67452d),
            );
        } else {
            leaf(m, p, &mut rng, c.wet);
        }
        if j == 0 {
            m.shade(p.with_y(0.008), 0.94, 0.49, 0.34);
        }
    }
    // Short-lived sun-bleached scraps, caught at the lip before the
    // gutter fills. The folds are small enough for a full snowpack to hide.
    if sample(seed ^ 469) < 0.21 && c.metal < 0.28 {
        let p = vec3(center, 0.012, front + 0.159);
        let a = rng.dir() * rng.range(0.082, 0.153);
        let b = Vec3::Y.cross(a) * 0.52;
        let cream = ink(0xc9b896).lerp(ink(0x645841), (c.wet + c.metal).min(1.));
        let ridge = p + Vec3::Y * 0.019;
        m.shade(p - Vec3::Y * 0.004, 0.41, 0.28, 0.54);
        m.quad(Stone, [p - a - b, ridge - b, ridge + b, p - a + b], cream);
        m.quad(
            Stone,
            [ridge - b, p + a - b, p + a + b * 0.59, ridge + b],
            cream * 0.73,
        );
    }
}

/// Extrude the asymmetric running surface from the field side to the
/// flangeway. The rolled edge is bright where the tread polished it. As
/// steel is lost the crown settles into the tar and the slot fills in.
fn rail_head(m: &mut Canvas, p: Vec3, sign: f32, span: f32, age: f32, gap: f32) {
    let steel = ink(0x655f56).lerp(ink(0x783c21), age);
    let crown = ink(0xb0aa9f).lerp(steel, age);
    let slot = ink(0x141517).lerp(ink(0x443426), gap);
    let profile = [
        (0.148, 0.009, slot),
        (0.079, 0.018, steel * 0.45),
        (0.061, 0.031, steel),
        (0.042, 0.037, crown * 0.71),
        (-0.002, 0.038, crown),
        (-0.016, 0.033, crown * 1.12),
        (-0.023, 0.013, slot),
        (-0.069, 0.013, slot),
        (-0.075, 0.026, steel * 0.57),
        (-0.103, 0.026, steel),
        (-0.136, 0.009, slot),
    ];
    let run = Vec3::X * sign * span;
    let start = |(d, h, _): (f32, f32, Tone)| p - run * 0.5 + vec3(0., h - gap * 0.029, d * sign);
    for edges in profile.windows(2) {
        let a = start(edges[0]);
        let b = start(edges[1]);
        let u = edges[0].2;
        let v = edges[1].2;
        m.gradient(Metal, [a, a + run, b + run, b], [u, u, v, v]);
    }
}

/// Only the near mesh needs the grooves and individual joint plates.
/// At distance adjacent lengths still share one extrusion.
pub(super) fn track(m: &mut Canvas, scene: Scene, z: f32, sign: f32, key: u64, rust: Tone) {
    let count = if scene.far() { 10 } else { 30 };
    let step = 60. / count as f32;
    let mut start = -30.;
    for i in 0_u64..count {
        let x = -30. + (i as f32 + 0.5) * step;
        let p = vec3(x, 0.022, z + 0.133 * sign);
        let c = cell(m, scene, p);
        let age = c.metal;
        let gap = rail_gap(remains(m, scene, p), sample(key ^ (i + 62)));
        if !scene.near() {
            let mut rail = |x: f32, span: f32, cut: f32| {
                if span <= 0.04 {
                    return;
                }
                let y = 0.019 - cut * 0.026;
                m.ground(Stone, vec3(x, 0.015, z), span, 0.29, ink(0x282624));
                if !scene.far() {
                    m.block(Metal, vec3(x, y, z), vec3(span, 0.035, 0.132), rust);
                }
                m.ground(
                    Metal,
                    vec3(x, y + 0.019, z + sign * 0.021),
                    span,
                    0.052,
                    ink(0xb4afa2).lerp(rust, age),
                );
            };
            if gap > 0. || i + 1 == count {
                let end = if gap > 0. { x - step * 0.5 } else { 30. };
                rail((end + start) * 0.5, end - start, 0.);
                if gap > 0. {
                    rail(x, step * (1. - gap), gap);
                }
                start = x + step * 0.5;
            }
            continue;
        }
        let span = step * (1. - gap);
        if span < 0.04 {
            continue;
        }
        rail_head(m, vec3(x, 0., z), sign, span, age, gap);
        if gap > 0.18 {
            continue;
        }
        let mut rng = Rng(hash(key ^ (497 + i)));
        let steel = ink(0x625851).lerp(ink(0x73371f), age);
        let stain = ink(0x3c3026).lerp(ink(0x75401e), age * 0.47);
        let p = p.with_x(x + rng.range(-0.11, 0.11));
        m.patch(
            Road,
            p.with_y(0.005),
            vec2(rng.range(0.11, 0.34), rng.range(0.073, 0.17)),
            8,
            rng.0,
            stain,
        );
        m.ground(Metal, p, 0.187, 0.121, steel * 0.58);
        if sample(key ^ i) > age * 0.63 {
            let a = p.with_y(0.031);
            let b = a - Vec3::Z * sign * 0.072 + Vec3::Y * 0.009;
            m.rect(Metal, (a + b) * 0.5, Vec3::X * sign * 0.091, b - a, steel);
            for dx in [-0.061, 0.061] {
                m.ground(
                    Metal,
                    p + vec3(dx, 0.003, 0.024 * sign),
                    0.038,
                    0.038,
                    steel * 1.51,
                );
            }
        }
        if i.is_multiple_of(5) {
            m.ground(Stone, vec3(x, 0.039, z), 0.019, 0.211, ink(0x28231e));
        }
        // Broken asphalt crumbs and blown grit lodged against the rail.
        for _ in 0..(rng.range(0., 4.) + c.damage * 2.) as usize {
            let a = vec3(
                x + rng.range(-0.89, 0.89),
                0.003,
                z + rng.range(0.17, 0.49) * sign,
            );
            let u = rng.dir() * rng.range(0.015, 0.057);
            let v = Vec3::Y.cross(u) * 0.69;
            let top = a + Vec3::Y * rng.range(0.011, 0.034);
            let grit = rgb(&[0x776954, 0x544b3f, 0x3d3932, 0x8f806c], rng.0);
            m.tri(Stone, a - u, a - v, top, grit * 0.71);
            m.tri(Stone, a - v, a + u, top, grit);
            m.tri(Stone, a + u, a - u + v, top, grit * 1.14);
        }
        if rng.f() < 0.32 && c.snow < 12. {
            let a = vec3(
                x + rng.range(-0.78, 0.78),
                0.012,
                z + sign * rng.range(0.21, 0.52),
            );
            leaf(m, a, &mut rng, c.wet);
        }
    }
}

fn rail_gap(r: district::Remains, variation: f32) -> f32 {
    let reduced = (r.loss_mm / 4.2).max(obscured(r));
    ((reduced - 0.12 - variation * 0.41) * 2.4).clamp(0., 1.)
}

#[cfg(test)]
mod tests {
    use super::*;
    use district::Remains;

    #[test]
    fn buried_asphalt_and_established_marsh_change_the_visible_mantle_only() {
        let mut t = district::Timeline::new(1979);
        let i = t
            .map
            .sites
            .iter()
            .position(|s| s.surface == Surface::Asphalt)
            .unwrap();
        let turf = &mut t.now.land.bed[i].marsh;
        assert_eq!(mantle_finish(*turf, 0., 0.), Silt);
        turf.sediment_mm = 160.;
        turf.imported_mm = 160.;
        turf.short = 0.38;
        turf.tall = 0.24;
        assert_eq!(mantle_finish(*turf, 0., 0.), Heath);
        assert_ne!(
            crate::world::botany::marsh::thatch(*turf, 182.),
            crate::world::botany::marsh::thatch(*turf, 30.)
        );
        assert!(crate::world::terrain::mobile(&t.map, &t.now, i));
        assert_eq!(t.now.remains[i].cover_mm, 0.);
    }

    #[test]
    fn rail_and_markings_disappear_at_all_distances() {
        use crate::world::Detail;
        use district::{DEFAULT_SEED, Timeline};
        let mut t = Timeline::new(DEFAULT_SEED);
        for (lost, r) in [
            (false, Remains::default()),
            (
                true,
                Remains {
                    breakup: 0.91,
                    cover_mm: 119.,
                    loss_mm: 5.,
                    ..Default::default()
                },
            ),
        ] {
            t.now.remains.fill(r);
            for detail in [Detail::Near, Detail::Middle, Detail::Far] {
                let s = Scene {
                    block: 9,
                    detail,
                    map: &t.map,
                    state: &t.now,
                };
                let mut m = Canvas::default();
                track(&mut m, s, 0.79, 1., 8, Vec3::ONE);
                assert_eq!(m.bake().is_empty(), lost);
                let mut m = Canvas::default();
                marking(
                    &mut m,
                    s,
                    Vec3::ZERO,
                    vec2(3.4, 0.58),
                    Vec3::ONE,
                    Vec3::ZERO,
                );
                assert_eq!(m.bake().is_empty(), lost);
            }
        }
    }

    #[test]
    fn burial_and_corrosion_remove_exposed_hardware_independently() {
        let mut r = Remains::default();
        assert_eq!(obscured(r), 0.);
        assert_eq!(rail_gap(r, 0.), 0.);
        r.loss_mm = 4.5;
        assert_eq!(rail_gap(r, 1.), 1.);
        r.loss_mm = 0.;
        r.breakup = 0.45;
        let initial = obscured(r);
        r.cover_mm = 74.;
        assert!(obscured(r) > initial && obscured(r) < 1.);
        r.cover_mm = 125.;
        assert_eq!(rail_gap(r, 1.), 1.);
        assert!(island_threshold(9, 240.) < 1.);
    }
}
