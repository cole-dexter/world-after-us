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
            // The east window faces Tideway. A shallow slatted loaf tray
            // faces the side street, with a brass scale next door.
            if x < 0. {
                if interiors::pastries(m, wall, base) {
                    return true;
                }
                let rot = interiors::spoilage(wall.s);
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
                    if rot > 0.61 + 0.37 * rng.f() {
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

/// The cloth bows between the two rails. Its shaded reverse is visible
/// from beneath the canopy, right up to the scalloped valance.
pub(super) fn awning(m: &mut Canvas, wall: &Wall) {
    let near = wall.s.near();
    let stripes = if near { 19 } else { 11 };
    let size = (wall.w - 0.83) / stripes as f32;
    let rot = wall.b.rot;
    let trim = ink(0xf7e5bb);
    let width = Vec3::X * size;
    let bar = vec3(0., 2.26, 1.775);
    if near {
        let half = Vec3::X * (wall.w * 0.5 - 0.4);
        let pivot = bar - vec3(0., 0.036, 0.045);
        m.rod(Metal, pivot - half, pivot + half, 0.041, wall.front.iron);
    }
    for j in 0..stripes {
        let age = sample(wall.key ^ (123 + j as u64));
        if rot > 0.23 && age < rot * 0.4 {
            continue;
        }
        let tint = if j % 2 == 0 {
            wall.front.paint * 1.44
        } else {
            trim
        };
        let tint = tint * (0.94 + age * 0.11 - rot * 0.22);
        let offset = width * ((j as f32 + 0.5) - stripes as f32 * 0.5);
        let lip = bar + offset;
        let back = vec3(0., 2.72, 0.145) + offset;
        if near {
            let sag = lip.lerp(back, 0.48) - Vec3::Y * (0.081 + 0.07 * rot);
            for (a, b) in [(lip, sag), (sag, back)] {
                let pt = (a + b) * 0.5;
                m.rect(Stone, pt, width, b - a, tint);
                m.rect(Stone, pt, -width, b - a, tint * 0.73);
            }
            let hem = lip - Vec3::Y * (0.19 + age * 0.018);
            let span = width * 0.5;
            let fold = span * 0.59;
            let low = hem - Vec3::Y * 0.065;
            let shadow = tint * 0.56;
            m.gradient(
                Stone,
                [hem - span, hem + span, lip + span, lip - span],
                [tint, tint, shadow, shadow],
            );
            m.quad(
                Stone,
                [hem - span, low - fold, low + fold, hem + span],
                tint,
            );
            m.tri(Stone, low - fold, low - Vec3::Y * 0.021, low + fold, tint);
        } else {
            m.rect(Stone, (lip + back) * 0.5, width, back - lip, tint);
            m.front(Stone, lip - Vec3::Y * 0.116, size, 0.232, tint);
        }
    }
}

/// Raking shadows in the stepped limestone on the cinema's blank piers.
/// The bronze strips corrode independently of the stone beneath them.
pub(super) fn fluting(m: &mut Canvas, wall: &Wall, base: f32, top: f32) {
    let f = wall.front;
    for i in 0..5 {
        let k = wall.key ^ (i + 1278);
        let offset = i as f32 - 2.;
        let step = offset.abs();
        let bottom = base + 0.37 + step * 0.26;
        let head = top - 0.49 - step * 0.18 - sample(k) * wall.b.spall * 0.83;
        let height = head - bottom;
        if height < 0.32 {
            continue;
        }
        let relief = 0.33 - step * 0.072;
        let p = vec3(offset * 0.269, (head + bottom) * 0.5, relief);
        let tint = f.trim * (1.05 - step * 0.13);
        m.ledge(
            Stone,
            p - Vec3::Z * relief * 0.5,
            vec3(0.215, height, relief),
            tint,
        );
        if wall.s.near() {
            let mut finish = ink(0xb68e56).lerp(f.iron, wall.b.corrosion);
            if wall.b.corrosion > 0.48 + sample(k ^ 74) * 0.39 {
                finish = f.shell * 0.37;
            }
            m.front(Metal, p + Vec3::Z * 0.006, 0.044, height - 0.17, finish);
            m.ledge(
                Stone,
                vec3(p.x, bottom, relief * 0.5),
                vec3(0.245, 0.14, relief + 0.061),
                tint * 0.72,
            );
        }
    }
}

/// Water wicking up the plinth, two chased grooves, and the drip edge
/// beneath the projecting stone capital.
pub(super) fn pier(m: &mut Canvas, wall: &Wall, x: f32) {
    let trim = wall.front.trim;
    let wet = 0.35 + wall.b.damp * 0.45 + wall.b.spall * 0.2;
    let wear = wall.b.spall.max(wall.b.weathering.mortar);
    let step = 0.381;
    for j in 0..4 {
        let id = hash(wall.key ^ if x < 0. { 391 + j } else { 859 + j });
        let y = 0.687 + step * (j as f32 + 0.5);
        if wear > 0.62 + 0.5 * sample(id) {
            continue;
        }
        let p = vec3(x, y, 0.315);
        let size = Vec2::new(0.566, step - 0.001 - 0.009 * wear);
        let tint = trim * (0.79 + sample(id ^ 627) * 0.22 - 0.09 * wet);
        m.facing_stone(p, size, id, wear, tint);
    }
    let dark = trim.lerp(ink(0x453d29), wet.min(1.)) * 0.37;
    m.gradient(
        Stone,
        points(vec3(x, 0.24, 0.371), Vec3::X * 0.677, Vec3::Y * 0.48),
        [dark, dark * 0.68, trim * 0.69, trim * 0.69],
    );
    m.ledge(
        Stone,
        vec3(x, 0.652, 0.332),
        vec3(0.676, 0.064, 0.139),
        trim * 0.74,
    );
    for side in [-1., 1.] {
        let p = vec3(x + side * 0.212, 1.455, 0.325);
        m.front(Stone, p, 0.026, 1.38, trim * 0.36);
        m.front(Stone, p + Vec3::X * 0.021, 0.016, 1.38, trim);
    }
    m.gradient(
        Stone,
        points(vec3(x, 2.089, 0.323), Vec3::X * 0.567, Vec3::Y * 0.246),
        [trim * 0.84, trim * 0.84, trim * 0.27, trim * 0.34],
    );
    m.shade(vec3(x, 0.032, 0.256), 1.49, 0.91, 0.74);
}

/// A pair of unlit enamel lamps fixed into the bakery cornice. Short
/// goosenecks clear the canvas awning under the first-floor balcony.
pub(super) fn lamps(m: &mut Canvas, wall: &Wall) {
    for side in [-1., 1.] {
        let wear = wall.b.corrosion;
        if wear > 0.48 + 0.37 * sample(wall.key ^ (side + 194.) as u64) {
            continue;
        }
        let iron = wall.front.iron;
        let copper = ink(0x8b5e42).lerp(ink(0x49705d), wear);
        let p = vec3(side * wall.w * 0.233, 3.41, 0.554);
        m.tube(Metal, p, p + Vec3::Z * 0.043, 0.092, 0.067, 8, iron);
        let mut last = p;
        for (y, z) in [(0.13, 0.24), (0.13, 0.38), (0.074, 0.47), (-0.05, 0.5)] {
            let q = p + vec3(0., y, z);
            m.rod(Metal, last, q, 0.024, iron);
            last = q;
        }
        let lip = last - Vec3::Y * 0.129;
        m.tube(Metal, lip, last, 0.191, 0.06, 10, copper);
        m.tube(
            Metal,
            lip - Vec3::Y * 0.022,
            lip + Vec3::Y * 0.008,
            0.2,
            0.2,
            10,
            iron,
        );
        m.tube(
            Glass,
            lip - Vec3::Y * 0.081,
            lip,
            0.06,
            0.105,
            8,
            ink(0xb7a483),
        );
    }
}
