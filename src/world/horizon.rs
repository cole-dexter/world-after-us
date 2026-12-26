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
    for n in 0..87 {
        let side = if n % 2 == 0 { -1. } else { 1. };
        let x = rng.range(-240., 240.);
        let z = rng.range(211., 280.) * side;
        let h = rng.range(13., 61.);
        m.block(
            Stone,
            vec3(x, h * 0.5 - 2., z),
            vec3(rng.range(11., 27.), h, rng.range(10., 28.)),
            rgb(&[0x918882, 0x716f68, 0x8e9590, 0x747e80], rng.0),
        );
    }
    for z in [-52., -6., 28., 77.] {
        let p = vec3(156., -1.12, z);
        m.block(Stone, p, vec3(43., 1.89, 12.), ink(0x735c47));
        for dx in [-18., 18.] {
            for dz in [-4.8, 4.8] {
                m.tube(
                    Stone,
                    p + vec3(dx, 0., dz),
                    p + vec3(dx, 2.21, dz),
                    0.53,
                    0.43,
                    7,
                    ink(0x4c392c),
                );
            }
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
