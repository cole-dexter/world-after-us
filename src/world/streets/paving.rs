//! Built in each street's rotated frame, looking out from its block (+Z).
//! Samples are in district coordinates so weathering agrees with the
//! inspector. No global random stream or independent clock.
use super::*;

fn cell(m: &Canvas, scene: Scene, p: Vec3) -> district::Cell {
    let at = m.at(p);
    scene.state.cells[index(at.x, at.z)]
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
        let curb = cell(m, scene, vec3(x, 0., 23.9));
        let street = cell(m, scene, vec3(x, 0., 24.7));
        let tint = concrete * rng.range(0.76, 1.12);
        let tilt = if i == 0 || i == 23 { 0. } else { curb.damage };
        let front = 24.09 + rng.range(-0.057, 0.097) * tilt;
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
            let tint = concrete * rng.range(0.72, 1.06);
            let mut corners = points(p, Vec3::X * (right - left), Vec3::NEG_Z * 1.845);
            for v in &mut corners {
                v.y += rng.range(-0.009, 0.012) * wear;
            }
            m.gradient(Stone, corners, [tint * 0.9, tint * 0.96, tint, tint * 0.92]);
            let [a, b, _, _] = corners;
            m.quad(Stone, [a.with_y(C), b.with_y(C), b, a], tint * 0.43);
        }
    }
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
pub(super) fn track(m: &mut Canvas, scene: Scene, z: f32, sign: f32, key: u64) {
    m.ground(
        Stone,
        vec3(0., 0.022, z - 0.092 * sign),
        60.,
        0.044,
        ink(0x141516),
    );
    for i in 0_u64..30 {
        let p = vec3(i as f32 * 2. - 29., 0.017, z + 0.13 * sign);
        let age = cell(m, scene, p).metal;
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
