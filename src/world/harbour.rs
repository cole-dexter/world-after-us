//! The old east freight quay, outside the simulated streets. The nearest coastal sample provides a proxy for exposure.
use super::{
    letters::lettering,
    mesh::{Finish::*, *},
};
use bevy::{math::vec3, prelude::*};

pub fn build(m: &mut Canvas, state: &district::Snapshot) {
    let mut rng = Rng(95_173);
    let iron = ink(0x434a47);
    let tar = ink(0x463a30);
    for (i, z) in [-52., -6., 28., 77.].into_iter().enumerate() {
        let width = if i == 1 { 8.4 } else { 5.4 };
        let length = [31., 51., 39., 58.][i];
        let loss = state.remains[district::index(119.8, z)].loss_mm;
        // The timber retreats from the exposed end. Sample all original
        // boards, pile heads and cargo even if the tide has taken them.
        let decay = (loss / (1.41 + i as f32 * 0.22)).min(1.);
        let usable = length * (1. - decay * decay);
        let iron = iron.lerp(ink(0x843b22), decay);
        m.local(vec3(119.8, 0.1, z), Quat::IDENTITY, |m| {
            if usable > 0.5 {
                m.block(
                    Stone,
                    vec3(usable * 0.5, -0.41, 0.),
                    vec3(usable, 0.67, width),
                    tar,
                );
            }
            for j in 0..(length * 2.) as i32 {
                let col = rgb(&[0x94745b, 0x796653, 0x8e785e, 0x79634e, 0x89796a], rng.0);
                let brightness = rng.range(0.9, 1.03);
                let x = j as f32 * 0.5 + 0.25;
                if x > usable || brightness < 0.9 + decay * 0.048 {
                    continue;
                }
                m.ground(
                    Stone,
                    vec3(x, -0.073, 0.),
                    0.489,
                    width - 0.16,
                    col * brightness * (1. - decay * 0.38),
                );
            }
            for sign in [-1., 1.] {
                let z = width * 0.5 * sign;
                if usable > 0.5 {
                    m.block(
                        Stone,
                        vec3(usable * 0.5, -0.12, z),
                        vec3(usable, 0.28, 0.29),
                        ink(0x875d42),
                    );
                }
                let n = (length / 4.) as i32;
                for j in 0..=n {
                    let x = length * j as f32 / n as f32;
                    let p = vec3(x, 0., z);
                    let foot = p - Vec3::Y * 2.11;
                    let head = rng.range(0.25, 0.99);
                    let intact = x <= usable && usable > 0.5;
                    let height = if intact { head } else { head - loss * 0.82 };
                    if height < -1.83 {
                        continue;
                    }
                    let top = p + Vec3::Y * height;
                    m.tube(Stone, foot, top, 0.28, 0.23, 8, tar);
                    if !intact {
                        continue;
                    }
                    m.tube(
                        Metal,
                        top - Vec3::Y * 0.15,
                        top + Vec3::Y * 0.02,
                        0.25,
                        0.25,
                        8,
                        iron,
                    );
                    if j > 0 {
                        m.rod(
                            Stone,
                            foot,
                            p - Vec3::X * length / n as f32 - Vec3::Y * 0.21,
                            0.122,
                            tar,
                        );
                    }
                    if j % 3 == 1 {
                        m.tube(
                            Metal,
                            p - Vec3::Z * (sign * 0.49),
                            p + vec3(0., 0.42, -sign * 0.49),
                            0.19,
                            0.14,
                            8,
                            iron,
                        );
                    }
                }
            }
            for _ in 0..(i + 1) * 2 {
                let p = vec3(
                    rng.range(5., length - 6.),
                    -0.04,
                    rng.range(-width * 0.33, width * 0.33),
                );
                let h = rng.range(0.83, 1.52);
                let angle = rng.range(-0.24, 0.31);
                if p.x + 1. > usable || decay > 0.28 + 0.63 * angle.abs() {
                    continue;
                }
                m.local(p, Quat::from_rotation_y(angle), |m| {
                    m.block(
                        Stone,
                        Vec3::Y * (0.5 * h),
                        vec3(1.56, h, 1.19),
                        ink(0x9d8258),
                    );
                    for side in [-1., 1.] {
                        let mut band = |x| {
                            m.block(
                                Metal,
                                vec3(x, h * 0.5, 0.),
                                vec3(0.061, h + 0.03, 1.22),
                                iron,
                            )
                        };
                        band(0.54 * side);
                        m.facing(vec3(0., h * 0.5, 0.61 * side), Vec3::Z * side, |m| {
                            m.front(Sign, Vec3::Z * 0.023, 0.62, 0.3, ink(0xcebc87));
                            lettering(m, Vec3::Z * 0.037, "07", 0.18, tar);
                        });
                    }
                });
            }
            if (i == 1 || i == 3) && usable > length * 0.79 + 2.4 {
                m.local(
                    vec3(length * 0.79, 0., 0.),
                    Quat::from_rotation_y(if i == 1 { -0.82 } else { 0.37 }),
                    |m| crane(m, decay),
                );
            }
            let foundering = (loss / (0.43 + i as f32 * 0.07)).min(1.).powi(3);
            if i != 2 && foundering < 1. {
                m.local(
                    vec3(length * 0.45, -1.76 - foundering * 8.8, width * 0.5 + 2.37),
                    Quat::from_rotation_y(0.08) * Quat::from_rotation_x(0.64 * foundering),
                    launch,
                );
            }
        });
    }
}

