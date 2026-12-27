//! Vehicles use the site's integrated exposure of outdoor metal. Moss
//! needs both weathered paint and actual plant or litter cover.
use super::*;
use crate::world::botany::tuft;

mod saloon;

/// Near panes have no backing plate. Broken windows retain the same
/// fragment pattern as their seals weather. Distant ones keep a proxy.
fn glazing(m: &mut Canvas, center: Vec3, size: Vec2, glass: Tone, wear: f32, key: u64, open: bool) {
    let mut rng = Rng(key ^ 35);
    if open {
        saloon::rim(
            m,
            center - Vec3::Z * 0.015,
            size + Vec2::splat(0.040),
            size - Vec2::splat(0.011),
            0.047,
            ink(0x282a25),
        );
    } else {
        m.front(
            Metal,
            center - Vec3::Z * 0.006,
            size.x + 0.045,
            size.y + 0.045,
            ink(0x1b201e),
        );
    }
    let surface = if open { Pane } else { Glass };
    if wear < rng.range(0.57, 1.13) {
        m.gradient(
            surface,
            points(center, Vec3::X * size.x, Vec3::Y * size.y),
            [glass * 0.22, glass * 0.37, glass * 1.45, glass * 2.06],
        );
        return;
    }
    if !open {
        m.front(Stone, center, size.x, size.y, ink(0x141e1b));
    }
    let tint = ink(0x557474);
    for edge in [-1., 1.] {
        for j in 0..4 {
            let a = center + vec3((j as f32 / 4. - 0.5) * size.x, edge * size.y * 0.5, 0.004);
            let b = a + Vec3::X * (size.x * 0.25);
            let v = a + vec3(
                rng.range(0., 0.24) * size.x,
                -edge * rng.range(0.034, 0.28),
                0.002,
            );
            if edge > 0. {
                m.tri(surface, b, a, v, tint * 1.29);
            } else {
                m.tri(surface, a, b, v, tint * 0.64);
            }
        }
    }
}

/// A narrow trail of leaves with an anchored stem. The scale is smaller
/// than the ivy curtains on the masonry.
fn creeper(m: &mut Canvas, start: Vec3, extent: Vec3, cover: f32, key: u64) {
    if cover < 0.17 {
        return;
    }
    let mut rng = Rng(key);
    let length = extent.length() * cover;
    let direction = extent.normalize();
    let mut previous = start;
    for i in 1..=(length / 0.155) as usize {
        let p = start + direction * (i as f32 * 0.155) + vec3(rng.range(-0.088, 0.088), 0., 0.);
        m.tube(Stone, previous, p, 0.021, 0.016, 4, ink(0x53452c));
        let w = rng.range(0.21, 0.47);
        let tint = rgb(&[0x5a703b, 0x779835, 0x48642a], rng.0);
        m.square(
            Herb,
            points(p + Vec3::Z * 0.04, Vec3::X * w, Vec3::Y * (w * 1.46)),
            [vec3(0., 0.6, 0.8); 4],
            stamp(3, 2),
            [tint * 0.68, tint * 0.81, tint * 1.42, tint * 1.3],
        );
        previous = p;
    }
}

