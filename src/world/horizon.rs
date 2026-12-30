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
    // Retain the existing warehouse layout when the distant relief changes.
    let mut rng = Rng(4_917);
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
            let pier = |m: &mut Canvas, x| {
                m.block(
                    Ashlar,
                    vec3(x, 0.76, 0.),
                    vec3(2.94, 12.08, 8.91),
                    granite * 0.79,
                );
                m.block(Ashlar, vec3(x, 10.7, 0.), vec3(2.72, 7.8, 8.4), granite);
                for (y, width, height) in [(-0.74, 3.52, 1.56), (6.75, 3.23, 0.55)] {
                    m.block(Stone, vec3(x, y, 0.), vec3(width, height, 9.32), granite);
                }
            };
            if arch(bay) || (bay > -10 && arch(bay - 1)) {
                pier(m, -9.5);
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
            if bay == 10 {
                pier(m, 9.5);
            }
            m.block(Ashlar, vec3(0., 15.77, 0.), vec3(19., 2.32, 8.4), granite);
            let rust = ink(0x465254).lerp(ink(0x783928), weathered);
            if steel(bay as f32 * 19., -180.) < 0.69 + district::sample((51 + bay) as u64) {
                // Leave 8 cm at each end of the 19 m span.
                let pitch = (19. - 2. * 0.08) / 6.;
                for j in 0..=6 {
                    let p = vec3((j as f32 - 3.) * pitch, 17.27, 4.17);
                    m.block(Metal, p + Vec3::Y * 0.57, vec3(0.099, 1.18, 0.097), rust);
                }
                for height in [17.91, 18.42] {
                    m.block(Metal, vec3(0., height, 4.17), vec3(19., 0.094, 0.115), rust);
                }
            }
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
                let high_a = a.with_y(14.63);
                let high_b = b.with_y(14.63);
                m.quad(Ashlar, [b, a, high_a, high_b], granite);
                m.quad(
                    Ashlar,
                    [a, b, high_b, high_a].map(|v| v - Vec3::Z * 8.42),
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
                        super::headlands::fir(m, foot, rise, broad * 0.64, crowns.0);
                        super::headlands::fir(
                            m,
                            foot + Vec3::X * (broad * 0.54),
                            rise * 0.81,
                            broad * 0.41,
                            crowns.0 ^ 6639,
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
    beacon(m, p, loss, weathered);
}

/// The station has no power. A segmented glass lantern leaves the dark
/// Fresnel barrel visible behind it, including against a backlit sky.
fn beacon(m: &mut Canvas, p: Vec3, loss: f32, weathered: f32) {
    let wear = (loss * 0.19 + weathered * 0.43).min(1.);
    let granite = ink(0x686055).lerp(ink(0x596043), wear);
    let cream = ink(0xe6d8b4).lerp(ink(0x796d50), wear);
    let iron = ink(0x364040).lerp(ink(0x803b2a), loss.min(1.));
    let axis = |h: f32| p + Vec3::Y * h;
    let radial = |i: u64, n: f32| {
        let t = TAU * (i as f32 / n);
        vec3(t.sin(), 0., t.cos())
    };
    m.tube(Ashlar, axis(-5.7), axis(1.41), 13., 9.2, 20, granite);
    // Armour stone breaks up the smooth waterline and continues below ebb.
    for row in 0..2 {
        for i in 0..26 {
            let key = district::hash(1598 + 61 * row + i);
            let dir = radial(i, 26.);
            let radius = 1.7 + 1.51 * district::sample(key ^ 95);
            let height = -2.73 + 2.34 * row as f32 + district::sample(key ^ 9) * 0.61;
            let center = axis(height) + dir * (12.68 - row as f32 * 2.7);
            super::debris::mineral(
                m,
                center,
                radius,
                key,
                granite * (0.76 + district::sample(key) * 0.57),
            );
        }
    }
    let courses = (4. * (1. - wear)).ceil() as i32;
    if courses == 0 {
        return;
    }
    m.tube(Ashlar, axis(1.41), axis(1.99), 6.3, 5.83, 18, cream * 0.57);
    for i in 0..courses {
        let y = i as f32 * 5. + 1.4;
        let r = 5.22 - 0.67 * i as f32;
        let wall = ink(if i % 2 == 0 { 0xd5cbac } else { 0xaa4e36 }).lerp(ink(0x766e57), wear);
        m.tube(Render, axis(y), axis(y + 5.), r, r - 0.67, 24, wall);
        m.tube(
            Ashlar,
            axis(y + 4.78),
            axis(y + 4.975),
            r - 0.56,
            r - 0.58,
            24,
            wall * 0.73,
        );
        for j in 0..4 {
            let direction = radial(4 * j + 14, 16.);
            let door = j == 0 && i == 0;
            let width = if door { 1.43 } else { 0.89 };
            let height = if door { 2.65 } else { 1.59 };
            let center = axis(y + if door { 1.91 } else { 2.54 }) + direction * (r - 0.33);
            m.facing(center, direction, |m| {
                m.local(Vec3::ZERO, Quat::from_rotation_x(-0.133), |m| {
                    m.ledge(
                        Stone,
                        Vec3::Z * 0.06,
                        vec3(width + 0.41, height + 0.36, 0.25),
                        cream,
                    );
                    m.front(
                        if door { Varnish } else { Glass },
                        Vec3::Z * 0.197,
                        width,
                        height,
                        iron,
                    );
                    m.ledge(
                        Stone,
                        vec3(0., -height * 0.5 - 0.09, 0.16),
                        vec3(width + 0.52, 0.19, 0.35),
                        cream * 0.79,
                    );
                    if !door && loss < 0.68 {
                        m.front(Metal, Vec3::Z * 0.207, 0.08, height, cream);
                        m.front(Metal, Vec3::Z * 0.211, width, 0.093, cream);
                    }
                });
            });
        }
    }
    if courses < 4 || loss > 0.9 {
        return;
    }
    m.tube(Metal, axis(21.39), axis(21.93), 2.61, 3.67, 16, iron);
    m.tube(Metal, axis(21.93), axis(22.2), 3.75, 3.75, 16, iron * 1.24);
    m.tube(Metal, axis(22.2), axis(22.61), 2.42, 2.42, 12, iron);
    m.tube(Metal, axis(22.61), axis(24.8), 0.66, 0.66, 12, iron);
    for h in [23.02, 23.31, 23.6, 23.89, 24.18] {
        m.tube(
            Glass,
            axis(h),
            axis(h + 0.25),
            1.07,
            0.82,
            10,
            ink(0xabb6ae),
        );
    }
    for i in 0..12 {
        let dir = radial(i, 12.);
        let next = radial(i + 1, 12.);
        let post = axis(22.2) + dir * 3.51;
        m.rod(Metal, post, post + Vec3::Y * 1.16, 0.057, iron);
        m.rod(
            Metal,
            axis(20.31) + dir * 2.59,
            axis(21.93) + dir * 3.58,
            0.137,
            iron,
        );
        if loss < 0.54 + district::sample(i ^ 578) * 0.39 {
            for h in [22.74, 23.36] {
                m.rod(
                    Metal,
                    axis(h) + dir * 3.51,
                    axis(h) + next * 3.51,
                    0.054,
                    iron,
                );
            }
        }
        let a = axis(22.6) + dir * 2.36;
        let b = axis(22.6) + next * 2.36;
        let up = Vec3::Y * 2.21;
        m.rod(Metal, a, a + up, 0.097, iron);
        if loss < 0.31 + district::sample(i ^ 645) * 0.62 {
            m.quad(Pane, [a, b, b + up, a + up], ink(0x719796));
        }
        m.rod(
            Metal,
            axis(24.84) + dir * 3.16,
            axis(27.5) + dir * 0.58,
            0.056,
            iron,
        );
    }
    m.tube(Metal, axis(24.72), axis(24.95), 3.21, 3.21, 12, iron);
    m.tube(
        Enamel,
        axis(24.94),
        axis(27.55),
        3.13,
        0.49,
        12,
        ink(0x91392c),
    );
    m.tube(Metal, axis(27.5), axis(28.21), 0.58, 0.39, 10, iron);
    m.rod(Metal, axis(28.2), axis(30.73), 0.071, iron);
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::mesh::VertexAttributeValues;

    #[test]
    fn lantern_loses_glass_and_tower_leaves_only_the_breakwater() {
        let geometry = |loss, weathered| {
            let mut m = Canvas::default();
            beacon(&mut m, Vec3::ZERO, loss, weathered);
            let mut high = 0f32;
            let mut glass = 0;
            let mut cost = 0;
            for (finish, mesh) in m.bake() {
                let Some(VertexAttributeValues::Float32x3(points)) =
                    mesh.attribute(Mesh::ATTRIBUTE_POSITION)
                else {
                    panic!("missing beacon positions")
                };
                if finish == Pane {
                    glass = points.len();
                }
                cost += points.len();
                for p in points {
                    high = high.max(p[1]);
                }
            }
            (high, glass, cost)
        };
        let (high, panes, cost) = geometry(0., 0.);
        assert!(high > 30. && cost < 12_000);
        assert_eq!(panes, 12 * 4);
        let (shell, panes, _) = geometry(1., 0.);
        assert!((21.3..21.6).contains(&shell));
        assert_eq!(panes, 0);
        let (base, panes, cost) = geometry(6., 1.);
        assert!(base < 3. && panes == 0 && cost < 2500);
    }
}