fn crane(m: &mut Canvas, decay: f32) {
    let red = ink(0xb4542c).lerp(ink(0x684235), decay);
    let cream = ink(0xe5bc79);
    let iron = ink(0x444743);
    for sign in [-1., 1.] {
        for side in [-1., 1.] {
            let foot = vec3(sign * 1.92, 0., side * 1.91);
            let top = vec3(sign * 1.21, 5.2, side * 1.14);
            m.block(
                Stone,
                foot + Vec3::Y * 0.31,
                vec3(0.93, 0.62, 0.93),
                ink(0x806c59),
            );
            m.rod(Metal, foot, top, 0.27, red);
            m.rod(Metal, foot, top * vec3(-1., 1., 1.), 0.096, red);
            m.rod(Metal, foot, top * vec3(1., 1., -1.), 0.096, red);
        }
    }
    m.tube(Metal, Vec3::Y * 4.9, Vec3::Y * 5.62, 2.28, 2.28, 12, iron);
    m.block(Metal, vec3(-0.2, 5.88, 0.), vec3(6.11, 0.48, 4.86), red);
    m.block(Metal, vec3(-1.41, 7.21, 0.), vec3(3.31, 2.23, 3.56), red);
    m.block(Stone, vec3(1.18, 6.68, 1.68), vec3(2.04, 1.2, 1.63), cream);
    m.block(
        Glass,
        vec3(1.18, 7.81, 1.68),
        vec3(1.99, 1.12, 1.58),
        ink(0x374c51),
    );
    m.block(Metal, vec3(1.18, 8.43, 1.68), vec3(2.22, 0.14, 1.83), red);
    for x in [0.19, 1.18, 2.17] {
        m.block(Metal, vec3(x, 7.81, 2.48), vec3(0.086, 1.17, 0.094), cream);
    }
    for d in [-0.64, 0.64] {
        let origin = vec3(1.21, 6.49, d);
        let upper = vec3(-1.6, 12.8, d);
        let end = vec3(13.1, 17.9, d);
        let rise = vec3(-0.87, 0.83, 0.);
        m.rod(Metal, upper, vec3(-2.82, 6., d), 0.144, red);
        m.rod(Metal, upper, origin, 0.121, red);
        m.cable(upper, end + rise, 0.29, 0.032, iron);
        for off in [Vec3::ZERO, rise] {
            m.rod(Metal, origin + off, end + off, 0.096, red);
        }
        for n in 0..11 {
            let a = origin.lerp(end, n as f32 / 11.);
            let b = origin.lerp(end, (n + 1) as f32 / 11.);
            let x = if n % 2 == 0 { rise } else { Vec3::ZERO };
            m.rod(Metal, a + x, b + rise - x, 0.071, red);
            m.rod(Metal, a, a - Vec3::Z * d, 0.059, red);
        }
        m.rod(Metal, end, vec3(13.1, 4.2, d * 0.43), 0.034, iron);
    }
    m.block(Metal, vec3(13.1, 4.19, 0.), vec3(0.59, 0.71, 0.73), iron);
    m.rod(
        Metal,
        vec3(13.1, 3.93, 0.),
        vec3(13.26, 3.43, 0.),
        0.107,
        red,
    );
}