pub(super) fn tram(m: &mut Canvas, age: f32, growth: f32, near: bool, glazing_wear: f32) {
    let rust = ink(0x94492c);
    let enamel = ink(0x237878).lerp(rust, age * 0.71);
    let cream = ink(0xf2dbac).lerp(ink(0x907156), age * 0.73);
    let trim = ink(0xc38646).lerp(rust, age);
    let dark = ink(0x283636).lerp(ink(0x583829), age);
    let glass = ink(0x445e66).lerp(ink(0x222d2b), glazing_wear);
    m.shade(Vec3::Y * 0.046, 4.7, 16., 0.94);
    m.block(Metal, vec3(0., 0.49, 0.), vec3(2.08, 0.64, 10.85), dark);
    for z in [-3.91, -3., 3., 3.91] {
        m.tube(
            Metal,
            vec3(-0.99, 0.38, z),
            vec3(0.99, 0.38, z),
            0.35,
            0.35,
            14,
            dark,
        );
    }
    if near {
        saloon::fit(m, age, growth, glazing_wear, trim, cream, dark);
    }
    // Curved corners, kick panels, broad enamel band and painted roof.
    for (y, h, w, d, c) in [
        (0.7, 0.34, 2.59, 11.4, enamel),
        (1.18, 0.67, 2.64, 11.47, enamel),
        (1.53, 0.095, 2.67, 11.51, trim),
        (1.64, 0.15, 2.65, 11.48, cream),
        (2.27, 1.19, 2.48, 11.23, dark),
        (3., 0.37, 2.64, 11.47, cream),
        (3.22, 0.14, 2.75, 11.6, dark),
        (3.35, 0.18, 2.55, 11.42, ink(0x767671)),
        (3.49, 0.12, 2.11, 10.91, ink(0x666259)),
    ] {
        let r = 0.29;
        let x = w * 0.5;
        let z = d * 0.5;
        // Four tangent points per corner in the near mesh. Keep only
        // the chamfer at distance.
        let slices = if near { 3 } else { 1 };
        let point = |j: usize| {
            let corner = j / (slices + 1) % 4;
            let dx = if corner < 2 { 1. } else { -1. };
            let dz = if corner == 1 || corner == 2 { -1. } else { 1. };
            let t = (j % (slices + 1)) as f32 / slices as f32;
            let (sn, cs) = ((corner as f32 + t) * FRAC_PI_2).sin_cos();
            vec3(dx * (x - r) + sn * r, y, dz * (z - r) + cs * r)
        };
        for j in 0..4 * (slices + 1) {
            let a = point(j);
            let b = point(j + 1);
            let opening = near && (2.0..2.6).contains(&y);
            if opening && j % (slices + 1) == slices {
                continue;
            }
            let wall = points((a + b) * 0.5, b - a, Vec3::Y * h);
            m.gradient(Metal, wall, [c * 0.74, c * 0.74, c, c]);
            if near && (1.0..2.8).contains(&y) {
                continue;
            }
            m.tri(
                Metal,
                Vec3::Y * (y + h * 0.5),
                a + Vec3::Y * h * 0.5,
                b + Vec3::Y * h * 0.5,
                c,
            );
        }
    }
    for d in [-1., 1.] {
        m.facing(Vec3::Z * 5.757 * d, Vec3::Z * d, |m| {
            m.block(Metal, vec3(0., 0.59, 0.03), vec3(2.23, 0.158, 0.29), dark);
            m.ledge(Metal, vec3(0., 2.99, -0.01), vec3(1.95, 0.359, 0.041), dark);
            m.front(Stone, vec3(0., 2.99, 0.015), 1.84, 0.314, ink(0x171a19));
            lettering(m, vec3(0., 2.99, 0.024), "07 QUAY", 0.213, ink(0xffcf7d));
            for col in [-1., 0., 1.] {
                let x = col * 0.68;
                if near {
                    saloon::rim(
                        m,
                        vec3(x, 2.28, -0.062),
                        vec2(0.68, 1.21),
                        vec2(0.582, 1.05),
                        0.116,
                        cream,
                    );
                } else {
                    m.ledge(Metal, vec3(x, 2.28, -0.062), vec3(0.68, 1.21, 0.098), cream);
                }
                glazing(
                    m,
                    vec3(x, 2.28, 0.002),
                    vec2(0.582, 1.05),
                    glass,
                    glazing_wear,
                    0x5ab1 + (col + 1.) as u64,
                    near,
                );
                if near {
                    m.front(Metal, vec3(x, 2.56, 0.021), 0.59, 0.049, dark);
                    m.rod(
                        Metal,
                        vec3(x, 1.75, 0.016),
                        vec3(x - 0.178, 2.172, 0.028),
                        0.014,
                        dark,
                    );
                    m.rod(
                        Metal,
                        vec3(x - 0.15, 1.92, 0.031),
                        vec3(x - 0.209, 2.45, 0.031),
                        0.016,
                        dark,
                    );
                    m.tube(
                        Metal,
                        vec3(x, 1.75, 0.003),
                        vec3(x, 1.75, 0.04),
                        0.031,
                        0.025,
                        8,
                        dark,
                    );
                }
            }
            for side in [-1., 1.] {
                let a = vec3(0.851 * side, 1.065, -0.04);
                m.tube(Metal, a, a + Vec3::Z * 0.116, 0.189, 0.163, 12, dark);
                if near {
                    lamp(m, a + Vec3::Z * 0.117, 0.16, cream);
                    let marker = vec3(0.86 * side, 1.365, -0.021);
                    m.tube(
                        Metal,
                        marker,
                        marker + Vec3::Z * 0.057,
                        0.077,
                        0.067,
                        10,
                        dark,
                    );
                    m.tube(
                        Glass,
                        marker + Vec3::Z * 0.057,
                        marker + Vec3::Z * 0.069,
                        0.052,
                        0.044,
                        10,
                        ink(0xb22918),
                    );

                    let bracket = vec3(1.152 * side, 2.586, -0.103);
                    let mount = vec3(side * 1.46, 2.55, 0.082);
                    m.rod(Metal, bracket, mount, 0.019, dark);
                    m.rod(Metal, bracket + Vec3::Y * 0.136, mount, 0.016, dark);
                    m.block(
                        Metal,
                        mount - Vec3::Y * 0.142,
                        vec3(0.162, 0.30, 0.052),
                        dark,
                    );
                    m.block(
                        Glass,
                        mount - vec3(0., 0.14, 0.027),
                        vec3(0.142, 0.27, 0.01),
                        glass,
                    );
                    for i in 0..4 {
                        m.front(
                            Stone,
                            vec3(side * 0.50, 0.936 + i as f32 * 0.065, -0.017),
                            0.199,
                            0.031,
                            dark,
                        );
                    }
                } else {
                    m.front(Glass, a + Vec3::Z * 0.118, 0.21, 0.21, cream);
                }
            }
            if near {
                m.front(Metal, vec3(0., 0.62, 0.177), 2.18, 0.025, trim);
                m.ledge(
                    Metal,
                    vec3(0., 0.387, 0.418),
                    vec3(0.258, 0.218, 0.12),
                    dark * 0.68,
                );
                m.tube(
                    Metal,
                    vec3(0., 0.383, 0.474),
                    vec3(0., 0.383, 0.491),
                    0.079,
                    0.067,
                    10,
                    trim,
                );
                for i in -5..=5 {
                    m.rod(
                        Metal,
                        vec3(i as f32 * 0.192, 0.57, 0.103),
                        vec3(i as f32 * 0.192, 0.214, 0.121),
                        0.021,
                        dark,
                    );
                }
                m.rod(
                    Metal,
                    vec3(-1.012, 0.215, 0.121),
                    vec3(1.012, 0.215, 0.121),
                    0.026,
                    dark,
                );
                if age > 0.17 {
                    let mut rng = Rng(318);
                    for _ in 0..(age * 91.) as usize {
                        let a = vec3(rng.range(-0.98, 0.98), rng.range(0.94, 1.447), -0.015);
                        corrosion(m, a, age, &mut rng);
                    }
                }
                creeper(
                    m,
                    vec3(-0.93, 3.22, 0.102),
                    vec3(0.16, -2.67, 0.),
                    growth,
                    0xb205,
                );
                creeper(
                    m,
                    vec3(0.87, 0.27, 0.196),
                    vec3(0.11, 3.09, -0.12),
                    growth,
                    0xa37,
                );
            }
            lettering(m, vec3(0., 1.1, 0.03), "216", 0.21, cream);
            m.ledge(Metal, vec3(0., 0.4, 0.21), vec3(0.44, 0.16, 0.44), dark);
        });
        m.facing(Vec3::X * d * 1.335, Vec3::X * d, |m| {
            for j in -4..=4 {
                let x = j as f32 * 1.17;
                if j == 3 || j == -4 {
                    if near {
                        saloon::doors(m, x, dark);
                    } else {
                        m.ledge(Metal, vec3(x, 1.71, 0.), vec3(1.09, 2.22, 0.111), dark);
                    }
                    for dx in [-0.247, 0.247] {
                        glazing(
                            m,
                            vec3(x + dx, 2.11, 0.068),
                            vec2(0.405, 1.06),
                            glass,
                            glazing_wear,
                            (j + 748) as u64,
                            near,
                        );
                        if near {
                            let p = vec3(x + dx * 0.24, 1.488, 0.089);
                            m.rod(Metal, p - Vec3::Y * 0.259, p + Vec3::Y * 0.259, 0.019, trim);
                            m.front(Metal, vec3(x + dx, 0.72, 0.066), 0.41, 0.092, trim);
                        }
                        m.front(Metal, vec3(x + dx, 1.09, 0.063), 0.41, 0.79, enamel);
                    }
                    m.block(Metal, vec3(x, 0.48, 0.092), vec3(1.04, 0.109, 0.23), dark);
                } else {
                    if near {
                        saloon::rim(
                            m,
                            vec3(x, 2.25, -0.089),
                            vec2(1.17, 1.23),
                            vec2(1.041, 1.01),
                            0.092,
                            cream,
                        );
                    } else {
                        m.front(Stone, vec3(x, 2.25, -0.057), 1.17, 1.23, cream);
                    }
                    glazing(
                        m,
                        vec3(x, 2.25, -0.04),
                        vec2(1.041, 1.01),
                        glass,
                        glazing_wear,
                        (j + 44) as u64,
                        near,
                    );
                    if near && j % 2 == 0 {
                        creeper(
                            m,
                            vec3(x - 0.07, 3.22, 0.09),
                            vec3(-0.28, -2.81, 0.),
                            growth,
                            (j + 99) as u64,
                        );
                    }
                    m.front(Metal, vec3(x, 2.56, -0.03), 1.05, 0.04, dark);
                    if near {
                        for n in [-0.5, 0., 0.5] {
                            m.front(Metal, vec3(x + n, 1.39, 0.016), 0.036, 0.036, trim);
                        }
                    }
                }
            }
            if near {
                for x in [-3.91, -3., 3., 3.91] {
                    let axle = vec3(x, 0.388, -0.351);
                    m.tube(
                        Metal,
                        axle,
                        axle + Vec3::Z * 0.128,
                        0.352,
                        0.348,
                        14,
                        dark * 0.69,
                    );
                    m.tube(
                        Metal,
                        axle + Vec3::Z * 0.129,
                        axle + Vec3::Z * 0.18,
                        0.143,
                        0.127,
                        10,
                        dark * 1.17,
                    );
                }
                for z in [-3.453, 3.453] {
                    m.ledge(
                        Metal,
                        vec3(z, 0.458, -0.144),
                        vec3(1.35, 0.153, 0.091),
                        dark,
                    );
                }
                if d > 0. {
                    for x in [-4.34, 3.89] {
                        m.ledge(
                            Metal,
                            vec3(x, 3.557, -1.333),
                            vec3(1.074, 0.122, 1.161),
                            dark,
                        );
                        for i in 0..8 {
                            m.block(
                                Metal,
                                vec3(x - 0.42 + i as f32 * 0.124, 3.639, -1.333),
                                vec3(0.053, 0.058, 1.094),
                                ink(0x848278),
                            );
                        }
                    }
                }
            }
            lettering(m, vec3(-0.4, 1.1, 0.019), "BELLWATER", 0.3, cream);
        });
    }
    m.block(Metal, vec3(0., 3.61, 0.62), vec3(1.51, 0.27, 3.61), dark);
    if age < 0.78 {
        for d in [-0.43, 0.43] {
            let p = vec3(d, 3.69, 0.4);
            for v in [-1., 1.] {
                let mid = p + vec3(0., 0.58, 0.79 * v);
                m.rod(Metal, p, mid, 0.048, dark);
                m.rod(Metal, mid, vec3(d, 4.89, 0.4), 0.047, dark);
            }
        }
        m.rod(
            Metal,
            vec3(-0.89, 4.89, 0.4),
            vec3(0.89, 4.89, 0.4),
            0.037,
            dark,
        );
    }
    if near && growth > 0.08 {
        let mut rng = Rng(0x41ca);
        for _ in 0..(growth * 106.) as usize {
            let x = rng.range(-0.94, 0.94);
            let z = rng.range(-5.16, 5.16);
            if x.abs() < 0.77 && (z - 0.62).abs() < 1.86 {
                continue;
            }
            let p = vec3(x, 3.56, z);
            m.patch(Stone, p, vec2(0.22, 0.39), 8, rng.0, ink(0x536531));
            tuft(m, p, rng.range(0.13, 0.64), &mut rng, 1);
        }
        for d in [-1., 1.] {
            for _ in 0..(growth * 18.) as usize {
                let p = vec3(rng.range(-1.06, 1.06), 0.674, 5.845 * d);
                tuft(m, p, rng.range(0.17, 0.74), &mut rng, 1);
            }
        }
    }
}

