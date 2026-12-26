//! Built in each street's rotated frame, looking out from its block (+Z).
//! Samples are in district coordinates so weathering agrees with the
//! inspector. No global random stream or independent clock.
use super::*;

fn cell(m: &Canvas, scene: Scene, p: Vec3) -> district::Cell {
    let at = m.at(p);
    scene.state.cells[index(at.x, at.z)]
}

fn remains(m: &Canvas, scene: Scene, p: Vec3) -> district::Remains {
    let q = m.at(p);
    scene.state.remains[index(q.x, q.z)]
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

/// Shared corners blend the four adjoining samples, including across
/// chunk boundaries. Moist shade, leaf litter and pioneer grass affect
/// the colour of the new ground independently of the hard surface below.
fn earth(s: Scene, v: Vec3, original: Tone) -> Tone {
    let mut sum = Vec3::ZERO;
    for x in [-1., 1.] {
        for z in [-1., 1.] {
            let i = index(v.x + x, v.z + z);
            let c = s.state.cells[i];
            let r = s.state.remains[i];
            let tint = ink(0xa08056)
                .lerp(ink(0x54412b), (c.litter + c.wet * 0.46).min(1.))
                .lerp(ink(0x6d783f), c.grass * 0.82);
            sum += original.lerp(
                tint * (0.71 + sample(s.map.sites[i].key) * 0.54),
                obscured(r),
            );
        }
    }
    sum * 0.25
}

/// The original road and raised slab remain the physical datum. Clip
/// half-samples at the edge of the block, not at the centre of the street.
pub(super) fn substrate(m: &mut Canvas, s: Scene, road: Tone, concrete: Tone) {
    let [bx, bz] = block_center(s.block);
    for j in 0..=15 {
        for k in 0..=15 {
            let x = bx - 30. + j as f32 * 4.;
            let z = bz - 30. + k as f32 * 4.;
            let i = index(x, z);
            let site = s.map.sites[i];
            let c = s.state.cells[i];
            let r = s.state.remains[i];
            let amount = obscured(r);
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
            let corners = [lo.with_z(hi.z), hi, hi.with_z(lo.z), lo];
            m.gradient(Road, corners, corners.map(|v| earth(s, v, base)));
            // One deterministic owner for details on shared boundaries.
            if district::block_at(x, z) != s.block || amount < 0.055 {
                continue;
            }
            let mut rng = Rng(hash(site.key ^ 0xa12));
            let mut p = vec3(x, lo.y, z);
            let count = if s.near() { 3 } else { 1 };
            for _ in 0..count {
                let axis = rng.dir();
                let size = rng.range(1.7, 4.1) * amount.sqrt();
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
                m.square(
                    Moss,
                    points(q, axis * size, Vec3::Y.cross(axis) * (size * 0.72)),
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
                let q = p + rng.dir() * rng.range(0.1, 0.53);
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
        if ta.max(tb) < 0.09 {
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
        let shade = road * (0.32 - 0.16 * street.wet);
        let deep = shade * 0.46;
        let a = vec3(x - 1., 0.006, front - 0.014);
        let b = a.with_x(x + 1.);
        let c = b.with_z(24.25);
        let d = a.with_z(24.25);
        m.gradient(Road, [d, c, b, a], [shade, shade, deep, deep]);
        m.gradient(
            Road,
            [d.with_z(24.64), c.with_z(24.64), c, d],
            [road, road, shade, shade],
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
            if split > island_threshold(seed ^ (421 + row * 53 + i), r.cover_mm) {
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
            m.gradient(Stone, corners, [tint * 0.9, tint * 0.96, tint, tint * 0.92]);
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

fn litter(m: &mut Canvas, x: f32, front: f32, c: district::Cell, seed: u64) {
    let mut rng = Rng(hash(seed ^ 5124));
    let density = (c.litter * 0.84 + c.clog * 0.61 + c.damage * 0.25).min(1.);
    let count = (rng.range(0., 4.) + density * 8.) as usize;
    let center = x + rng.range(-0.51, 0.51);
    for _ in 0..count {
        let p = vec3(
            center + rng.range(-0.44, 0.44),
            rng.range(0.012, 0.02),
            front + 0.063 + 0.58 * rng.f().powi(2),
        );
        let dir = rng.dir();
        let len = rng.range(0.038, 0.107);
        let side = Vec3::Y.cross(dir) * len * 0.41;
        let a = p - dir * len;
        let b = p + dir * len + Vec3::Y * rng.range(0.002, 0.018);
        let color = rgb(&[0xad773f, 0x806032, 0x59412a, 0x655a39, 0xb69756], rng.0)
            .lerp(ink(0x44351f), c.wet * 0.65);
        m.tri(Stone, a, b, p + side + Vec3::Y * 0.012, color);
        m.tri(Stone, b, a, p - side + Vec3::Y * 0.009, color * 0.65);
    }
}

/// Recessed flangeway on the inside of the rail, fasteners on the outside.
/// Corrosion darkens the hardware and eventually leaves missing clips.
pub(super) fn track(m: &mut Canvas, scene: Scene, z: f32, sign: f32, key: u64, rust: Tone) {
    let count = if scene.far() { 10 } else { 30 };
    let step = 60. / count as f32;
    // Keep contiguous lengths in a single extrusion, including both
    // full-length rails on the intact street.
    let mut start = -30.;
    for i in 0_u64..count {
        let x = -30. + (i as f32 + 0.5) * step;
        let p = vec3(x, 0.017, z + 0.13 * sign);
        let age = cell(m, scene, p).metal;
        let gap = rail_gap(remains(m, scene, p), sample(key ^ (i + 62)));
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
            if scene.near() {
                m.ground(
                    Stone,
                    vec3(x, 0.022, z - 0.092 * sign),
                    span,
                    0.044,
                    ink(0x141516),
                );
            }
        };
        if gap > 0. || i + 1 == count {
            let end = if gap > 0. { x - step * 0.5 } else { 30. };
            rail((end + start) * 0.5, end - start, 0.);
            if gap > 0. {
                rail(x, step * (1. - gap), gap);
            }
            start = x + step * 0.5;
        }
        if !scene.near() {
            continue;
        }
        if gap > 0.18 {
            continue;
        }
        let steel = ink(0x625851).lerp(ink(0x73371f), age);
        m.ground(Metal, p, 0.21, 0.121, steel * 0.58);
        if sample(key ^ i) > age * 0.63 {
            let a = p.with_y(0.031);
            let b = a - Vec3::Z * sign * 0.072 + Vec3::Y * 0.013;
            m.rect(Metal, (a + b) * 0.5, Vec3::X * sign * 0.091, b - a, steel);
            m.ground(Metal, a + Vec3::Y * 0.005, 0.051, 0.05, steel * 1.54);
        }
        if i.is_multiple_of(5) {
            m.ground(
                Stone,
                p.with_z(z).with_y(0.042),
                0.022,
                0.136,
                ink(0x28231e),
            );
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
