//! The district is a finite island. Cold water, a railway viaduct and distant
//! headlands frame the playable space. These silhouettes have no model cells.
use super::mesh::{Finish::*, *};
use bevy::{math::vec3, prelude::*};
use std::f32::consts::{FRAC_PI_2, TAU};

// Off-grid scenery uses the nearest shoreline's steel loss and district
// damage as proxies. No independent simulation or calendar cutoffs.
pub fn coastline(m: &mut Canvas, map: &district::District, state: &district::Snapshot) {
    let steel = |x, z| state.remains[district::index(x, z)].loss_mm;
    let floors: usize = state
        .buildings
        .iter()
        .flatten()
        .map(|b| b.levels as usize)
        .sum();
    let lost = state.failures.len() as f32 / (floors + state.failures.len()).max(1) as f32;
    let weathered = state
        .ruins
        .iter()
        .flatten()
        .map(|r| r.disintegration)
        .sum::<f32>()
        / (state.ruins.len().max(1) * 4) as f32;
    let mut rng = Rng(4_191);
    if state.land.bed.is_empty() {
        m.ground(
            Water,
            vec3(0., district::MEAN_SEA_M, 0.),
            1250.,
            1250.,
            ink(0x30535a),
        );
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
                        let cap = 0.64 * (1. - weathered).powi(2);
                        if cap > 0.04 {
                            m.block(
                                Stone,
                                Vec3::ZERO,
                                vec3(0.78, cap, len),
                                ink(0xafa68f).lerp(ink(0x555d42), weathered),
                            );
                        }
                        for j in 0..(len as i32 / 6) {
                            let p = Vec3::Z * (j as f32 * 6. - len * 0.5);
                            let a = m.at(p);
                            let corrosion = steel(a.x, a.z);
                            let key = u64::from(a.x.to_bits()) << 32 | u64::from(a.z.to_bits());
                            let grade = district::sample(key);
                            let rust = ink(0x484a40).lerp(ink(0x824125), corrosion.min(1.));
                            if corrosion < 1.2 + 1.4 * grade {
                                m.tube(Metal, p, p + Vec3::Y * 1.13, 0.099, 0.074, 5, rust);
                                let q = p + Vec3::Y;
                                if corrosion < 0.32 + 0.74 * grade {
                                    m.rod(Metal, q, q + Vec3::Z * 6., 0.054, rust);
                                }
                            } else if grade < weathered {
                                m.tube(
                                    Stone,
                                    p - Vec3::Y * 2.95,
                                    p + Vec3::Y * grade * 0.37,
                                    1.9 + grade,
                                    0.61 + grade,
                                    8,
                                    ink(0x666650),
                                );
                            }
                        }
                    },
                );
            }
        }
    } else {
        super::terrain::tide::perimeter(m, map, state, weathered);
    }
    // Compression arches built from paired stone voussoirs.
    let arch = |bay: i32| {
        steel(bay as f32 * 19., -180.) + lost * 0.81
            < 1.45 + district::sample((bay + 15) as u64) * 2.4
    };
    for bay in -10..=10 {
        m.local(vec3(bay as f32 * 19., 0., -180.), Quat::IDENTITY, |m| {
            let granite = ink(0x857b6e).lerp(ink(0x59614e), weathered);
            if arch(bay) || arch(bay - 1) {
                m.block(Stone, vec3(-9.5, 5.24, 0.), vec3(2.94, 16.8, 8.91), granite);
            } else {
                let hard = district::sample((bay + 147) as u64);
                let height = 16. * (1. - weathered).powi(2) + 5.2 * hard.powi(7);
                if height > 0.7 {
                    let foot = vec3(-9.5, -3.16, 0.);
                    m.tube(
                        Stone,
                        foot,
                        foot + vec3(0.34, height + 0.8, -0.45),
                        3.4,
                        1.3 + hard,
                        8,
                        granite,
                    );
                }
            }
            if !arch(bay) {
                return;
            }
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
            ink(0x645949).lerp(ink(0x485842), lost),
        );
        if weathered < 0.67 {
            m.block(
                Stone,
                vec3(0., 1.46 - weathered * 0.42, 190.7 * side),
                vec3(502., 0.42, 1.9),
                ink(0xaf9b79),
            );
        }
        for n in 0..42 {
            let x = -231. + (n % 21) as f32 * 23.1 + rng.range(-3., 3.);
            let z = (209. + (n / 21) as f32 * 39. + rng.range(-3., 5.)) * side;
            let width = rng.range(13., 22.);
            let depth = rng.range(16., 25.);
            let h = rng.range(11., 27.) + if n >= 21 { rng.range(6., 27.) } else { 0. };
            let wall = rgb(&[0x998275, 0x967762, 0x88716c, 0x879294, 0x75736d], rng.0);
            // Reserve the original stack draw even where the mill fell.
            let key = rng.0;
            let stack = if n % 6 == 0 { rng.range(11., 22.) } else { 0. };
            let erosion = (lost * (0.62 + 0.72 * district::sample(key))
                + weathered * 0.48
                + steel(x, z) * 0.042)
                .min(1.);
            let h = h * (1. - erosion);
            let wall = wall.lerp(ink(0x625d4c), erosion);
            m.facing(vec3(x, 1.4, z), Vec3::NEG_Z * side, |m| {
                if h < 3.5 {
                    let height = h + 1.5 * (1. - weathered);
                    if height > 0.17 {
                        m.tube(
                            Stone,
                            Vec3::ZERO,
                            Vec3::Y * height,
                            width * 0.51,
                            width * 0.28,
                            7,
                            wall,
                        );
                    }
                    // A separate stream keeps the original headlands and
                    // surviving mill locations fixed as the canopy fills in.
                    let mut crowns = Rng(district::hash(key ^ 0xabc5));
                    for _ in 0..5 {
                        let foot = vec3(crowns.range(-10., 10.), -0.8, crowns.range(-8., 13.));
                        let rise = crowns.range(5., 18.) * (0.35 + weathered * 0.65);
                        let broad = crowns.range(4., 8.);
                        let waist = foot + Vec3::Y * rise * 0.6;
                        let tint = rgb(&[0x394c3e, 0x4b6248, 0x566948, 0x586c5c], crowns.0);
                        m.tube(Stone, foot, waist, broad * 0.72, broad, 7, tint * 0.75);
                        m.tube(
                            Stone,
                            waist,
                            foot + vec3(1., rise, 0.),
                            broad,
                            broad * 0.37,
                            8,
                            tint,
                        );
                    }
                    return;
                }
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
                if erosion > 0.22 {
                    return;
                }
                let peak = Vec3::Y * h;
                match n % 6 {
                    0 => {
                        // Mill stack with two bands at the rim.
                        let p = peak + Vec3::X * width * 0.27;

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
    let loss = steel(p.x, p.z);
    let wear = (loss * 0.19 + weathered * 0.43).min(1.);
    m.tube(
        Stone,
        p - Vec3::Y * 3.12,
        p + Vec3::Y * 1.41,
        13.,
        10.,
        13,
        ink(0x686055).lerp(ink(0x596043), wear),
    );
    let courses = (4. * (1. - wear)).ceil() as i32;
    for i in 0..courses {
        let y = i as f32 * 5. + 1.4;
        let r = 5.22 - 0.67 * i as f32;
        m.tube(
            Stone,
            p + Vec3::Y * y,
            p + Vec3::Y * (y + 5.),
            r,
            r - 0.67,
            18,
            ink(if i % 2 == 0 { 0xd5cbac } else { 0xaa4e36 }).lerp(ink(0x766e57), wear),
        );
    }
    if courses < 4 || loss > 0.9 {
        return;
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