mod car;

/// Rotate a profile around local +Z. Concentric parts share edges without
/// the caps inside a stack of cylinders.
fn lathe(
    m: &mut Canvas,
    center: Vec3,
    n: usize,
    start: (f32, f32),
    profile: &[(f32, f32, Finish, Tone)],
) {
    let mut prev = Vec3::X;
    for i in 1..=n {
        let (s, c) = (i as f32 * TAU / n as f32).sin_cos();
        let next = vec3(c, s, 0.);
        let mut a = center + Vec3::Z * start.1 + prev * start.0;
        let mut b = center + Vec3::Z * start.1 + next * start.0;
        for &(r, z, f, tint) in profile {
            let q = center + Vec3::Z * z;
            if r == 0. {
                m.tri(f, a, b, q, tint);
            } else {
                let u = q + prev * r;
                let v = q + next * r;
                m.quad(f, [a, b, v, u], tint);
                (a, b) = (u, v);
            }
        }
        prev = next;
    }
}

fn lamp(m: &mut Canvas, center: Vec3, r: f32, chrome: Tone) {
    let lens = ink(0xd9d3b8);
    lathe(
        m,
        center,
        16,
        (r, 0.),
        &[
            (r * 0.94, r * 0.23, Metal, chrome * 0.46),
            (r * 0.825, r * 0.28, Metal, chrome),
            (r * 0.79, r * 0.18, Metal, ink(0x252721)),
            (r * 0.51, r * 0.29, Glass, lens * 0.53),
            (0., r * 0.34, Glass, lens),
        ],
    );
}

