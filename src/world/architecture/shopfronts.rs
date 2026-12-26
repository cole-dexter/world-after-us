//! Small traces of the businesses on Tideway. Draw enamel and old paper
//! directly in local shop coordinates rather than loading signage textures.
use super::*;

pub(super) fn display(m: &mut Canvas, wall: &Wall, x: f32, span: f32) {
    let b = wall.b;
    let fade = (b.damp * 0.21 + b.rot * 0.73).min(1.);
    let cream = ink(0xffdc88).lerp(ink(0x867856), fade);
    let center = vec3(x, 1.57, 0.022);
    match wall.front.store {
        "BAKERY" if b.rot < 0.69 => {
            // Gold-leaf wheat ears, hand-lettered either side of the mullion.
            for d in [-1., 1.] {
                let pt = center + vec3(d * span * 0.25, 0., 0.);
                let title = match (x < 0., d < 0.) {
                    (true, true) => "RYE",
                    (true, false) => "BUNS",
                    (_, true) => "CAKE",
                    _ => "OATS",
                };
                lettering(m, pt - Vec3::Y * 0.29, title, 0.184, cream);
                for y in [-0.48, -0.114] {
                    m.front(Sign, pt + Vec3::Y * y, 0.84, 0.019, cream);
                }
                for j in [-1., 0., 1.] {
                    let foot = pt + Vec3::Y * (-0.059);
                    let axis = vec3(j * 0.21, 0.42 - j.abs() * 0.065, 0.);
                    m.rect(Sign, foot + axis * 0.5, Vec3::X * 0.019, axis, cream);
                    for k in 1..=4 {
                        let stalk = foot + axis * (0.25 + k as f32 * 0.131);
                        for s in [-1., 1.] {
                            let dir = vec3(s * 0.069 + j * 0.024, 0.088, 0.);
                            let left = Vec3::Z.cross(dir) * 0.23;
                            m.quad(
                                Sign,
                                [
                                    stalk,
                                    stalk + dir * 0.51 - left,
                                    stalk + dir,
                                    stalk + dir * 0.51 + left,
                                ],
                                cream,
                            );
                        }
                    }
                }
            }
        }
        "ORIEL" if b.rot < 0.81 => {
            // A miniature lithograph for the film still on the marquee.
            let border = ink(0xead8b6).lerp(ink(0x938361), fade);
            let navy = ink(0x203941).lerp(ink(0x55534b), fade);
            let vermilion = ink(0xdb5337).lerp(ink(0x9f714e), fade);
            let p = center + vec3(span * 0.257 * x.signum(), -0.14, 0.);
            m.front(Sign, p, 0.99, 1.24, border);
            let p = p + Vec3::Z * 0.005;
            m.front(Sign, p, 0.87, 1.12, navy);
            lettering(m, p + vec3(0., 0.424, 0.005), "LAST", 0.147, border);
            lettering(m, p + vec3(0., 0.25, 0.005), "LIGHT", 0.147, border);
            let sun = p + vec3(0.106, -0.096, 0.011);
            m.tube(Sign, sun, sun + Vec3::Z * 0.006, 0.21, 0.21, 18, vermilion);
            for i in 0..6 {
                let y = -0.205 - i as f32 * 0.057;
                m.front(Sign, p + vec3(0., y, 0.021), 0.87, 0.04, navy);
                m.front(
                    Sign,
                    p + vec3(0.111, y, 0.025),
                    0.29 - i as f32 * 0.034,
                    0.017,
                    border,
                );
            }
            m.quad(
                Sign,
                [
                    p + vec3(-0.27, -0.27, 0.024),
                    p + vec3(-0.09, -0.27, 0.024),
                    p + vec3(-0.136, 0.034, 0.024),
                    p + vec3(-0.224, 0.034, 0.024),
                ],
                border,
            );
            m.front(Sign, p + vec3(-0.18, 0.061, 0.023), 0.202, 0.045, vermilion);
            m.front(Sign, p + vec3(-0.18, 0.107, 0.024), 0.099, 0.05, border);
        }
        "BOOKS" | "RECORDS" if b.rot < 0.61 => {
            let p = center + vec3(-span * 0.246, 0.042, 0.);
            m.front(Sign, p, 0.84, 0.44, ink(0x6b392d));
            lettering(m, p + Vec3::Z * 0.007, "USED", 0.166, cream);
        }
        _ => {}
    }
}

