//! The district is a finite island. Cold water, a railway viaduct and distant
//! headlands frame the playable space. These silhouettes have no model cells.
use super::mesh::{Finish::*, *};
use bevy::{math::vec3, prelude::*};
use std::f32::consts::{FRAC_PI_2, TAU};

pub fn coastline(m: &mut Canvas) {
    let mut rng = Rng(4_191);
    m.ground(Water, vec3(0., -1.76, 0.), 1250., 1250., ink(0x497b86));
    m.block(
        Stone,
        vec3(0., -1.63, 0.),
        vec3(240., 3.16, 300.),
        ink(0x655f52),
    );
    for sign in [-1., 1.] {
        for (x, z, len, angle) in [(120., 0., 300., 0.), (0., 150., 240., FRAC_PI_2)] {
            m.local(
                vec3(x * sign, 0., z * sign),
                Quat::from_rotation_y(angle),
                |m| {
                    m.block(Stone, Vec3::ZERO, vec3(0.78, 0.64, len), ink(0xafa68f));
                    for j in 0..(len as i32 / 6) {
                        let p = Vec3::Z * (j as f32 * 6. - len * 0.5);
                        m.tube(Metal, p, p + Vec3::Y * 1.13, 0.099, 0.074, 5, ink(0x484a40));
                        let q = p + Vec3::Y;
                        m.rod(Metal, q, q + Vec3::Z * 6., 0.054, ink(0x484a40));
                    }
                },
            );
        }
    }

    // Compression arches built from paired stone voussoirs.
    for bay in -10..=10 {
        m.local(vec3(bay as f32 * 19., 0., -180.), Quat::IDENTITY, |m| {
            let granite = ink(0x857b6e);
            m.block(Stone, vec3(-9.5, 5.64, 0.), vec3(2.94, 16., 8.91), granite);
            m.block(Stone, vec3(0., 15.6, 0.), vec3(19., 2.83, 8.4), granite);
            m.block(
                Metal,
                vec3(0., 17.12, 0.),
                vec3(19., 0.48, 8.92),
                ink(0x475554),
            );
            for j in 0..12 {
                let p = |d: f32| {
                    let a = (j as f32 + d) * std::f32::consts::PI / 12.;
                    vec3(a.cos() * 8.14, 6.8 + a.sin() * 7.66, 4.21)
                };
                let a = p(0.);
                let b = p(1.);
                m.quad(
                    Stone,
                    [a, b, vec3(b.x, 14.63, 4.21), vec3(a.x, 14.63, 4.21)],
                    granite,
                );
                m.quad(
                    Stone,
                    [a, b, b - Vec3::Z * 8.4, a - Vec3::Z * 8.4],
                    granite * 0.8,
                );
                m.rect(
                    Stone,
                    (a + b) * 0.5 + Vec3::Z * 0.048,
                    b - a,
                    (a - b).cross(Vec3::Z).normalize() * 0.71,
                    ink(0xb9a689),
                );
            }
        });
    }
    for layer in 0..3 {
        let mut last = None;
        for j in 0..=120 {
            let angle = j as f32 / 120. * TAU;
            let radius = 295. + layer as f32 * 116. + rng.range(-16., 16.);
            let h = 16.
                + layer as f32 * 24.
                + (angle * 7. + layer as f32).sin() * 14.
                + rng.range(0., 22.);
            let a = vec3(angle.sin() * radius, h, angle.cos() * radius);
            if let Some(b) = last {
                let b: Vec3 = b;
                let col = rgb(&[0x4e6960, 0x637674, 0x596e6b], rng.0);
                m.quad(Stone, [a, b, vec3(b.x, -4., b.z), vec3(a.x, -4., a.z)], col);
            }
            last = Some(a);
        }
    }
    // Two banks across the channel. Varied parapets, mill roofs and the
    // occasional chimney read as a port even when the fog hides the windows.
    for side in [-1., 1.] {
        m.block(
            Stone,
            vec3(0., -1., 246. * side),
            vec3(505., 4.8, 112.),
            ink(0x645949),
        );
        m.block(
            Stone,
            vec3(0., 1.46, 190.7 * side),
            vec3(502., 0.42, 1.9),
            ink(0xaf9b79),
        );
        for n in 0..42 {
            let x = -231. + (n % 21) as f32 * 23.1 + rng.range(-3., 3.);
            let z = (209. + (n / 21) as f32 * 39. + rng.range(-3., 5.)) * side;
            let width = rng.range(13., 22.);
            let depth = rng.range(16., 25.);
            let h = rng.range(11., 27.) + if n >= 21 { rng.range(6., 27.) } else { 0. };
            let wall = rgb(&[0x998275, 0x967762, 0x88716c, 0x879294, 0x75736d], rng.0);
            m.facing(vec3(x, 1.4, z), Vec3::NEG_Z * side, |m| {
                m.block(Stone, Vec3::Y * h * 0.5, vec3(width, h, depth), wall);
                m.block(
                    Stone,
                    Vec3::Y * h,
                    vec3(width + 0.57, 0.7, depth + 0.57),
                    wall * 1.35,
                );
                for j in 0..(h / 4.2) as usize {
                    let y = h - 2.52 - j as f32 * 4.2;
                    m.front(
                        Stone,
                        vec3(0., y, depth * 0.5 + 0.079),
                        width * 0.83,
                        1.47,
                        wall * 0.56,
                    );
                }
                for n in [-2., -1., 0., 1., 2.] {
                    m.front(
                        Stone,
                        vec3(n * width * 0.17, h * 0.5, depth * 0.5 + 0.13),
                        0.88,
                        h,
                        wall,
                    );
                }
                let peak = Vec3::Y * h;
                match n % 6 {
                    0 => {
                        // Mill stack with two bands at the rim.
                        let p = peak + Vec3::X * width * 0.27;
                        let stack = rng.range(11., 22.);
                        m.tube(Stone, p, p + Vec3::Y * stack, 2.24, 1.31, 9, ink(0x905546));
                        for dy in [stack - 2., stack] {
                            m.tube(
                                Stone,
                                p + Vec3::Y * dy,
                                p + Vec3::Y * (dy + 0.61),
                                1.54,
                                1.54,
                                9,
                                ink(0x624c46),
                            );
                        }
                    }
                    1 | 2 => {
                        let dx = Vec3::X * width * 0.5;
                        let dz = Vec3::Z * depth * 0.5;
                        let ridge = peak + Vec3::Y * 5.8;
                        for side in [-1., 1.] {
                            let a = peak + dz * side;
                            m.rect(
                                Stone,
                                (a + ridge) * 0.5,
                                dx * 2. * side,
                                ridge - a,
                                ink(0x644d42),
                            );
                            m.tri(
                                Stone,
                                peak - dz * side + dx * side,
                                peak + dz * side + dx * side,
                                ridge + dx * side,
                                wall,
                            );
                        }
                    }
                    3 => {
                        let p = peak + Vec3::X * width * 0.21;
                        m.block(Stone, p + Vec3::Y * 2.86, vec3(6., 5.72, 7.), wall);
                        m.tube(
                            Stone,
                            p + Vec3::Y * 5.72,
                            p + Vec3::Y * 12.,
                            4.81,
                            0.57,
                            8,
                            ink(0x4d6261),
                        );
                        m.rod(
                            Metal,
                            p + Vec3::Y * 11.8,
                            p + Vec3::Y * 15.,
                            0.17,
                            ink(0x353d3e),
                        );
                    }
                    _ => {
                        m.block(
                            Stone,
                            peak + Vec3::Y * 1.82,
                            vec3(width * 0.74, 3.64, depth * 0.79),
                            wall * 0.79,
                        );
                        m.block(
                            Stone,
                            peak + vec3(-width * 0.17, 4.75, 0.),
                            vec3(5.47, 2.4, 6.31),
                            wall,
                        );
                    }
                }
            });
        }
    }
    let p = vec3(188., 0., -98.);
    m.tube(
        Stone,
        p - Vec3::Y * 2.,
        p + Vec3::Y * 1.41,
        13.,
        10.,
        13,
        ink(0x686055),
    );
    for i in 0..4 {
        let y = i as f32 * 5. + 1.4;
        let r = 5.22 - 0.67 * i as f32;
        m.tube(
            Stone,
            p + Vec3::Y * y,
            p + Vec3::Y * (y + 5.),
            r,
            r - 0.67,
            18,
            ink(if i % 2 == 0 { 0xd5cbac } else { 0xaa4e36 }),
        );
    }
    m.tube(
        Metal,
        p + Vec3::Y * 21.3,
        p + Vec3::Y * 22.2,
        3.67,
        3.67,
        16,
        ink(0x3e4141),
    );
    m.tube(
        Glass,
        p + Vec3::Y * 22.2,
        p + Vec3::Y * 24.8,
        2.4,
        2.4,
        12,
        ink(0xb1c1b4),
    );
    m.tube(
        Metal,
        p + Vec3::Y * 24.8,
        p + Vec3::Y * 27.8,
        3.2,
        0.42,
        12,
        ink(0x91392c),
    );
}