/// Jagged chips with a tapered streak below each patch of exposed metal.
fn corrosion(m: &mut Canvas, center: Vec3, wear: f32, rng: &mut Rng) {
    let size = rng.range(0.008, 0.046) * wear;
    let offset = |x, y| center + vec3(x, y, 0.) * size;
    let tint = rgb(&[0xffe0bc, 0xe2dad7, 0xbab7b4, 0xfddfb7], rng.0);
    let a = offset(-0.91, 0.14);
    let b = offset(rng.range(-0.66, 0.57), -rng.range(0.65, 2.8));
    let c = offset(rng.range(0.44, 1.26), 0.24);
    let d = offset(-0.21, rng.range(0.37, 1.17));
    let p = [a, b, c, d];
    m.square(
        Oxide,
        p,
        [Vec3::Z; 4],
        p.map(|v| vec2(v.x, -v.y)),
        [tint * 0.61, tint * 1.32, tint, tint * 0.45],
    );
}

pub(super) fn car(
    m: &mut Canvas,
    age: f32,
    growth: f32,
    near: bool,
    key: u64,
    rubber: f32,
    glazing: f32,
) {
    car::build(m, age, growth, near, key, rubber, glazing);
}

/// Once the joints let go the sheet metal folds down onto the frame.
/// The car and tram keep their original axle spacing. Remaining strength
/// controls the height of the wreck and which ribs still support a roof.
pub(super) fn shell(m: &mut Canvas, tram: bool, strength: f32, key: u64, near: bool) {
    let (half, length, bays, rise) = if tram {
        (1.18, 5.39, 9, 2.75)
    } else {
        (0.82, 1.96, 5, 1.16)
    };
    let strut = if tram { 0.063 } else { 0.034 };
    // The scan supplies the oxide hue. Darken recessed iron and brighten
    // broken edges without tinting them a second time.
    let oxide = Vec3::splat(0.74);
    let iron = Vec3::splat(0.34);
    let rust = Vec3::splat(0.97);
    let thickness = strut * (0.42 + 0.58 * strength);
    let pitch = 2. * length / bays as f32;
    let z = |i: u64| -length + pitch * i as f32;
    m.shade(Vec3::Y * 0.043, half * 3.72, length * 2.83, 0.71 * strength);

    let foot = |i: u64, side: f32| vec3(half * side, thickness, z(i));
    let rib = |i: u64, side: f32| {
        let mut rng = Rng(hash(key ^ (781 + i)));
        let car_end = !tram && (i == 0 || i == bays);
        let arch = if car_end { 0.42 } else { 1. };
        let height = rise * arch * strength * rng.range(0.54, 1.);
        let drop = if sample(key ^ (i + 191)) > strength {
            0.27
        } else {
            1.
        };
        let lean = rng.range(-0.22, 0.28);
        foot(i, side)
            + vec3(
                (lean - 0.16 * side) * height,
                height * drop * (1. + side * lean),
                rng.range(-0.21, 0.18),
            )
    };
    for i in 0..=bays {
        let mut rng = Rng(hash(key ^ (101 + i)));
        let a = foot(i, -1.);
        let b = foot(i, 1.);
        let cross = rng.f() < strength || i == bays / 2;
        // Exposed cross-members and diaphragms lie directly on the road.
        if cross {
            m.tube(Oxide, a, b, thickness, thickness, 5, iron);
            if i < bays && strength > 0.39 {
                let rise = Vec3::Y * thickness;
                m.quad(
                    Oxide,
                    [
                        foot(i + 1, -1.) + rise,
                        foot(i + 1, 1.) + rise,
                        b + rise,
                        a + rise,
                    ],
                    iron * 0.83,
                );
            }
        }
        let cabin = if tram { i != bays } else { (2..4).contains(&i) };
        let roof = strength > 0.63 && cabin;
        for side in [-1., 1.] {
            let mut panel = Rng(hash(key ^ (i * 2 + if side > 0. { 240 } else { 241 })));
            let survives = panel.f();
            let from = foot(i, side);
            let top = rib(i, side);
            if cross || strength > 0.45 {
                m.tube(Oxide, from, top, thickness, thickness * 0.62, 4, oxide);
            }
            if i == bays {
                continue;
            }
            let next = foot(i + 1, side);
            if strength > 0.3 || survives < strength {
                m.tube(
                    Oxide,
                    from,
                    next,
                    thickness * 1.42,
                    thickness * 1.42,
                    5,
                    iron,
                );
            }
            if roof {
                m.tube(
                    Oxide,
                    top,
                    rib(i + 1, side),
                    thickness * 0.72,
                    thickness * 0.64,
                    4,
                    rust,
                );
            }
            if panel.f() < strength {
                let lip = from.lerp(top, if tram { 0.51 } else { 0.71 });
                let torn = next.lerp(rib(i + 1, side), panel.range(0.21, 0.63));
                // Rip the panel along the top and curl the torn edge outward.
                let tooth = lip.lerp(torn, 0.53) + vec3(side * 0.14, -0.19 * strength, 0.);
                let c = Vec3::splat(panel.range(0.54, 0.99));
                for (u, v) in [(next, torn), (torn, tooth), (tooth, lip)] {
                    m.tri(Oxide, from, u, v, c);
                    m.tri(Oxide, from, v, u, c * 0.81);
                }
            }
        }
        if roof {
            let a = rib(i, -1.);
            let b = rib(i, 1.);
            m.tube(Oxide, a, b, thickness, thickness, 5, oxide);
            if rng.f() < strength {
                let c = rib(i + 1, 1.);
                let d = rib(i + 1, -1.);
                let folded = c.lerp(d, rng.range(0.21, 0.82)) - Vec3::Y * 0.155;
                m.tri(Oxide, a, folded, b, rust);
                m.tri(Oxide, a, b, folded, oxide);
                m.tri(Oxide, b, folded, c, oxide);
                m.tri(Oxide, b, c, folded, iron);
            }
        }
    }
    // Wheel centres sink as the exposed castings thin. No rubber tyres,
    // windows, lettering, couplers or intact doors survive this stage.
    let axles: &[f32] = if tram {
        &[-3.91, -3., 3., 3.91]
    } else {
        &[-1.29, 1.32]
    };
    for &pos in axles {
        let r = (if tram { 0.343 } else { 0.177 }) * strength.sqrt();
        let axle = vec3(0., r, pos);
        let x = half * 0.91;
        m.tube(
            Oxide,
            axle - Vec3::X * x,
            axle + Vec3::X * x,
            r * 0.33,
            r * 0.33,
            5,
            iron,
        );
        for d in [-1., 1.] {
            let start = axle + Vec3::X * (d * x);
            let end = start + Vec3::X * (d * 0.13);
            m.tube(Oxide, start, end, r, r, if near { 12 } else { 8 }, oxide);
            if near {
                m.tube(
                    Oxide,
                    end,
                    end + Vec3::X * d * 0.052,
                    r * 0.48,
                    r * 0.41,
                    8,
                    iron,
                );
            }
        }
    }
    if !tram && strength > 0.27 {
        // The block is much heavier than the bonnet, which has slid down
        // over it on one side.
        let h = strength * 0.55;
        m.block(Oxide, vec3(-0.12, h * 0.5, 1.34), vec3(0.73, h, 0.53), iron);
        let sheet = [
            vec3(-0.73, 0.051, 1.98),
            vec3(0.54, 0.083, 2.04),
            vec3(0.61, h * 0.65, 1.04),
            vec3(-0.59, h + 0.09, 0.99),
        ];
        m.gradient(Oxide, sheet, [iron, oxide, rust, oxide]);
    }
}