pub(super) fn counter(m: &mut Canvas, wall: &Wall, x: f32, rng: &mut Rng) -> bool {
    let b = wall.b;
    let wood = ink(0xbe8357).lerp(ink(0x6d4a34), b.rot);
    let base = vec3(x, 1.143, -0.76);
    match wall.front.store {
        "BAKERY" => {
            let flour = ink(0xf0d9a8).lerp(ink(0x817357), b.rot);
            m.block(Stone, base, vec3(1.67, 0.038, 0.64), wood);
            m.front(
                Sign,
                base + vec3(0., -0.28, 0.399),
                1.24,
                0.31,
                wall.front.paint,
            );
            lettering(m, base + vec3(0., -0.28, 0.406), "BELLWATER", 0.124, flour);
            // A shallow slatted tray under the left pane, scales under the
            // right. The timber stain is a local proxy for food spoilage.
            if x < 0. {
                for z in [-0.26, 0.26] {
                    m.block(
                        Stone,
                        base + vec3(0., 0.084, z),
                        vec3(1.55, 0.117, 0.04),
                        wood,
                    );
                }
                for j in 0..6 {
                    let x = (j as f32 - 2.5) * 0.29;
                    m.block(
                        Stone,
                        base + vec3(x, 0.084, 0.),
                        vec3(0.024, 0.136, 0.55),
                        wood * 1.26,
                    );
                }
                for j in -2..=2 {
                    let rot = (b.rot * 18. + b.damp * 0.64).min(1.);
                    if b.rot > 0.025 + 0.032 * rng.f() {
                        continue;
                    }
                    let angle = rng.range(-0.1, 0.1);
                    let p = base + vec3(j as f32 * 0.29, 0.159, -0.024);
                    m.local(
                        p,
                        Quat::from_rotation_z(angle) * Quat::from_rotation_x(0.46),
                        |m| {
                            let crust =
                                ink(0xe29a45).lerp(ink(0x625237), rot) * rng.range(0.85, 1.17);
                            let tall = rng.range(0.38, 0.58) * (1. - rot * 0.63);
                            let heel = Vec3::Y * -0.11;
                            let crown = Vec3::Y * tall;
                            m.tube(Stone, heel, Vec3::ZERO, 0.059, 0.098, 8, crust * 0.82);
                            m.tube(Stone, Vec3::ZERO, crown, 0.098, 0.084, 8, crust);
                            m.tube(
                                Stone,
                                crown,
                                crown + Vec3::Y * 0.068,
                                0.084,
                                0.026,
                                8,
                                crust * 0.85,
                            );
                            for cut in 1..5 {
                                let t = cut as f32 * 0.20;
                                let p = vec3(0., t * tall, 0.094 - t * 0.014);
                                m.rect(
                                    Sign,
                                    p,
                                    vec3(0.125, 0.064, 0.),
                                    vec3(-0.008, 0.017, 0.),
                                    flour * (1. - rot * 0.77),
                                );
                            }
                        },
                    );
                }
                return true;
            }
            for i in 0..3 {
                let p = base + vec3(0.20 + i as f32 * 0.249, 0.026, -0.04);
                let h = rng.range(0.216, 0.331);
                m.tube(Stone, p, p + Vec3::Y * h, 0.104, 0.113, 10, flour);
                m.tube(
                    Metal,
                    p + Vec3::Y * h,
                    p + Vec3::Y * (h + 0.035),
                    0.12,
                    0.106,
                    10,
                    wall.front.paint,
                );
                m.front(Sign, p + vec3(0., 0.132, 0.12), 0.113, 0.07, ink(0x97452a));
            }
            // Brass scale and folded paper bags on a worn wooden counter.
            let q = base + vec3(-0.41, 0.021, 0.);
            m.tube(
                Metal,
                q,
                q + Vec3::Y * 0.16,
                0.19,
                0.131,
                12,
                wall.front.paint,
            );
            m.tube(
                Metal,
                q + Vec3::Y * 0.15,
                q + Vec3::Y * 0.28,
                0.091,
                0.24,
                12,
                ink(0xd79452),
            );
            m.tube(
                Metal,
                q + Vec3::Y * 0.278,
                q + Vec3::Y * 0.287,
                0.23,
                0.23,
                12,
                ink(0xa56635),
            );
            let dial = q + vec3(0., 0.098, 0.156);
            m.tube(Sign, dial, dial + Vec3::Z * 0.057, 0.083, 0.08, 10, flour);
            m.rod(
                Metal,
                dial + Vec3::Z * 0.06,
                dial + vec3(0.032, 0.051, 0.06),
                0.007,
                ink(0x8a3628),
            );
            for j in 0..(6. * (1. - b.rot)) as usize {
                let r = base + vec3(0.05, 0.036 + 0.032 * j as f32, 0.13);
                m.local(r, Quat::from_rotation_y(rng.range(-0.18, 0.16)), |m| {
                    m.block(Stone, Vec3::ZERO, vec3(0.285, 0.027, 0.29), wood * 1.36);
                });
            }
            true
        }
        "BOOKS" | "POST" => {
            let bindings = [0xa33e2c, 0x2b5966, 0x968359, 0x425833, 0xd19844];
            for j in -1..=1 {
                let mut y = 0.;
                let n = (rng.range(3., 8.) * (1. - b.rot * 0.71)) as usize;
                for _ in 0..n {
                    let h = rng.range(0.048, 0.092);
                    let p = base + vec3(0.5 * j as f32, y + h * 0.5, 0.);
                    let tone = rgb(&bindings, rng.0);
                    m.local(p, Quat::from_rotation_y(rng.range(-0.24, 0.24)), |m| {
                        m.block(Stone, Vec3::ZERO, vec3(0.38, h, 0.26), tone);
                        m.front(Sign, Vec3::Z * 0.135, 0.35, h * 0.65, ink(0xe7cf9d));
                    });
                    y += h;
                }
            }
            true
        }
        _ => false,
    }
}
