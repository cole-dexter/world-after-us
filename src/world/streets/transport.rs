//! Vehicles use the site's integrated exposure of outdoor metal. Moss
//! needs both weathered paint and actual plant or litter cover.
use super::*;
use crate::world::botany::tuft;

/// Broken panes expose the dark recess behind each frame. The same keyed
/// edges survive subsequent rebuilds as corrosion advances around the seal.
fn glazing(m: &mut Canvas, center: Vec3, size: Vec2, glass: Tone, wear: f32, key: u64) {
    let mut rng = Rng(key ^ 35);
    if wear < rng.range(0.57, 1.13) {
        m.gradient(
            Glass,
            points(center, Vec3::X * size.x, Vec3::Y * size.y),
            [glass * 0.48, glass * 0.5, glass * 1.31, glass * 1.76],
        );
        return;
    }
    m.front(Stone, center, size.x, size.y, ink(0x141e1b));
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
                m.tri(Glass, b, a, v, tint * 1.29);
            } else {
                m.tri(Glass, a, b, v, tint * 0.64);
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

pub(super) fn tram(m: &mut Canvas, age: f32, growth: f32, near: bool) {
    let rust = ink(0x94492c);
    let enamel = ink(0x237878).lerp(rust, age * 0.71);
    let cream = ink(0xf2dbac).lerp(ink(0x907156), age * 0.73);
    let trim = ink(0xc38646).lerp(rust, age);
    let dark = ink(0x283636).lerp(ink(0x583829), age);
    let glass = ink(0x476766).lerp(ink(0x222d2b), age);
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
        let outline = [
            vec3(x - r, y, z),
            vec3(x, y, z - r),
            vec3(x, y, -z + r),
            vec3(x - r, y, -z),
            vec3(-x + r, y, -z),
            vec3(-x, y, -z + r),
            vec3(-x, y, z - r),
            vec3(-x + r, y, z),
        ];
        for j in 0..8 {
            let a = outline[j];
            let b = outline[(j + 1) % 8];
            m.rect(Metal, (a + b) * 0.5, b - a, Vec3::Y * h, c);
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
            m.front(Stone, vec3(0., 2.99, 0.012), 1.84, 0.36, ink(0x292d2b));
            lettering(m, vec3(0., 2.99, 0.024), "07 QUAY", 0.213, ink(0xffcf7d));
            for col in [-1., 0., 1.] {
                let x = col * 0.68;
                m.ledge(Metal, vec3(x, 2.28, -0.062), vec3(0.68, 1.21, 0.098), cream);
                glazing(
                    m,
                    vec3(x, 2.28, 0.002),
                    vec2(0.582, 1.05),
                    glass,
                    age,
                    0x5ab1 + (col + 1.) as u64,
                );
                if near {
                    m.front(Metal, vec3(x, 2.56, 0.021), 0.59, 0.049, dark);
                    m.rod(
                        Metal,
                        vec3(x, 1.75, 0.016),
                        vec3(x - 0.22, 2.11, 0.02),
                        0.014,
                        dark,
                    );
                }
            }
            for dx in [-0.87, 0.87] {
                let a = vec3(dx, 1., -0.04);
                m.tube(Metal, a, a + Vec3::Z * 0.18, 0.19, 0.15, 12, dark);
                m.tube(
                    Glass,
                    a + Vec3::Z * 0.18,
                    a + Vec3::Z * 0.2,
                    0.119,
                    0.115,
                    12,
                    cream,
                );
            }
            if near {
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
                    m.ledge(Metal, vec3(x, 1.71, 0.), vec3(1.09, 2.22, 0.111), dark);
                    for dx in [-0.247, 0.247] {
                        m.front(Glass, vec3(x + dx, 2.11, 0.063), 0.412, 1.12, glass);
                        m.front(Metal, vec3(x + dx, 1.09, 0.063), 0.41, 0.79, enamel);
                    }
                    m.block(Metal, vec3(x, 0.48, 0.092), vec3(1.04, 0.109, 0.23), dark);
                } else {
                    m.front(Stone, vec3(x, 2.25, -0.057), 1.18, 1.23, cream);
                    glazing(
                        m,
                        vec3(x, 2.25, -0.04),
                        vec2(1.041, 1.01),
                        glass,
                        age,
                        (j + 44) as u64,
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
    if near && age > 0.17 {
        let mut rng = Rng(318);
        for _ in 0..(age * 130.) as usize {
            let a = vec3(rng.range(-0.98, 0.98), rng.range(0.76, 1.51), 5.767);
            m.front(
                Stone,
                a,
                rng.range(0.02, 0.094),
                rng.range(0.03, 0.35),
                rust * rng.range(0.5, 1.1),
            );
        }
    }
}

pub(super) fn car(m: &mut Canvas, age: f32, growth: f32, near: bool, key: u64) {
    let color = rgb(
        &[0x9a4333, 0x355965, 0xd9c9a2, 0xaa8151, 0x527666, 0x4f5f69],
        key,
    );
    let dark = ink(0x252b2a);
    let chrome = ink(0xb1af9d).lerp(ink(0x71432e), age);
    let paint = color.lerp(ink(0x83472b), age * 0.73);
    let glass = ink(0x405660).lerp(ink(0x292e2c), age);
    m.shade(Vec3::Y * 0.047, 3.69, 6.47, 0.98);
    m.local(-Vec3::Y * age * 0.125, Quat::IDENTITY, |m| {
        m.block(
            Metal,
            vec3(0., 0.46, 0.),
            vec3(1.79, 0.31, 4.16),
            paint * 0.77,
        );
        for side in [-1., 1.] {
            for z in [-1.29, 1.32] {
                let axle = vec3(0.74 * side, 0.342, z);
                let out = Vec3::X * side;
                m.tube(
                    Stone,
                    axle - out * 0.16,
                    axle + out * 0.197,
                    0.342,
                    0.342,
                    14,
                    dark,
                );
                m.tube(
                    Metal,
                    axle + out * 0.19,
                    axle + out * 0.214,
                    0.178,
                    0.161,
                    12,
                    chrome * 0.72,
                );
                if near {
                    m.tube(
                        Metal,
                        axle + out * 0.215,
                        axle + out * 0.23,
                        0.068,
                        0.064,
                        8,
                        dark,
                    );
                }
            }
            m.facing(Vec3::Z * 2.08 * side, Vec3::Z * side, |m| {
                m.block(Metal, vec3(0., 0.471, 0.), vec3(1.86, 0.137, 0.19), chrome);
                m.ledge(Metal, vec3(0., 0.705, 0.), vec3(1.73, 0.32, 0.09), paint);
                m.front(Metal, vec3(0., 0.694, 0.057), 0.826, 0.206, dark);
                for dx in [-0.637, 0.637] {
                    m.front(
                        Glass,
                        vec3(dx, 0.71, 0.061),
                        0.367,
                        0.157,
                        ink(if side > 0. { 0xe2d6b0 } else { 0x9e3126 }),
                    );
                }
                if near {
                    for i in 0..4 {
                        m.front(
                            Metal,
                            vec3(0., 0.625 + 0.049 * i as f32, 0.067),
                            0.78,
                            0.013,
                            chrome * 0.67,
                        );
                    }
                    for dx in [-0.814, 0.814] {
                        m.front(Glass, vec3(dx, 0.702, 0.068), 0.079, 0.14, ink(0xe0913b));
                    }
                    m.front(Sign, vec3(0., 0.52, 0.107), 0.434, 0.17, ink(0xf1d6a3));
                    lettering(m, vec3(0., 0.524, 0.112), "027", 0.097, dark);
                }
            });
        }
        let silhouette = [
            (-2.106, 0.82),
            (-1.932, 0.944),
            (-1.593, 0.972),
            (-0.994, 1.51),
            (0.524, 1.502),
            (1.19, 0.974),
            (1.97, 0.894),
            (2.106, 0.83),
        ];
        for (i, ab) in silhouette.windows(2).enumerate() {
            let (z0, y0) = ab[0];
            let (z1, y1) = ab[1];
            let a = vec3(0.912 - (y0 - 0.8) * 0.25, y0, z0);
            let b = vec3(0.912 - (y1 - 0.8) * 0.25, y1, z1);
            let mirror = vec3(-1., 1., 1.);
            let wind = i == 2 || i == 4;
            let panel = [a * mirror, b * mirror, b, a];
            if wind {
                m.gradient(
                    Glass,
                    panel,
                    panel.map(|p| glass * ((p.y - 0.91) * 1.64 + 0.47)),
                );
                if near && i == 4 {
                    for dx in [-0.43, 0.31] {
                        let base = vec3(dx, 1.012, 1.167);
                        let end = base + vec3(-0.32, 0.148, -0.184);
                        m.rod(Metal, base, end, 0.014, dark);
                        let direction = vec3(0.23, -0.027, 0.035);
                        m.rod(Metal, end - direction, end + direction, 0.016, dark);
                    }
                }
            } else {
                m.quad(Metal, panel, paint);
            }
            for d in [-1., 1.] {
                let v = vec3(d, 1., 1.);
                let p = vec3(d * 0.894, 0.573, z0);
                let q = vec3(d * 0.894, 0.573, z1);
                let mut pts = [q, p, a * v, b * v];
                if d < 0. {
                    pts.reverse();
                }
                m.quad(Metal, pts, paint);
                if wind {
                    m.rod(Metal, a * v, b * v, 0.046, paint);
                }
            }
        }
        for side in [-1., 1.] {
            let v = vec3(side, 1., 1.);
            let mut pts = [
                vec3(0.884, 1., 0.998),
                vec3(0.884, 1., -1.38),
                vec3(0.781, 1.435, -0.92),
                vec3(0.781, 1.425, 0.476),
            ];
            if side < 0. {
                pts.reverse();
            }
            let broken = age > 0.66 + 0.32 * sample(key ^ (if side > 0. { 8281 } else { 7226 }));
            if broken {
                // Remaining window teeth and vegetation inside the frame.
                let p = pts.map(|p| p * v);
                m.quad(Stone, p, ink(0x17201b));
                let mut rng = Rng(key ^ 4142);
                for j in 0..11 {
                    let t = j as f32 / 11.;
                    let edge = if side > 0. {
                        [p[0], p[1], p[3], p[2]]
                    } else {
                        [p[1], p[0], p[2], p[3]]
                    };
                    let outward = Vec3::X * side * 0.006;
                    let a = edge[0].lerp(edge[1], t) + outward;
                    let b = edge[0].lerp(edge[1], t + 1. / 11.) + outward;
                    let tip = a.lerp(edge[2].lerp(edge[3], t), rng.range(0.04, 0.49)) + outward;
                    m.tri(Glass, a, b, tip, glass * 1.37);
                    if near && rng.f() < growth {
                        tuft(m, a, rng.range(0.16, 0.39), &mut rng, 1);
                    }
                }
            } else {
                m.gradient(
                    Glass,
                    pts.map(|p| p * v),
                    pts.map(|p| glass * ((p.y - 1.) * 2.02 + 0.38)),
                );
            }
            m.rod(
                Metal,
                vec3(0.891, 1., -0.31) * v,
                vec3(0.787, 1.451, -0.31) * v,
                0.045,
                paint,
            );
            if near {
                panels(m, side, key, age, chrome, paint, dark);
                m.block(
                    Metal,
                    vec3(0.978, 1.023, 0.811) * v,
                    vec3(0.223, 0.137, 0.12),
                    paint,
                );
                m.block(
                    Metal,
                    vec3(0.903, 0.83, -0.112) * v,
                    vec3(0.06, 0.047, 0.183),
                    chrome,
                );
                m.rod(
                    Metal,
                    vec3(0.912, 0.968, -1.471) * v,
                    vec3(0.912, 0.968, 1.064) * v,
                    0.019,
                    chrome,
                );
            }
        }
        if near && growth > 0.08 {
            let mut rng = Rng(key);
            for _ in 0..(growth * 43.) as usize {
                let p = vec3(rng.range(-0.62, 0.62), 1.517, rng.range(-0.7, 0.35));
                m.patch(Stone, p, vec2(0.22, 0.15), 10, rng.0, ink(0x575e30));
                if rng.f() < 0.28 {
                    tuft(m, p, rng.range(0.11, 0.34), &mut rng, 1);
                }
            }
            for _ in 0..(growth * 13.) as usize {
                let p = vec3(rng.range(-0.68, 0.68), 0.98, 1.23);
                tuft(m, p, rng.range(0.14, 0.37), &mut rng, 1);
            }
        }
    });
}

fn panels(m: &mut Canvas, side: f32, key: u64, age: f32, chrome: Tone, paint: Tone, dark: Tone) {
    let v = vec3(side, 1., 1.);
    let sill = ink(0x272923).lerp(ink(0x7c4931), age);
    // Door gaps, brightwork and the rubber seals around the windows.
    for (bottom, top) in [(-0.85, -1.16), (-0.31, -0.31), (0.82, 0.89)] {
        let mid = vec3(0.906, 0.6, (top + bottom) * 0.5) * v;
        m.rod(Metal, vec3(0.905, 0.34, bottom) * v, mid, 0.011, sill);
        m.rod(Metal, mid, vec3(0.917, 0.96, top) * v, 0.011, sill);
    }
    for (y, r, c) in [(0.37, 0.028, sill), (0.72, 0.017, chrome * 0.74)] {
        m.rod(
            Metal,
            vec3(0.913, y, -0.91) * v,
            vec3(0.913, y, 0.92) * v,
            r,
            c,
        );
    }
    m.block(
        Metal,
        vec3(0.908, 0.83, -0.98) * v,
        vec3(0.059, 0.042, 0.17),
        chrome,
    );
    m.rod(
        Metal,
        vec3(0.78, 1.448, -0.97) * v,
        vec3(0.78, 1.444, 0.488) * v,
        0.019,
        chrome,
    );
    m.rod(
        Metal,
        vec3(0.892, 1.003, 0.985) * v,
        vec3(0.78, 1.437, 0.475) * v,
        0.027,
        dark,
    );
    m.rod(
        Metal,
        vec3(0.892, 1.003, -1.38) * v,
        vec3(0.78, 1.437, -0.916) * v,
        0.025,
        dark,
    );
    for z in [-1.29, 1.32] {
        let center = vec3(0.918, 0.343, z);
        for (r, width, finish) in [(0.36, 0.028, dark), (0.398, 0.029, paint * 1.14)] {
            let mut prev = center + Vec3::Z * r;
            for i in 1..=12 {
                let (sn, cs) = (i as f32 * PI / 12.).sin_cos();
                let q = center + vec3(0., sn, cs) * r;
                m.rod(Metal, prev * v, q * v, width, finish);
                prev = q;
            }
        }
        for i in 0..7 {
            let (sn, cs) = (i as f32 * TAU / 7.).sin_cos();
            let p = center + vec3(0.042, sn * 0.113, cs * 0.113);
            m.tube(
                Metal,
                p * v,
                (p + Vec3::X * 0.01) * v,
                0.022,
                0.022,
                8,
                dark,
            );
        }
    }
    if age > 0.12 {
        let mut rng = Rng(key);
        for _ in 0..(age * 73.) as usize {
            let y = rng.range(0.39, 0.846);
            let x = rng.range(-0.88, 0.88);
            let p = vec3(0.921, y, x) * v;
            m.rect(
                Metal,
                p,
                -Vec3::Z * side * rng.range(0.016, 0.107),
                Vec3::Y * rng.range(0.026, 0.175),
                sill * rng.range(0.56, 1.3),
            );
        }
    }
}