/// A small wooden harbour launch, hull sections running from stern to bow.
fn launch(m: &mut Canvas) {
    let hull = ink(0x236464);
    let ivory = ink(0xdbcca9);
    let mast = ink(0x7e5134);
    let iron = ink(0x3c4546);
    let sections = [
        (-4.8, 1.01, 1.39),
        (-3.4, 1.36, 1.18),
        (-1.2, 1.53, 1.07),
        (1.2, 1.49, 1.16),
        (3.97, 0.93, 1.47),
        (5.17, 0.013, 1.94),
    ];
    for pair in sections.windows(2) {
        for side in [-1., 1.] {
            let pos = |i: usize| {
                let (x, z, h) = pair[i];
                vec3(x, h, z * side)
            };
            let low = |i: usize| {
                let p = pos(i);
                vec3(p.x, -0.65, p.z * 0.67)
            };
            let mut v = [low(0), low(1), pos(1), pos(0)];
            if side < 0. {
                v.reverse();
            }
            m.quad(Stone, v, hull);
            let a = pos(0);
            let b = pos(1);
            let mut deck = [a, b, b * vec3(1., 1., 0.), a * vec3(1., 1., 0.)];
            if side < 0. {
                deck.reverse();
            }
            m.quad(Stone, deck, ink(0x977952));
            m.rod(Stone, a, b, 0.096, ivory);
            m.rod(Stone, a - Vec3::Y * 0.19, b - Vec3::Y * 0.19, 0.052, ivory);
        }
    }
    m.front(Stone, vec3(0., 1.62, 1.312), 1.8, 0.4, hull);
    m.block(Stone, vec3(-1.48, 1.71, 0.), vec3(3.1, 1.18, 2.35), ivory);
    m.block(
        Glass,
        vec3(-1.48, 2.68, 0.),
        vec3(2.98, 0.94, 2.24),
        ink(0x416675),
    );
    for side in [-1., 1.] {
        for x in [-2.95, -1.96, -0.98, 0.] {
            m.block(
                Metal,
                vec3(x, 2.64, 1.115 * side),
                vec3(0.075, 1.12, 0.065),
                ivory,
            );
        }
        m.rod(
            Metal,
            vec3(1.6, 7.75, 0.),
            vec3(-2.1, 1.34, 1.26 * side),
            0.022,
            iron,
        );
        m.rod(
            Metal,
            vec3(1.6, 7.75, 0.),
            vec3(4.1, 1.67, 0.73 * side),
            0.02,
            iron,
        );
    }
    m.block(Metal, vec3(-1.48, 3.19, 0.), vec3(3.31, 0.16, 2.57), hull);
    m.tube(
        Metal,
        vec3(-2.39, 3.21, 0.),
        vec3(-2.39, 4.3, 0.),
        0.265,
        0.26,
        10,
        iron,
    );
    m.tube(
        Stone,
        vec3(1.6, 1.17, 0.),
        vec3(1.6, 8.52, 0.),
        0.133,
        0.07,
        7,
        mast,
    );
    m.rod(
        Stone,
        vec3(1.61, 5.49, -1.84),
        vec3(1.61, 5.49, 1.84),
        0.06,
        mast,
    );
    m.cable(
        vec3(-3.68, 1.21, -1.24),
        vec3(-5.31, 2.14, -2.31),
        0.28,
        0.048,
        mast,
    );
}
