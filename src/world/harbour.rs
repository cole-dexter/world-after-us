//! The old east freight quay, outside the simulated streets. The nearest coastal sample provides a proxy for exposure.
use super::{
    letters::lettering,
    mesh::{Finish::*, *},
};
use bevy::{math::vec3, prelude::*};
use std::f32::consts::TAU;

// World sea level minus the 10 cm high local pier datum.
const TIDE: f32 = district::MEAN_SEA_M - 0.1;
const FAIRLEADS: [Vec3; 2] = [vec3(-3.4, 1.18, -1.36), vec3(3.97, 1.47, -0.93)];

/// World coordinates at mean tide. The metal cleat stays on the pier,
/// while the spring line follows the boat fairlead through the tidal cycle.
pub struct Mooring {
    fixed: Vec3,
    fairlead: Vec3,
}
impl Mooring {
    pub fn draw(&self, m: &mut Canvas, offset: f32) {
        let end = self.fairlead + Vec3::Y * offset;
        let span = end.distance(self.fixed);
        let rise = (end.y - self.fixed.y).abs();
        // A shallow parabolic catenary. Less slack when the two ends
        // separate vertically. Each segment ends at the moving fitting.
        let sag = (0.15 * span - 0.12 * rise).clamp(0.09, 0.57);
        m.cable(end, self.fixed, sag, 0.036, ink(0xb0996d));
    }
}

pub fn build(m: &mut Canvas, afloat: &mut Canvas, state: &district::Snapshot) -> Vec<Mooring> {
    let mut lines = Vec::new();
    let mut rng = Rng(95_173);
    let iron = ink(0x434a47);
    let tar = ink(0x463a30);
    let decks = crate::swell::decks(state);
    for (i, (z, width, length)) in crate::swell::BERTHS.into_iter().enumerate() {
        let loss = state.remains[district::index(119.8, z)].loss_mm;
        // The timber retreats from the exposed end. Sample all original
        // boards, pile heads and cargo even if the tide has taken them.
        let decay = (loss / (1.41 + i as f32 * 0.22)).min(1.);
        let usable = decks[i].w;
        let iron = iron.lerp(ink(0x843b22), decay);
        m.local(vec3(119.8, 0.1, z), Quat::IDENTITY, |m| {
            if usable > 0.5 {
                m.block(
                    Stone,
                    vec3(usable * 0.5, -0.385, 0.),
                    vec3(usable, 0.55, width - 0.18),
                    tar,
                );
            }
            for j in 0..(length * 2.) as i32 {
                let col = rgb(&[0x8a725d, 0x796653, 0x877361, 0x745f4c, 0x807468], rng.0);
                let brightness = rng.range(0.9, 1.03);
                let x = j as f32 * 0.5 + 0.25;
                if usable <= 0.5 || x > usable || brightness < 0.9 + decay * 0.048 {
                    continue;
                }
                let tint = col * brightness * (1. - decay * 0.38);
                board(m, x, width, tint, decay, rng.0);
            }
            for sign in [-1., 1.] {
                let z = width * 0.5 * sign;
                if usable > 0.5 {
                    // Timber waler above a steel channel, recessed web in shadow.
                    for (h, depth, thickness, col) in [
                        (-0.12, 0.29, 0.28, ink(0x875d42)),
                        (-0.31, 0.24, 0.09, iron * 0.83),
                        (-0.53, 0.06, 0.36, iron * 0.49),
                        (-0.74, 0.24, 0.08, iron),
                    ] {
                        m.block(
                            if h > -0.26 { Varnish } else { Metal },
                            vec3(usable * 0.5, h, z),
                            vec3(usable, thickness, depth),
                            col * (1. - 0.39 * decay),
                        );
                    }
                }
                let n = (length / 4.) as i32;
                for j in 0..=n {
                    let x = length * j as f32 / n as f32;
                    let p = vec3(x, 0., z);
                    let foot = p - Vec3::Y * 3.15;
                    let head = rng.range(0.25, 0.99);
                    let intact = x <= usable && usable > 0.5;
                    let height = if intact { head } else { head - loss * 0.82 };
                    if height < -2.79 {
                        continue;
                    }
                    let top = p + Vec3::Y * height;
                    pile(m, p, height, decay, rng.0);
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
                    if j == 1 && i == 1 && sign > 0. {
                        staff(m, p, decay);
                    }
                    let outward = Vec3::Z * sign;
                    // Strap and coach bolt through each brace head.
                    m.facing(p, outward, |m| {
                        m.ledge(
                            Metal,
                            vec3(0., -0.36, 0.238),
                            vec3(0.298, 0.52, 0.064),
                            iron,
                        );
                        for dy in [-0.21, -0.49] {
                            let face = vec3(0., dy, 0.267);
                            m.tube(
                                Metal,
                                face,
                                face + Vec3::Z * 0.055,
                                0.064,
                                0.052,
                                8,
                                iron * 1.67,
                            );
                        }
                    });
                    if j > 0 {
                        let span = Vec3::X * length / n as f32;
                        let joint = p - Vec3::Y * 0.48;
                        m.rod(Varnish, foot, joint - span, 0.122, tar);
                        if decay < 0.23 + district::sample(rng.0) * 0.54 {
                            // Cross behind the outside member, on the inner face of the piles.
                            let back = outward * 0.255;
                            m.rod(Varnish, foot - span - back, joint - back, 0.112, tar * 0.74);
                        }
                        m.block(Metal, joint - span * 0.5, vec3(0.067, 0.45, 0.23), iron);
                    }
                    if j % 3 == 1 {
                        if decay < 0.49 && j <= 4 {
                            quayside(m, p, sign, iron, j == 1);
                        }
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
                        Varnish,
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
                            for y in [-1., 1.] {
                                m.ledge(
                                    Varnish,
                                    Vec3::Y * (y * (h * 0.5 - 0.057)),
                                    vec3(1.56, 0.114, 0.063),
                                    ink(0x8d724d),
                                );
                            }
                            for j in -3..=3 {
                                m.front(
                                    Varnish,
                                    Vec3::X * (j as f32 * 0.202) - Vec3::Z * 0.007,
                                    0.014,
                                    h - 0.228,
                                    tar,
                                );
                            }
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
            if usable > 9. && decay < 0.36 {
                m.local(
                    vec3(6.27, -0.068, width * 0.5 - 1.13),
                    Quat::from_rotation_y(-0.14),
                    |m| {
                        landing(m, i);
                    },
                );
            }
            let foundering = (loss / (0.43 + i as f32 * 0.07)).min(1.).powi(3);
            if i != 2 && foundering < 1. {
                let hull = vec3(length * 0.45, TIDE - foundering * 8.8, width * 0.5 + 2.13);
                let list = Quat::from_rotation_y(0.08) * Quat::from_rotation_x(0.64 * foundering);
                // Both ends of each spring line use the actual fitting
                // coordinates. Lines part before the listing boat sinks.
                for (k, ring) in FAIRLEADS.into_iter().enumerate() {
                    let bollard = vec3(
                        hull.x + if k == 0 { -5.98 } else { 5.48 },
                        -0.063,
                        width * 0.5 - 0.38,
                    );
                    if bollard.x + 0.27 < usable {
                        cleat(m, bollard, iron, 1.64);
                        if foundering < 0.13 {
                            lines.push(Mooring {
                                fixed: m.at(bollard + Vec3::Y * 0.209),
                                fairlead: m.at(hull + list * (ring + Vec3::Y * 0.128)),
                            });
                        }
                    }
                }
                afloat.local(m.at(hull), list, |m| launch(m, i, foundering));
            }
        });
    }
    lines
}

// Three facets across a sawn board give each damp edge a separate normal.
// The fasteners are planar to keep the whole harbour in a single bolt batch.
fn board(m: &mut Canvas, x: f32, width: f32, tint: Tone, decay: f32, key: u64) {
    let y = -0.069 + (district::sample(key) - 0.5) * (0.013 + decay * 0.041);
    let p = vec3(x, y, 0.);
    let half = Vec3::Z * (width * 0.5 - 0.08);
    let col = tint.lerp(ink(0x605b4a), 0.59 * decay);
    let mut last = p + vec3(-0.245, -0.046, 0.);
    for (dx, dy, factor) in [(-0.228, 0., 0.72), (0.228, 0., 1.), (0.245, -0.046, 0.58)] {
        let next = p + vec3(dx, dy, 0.);
        let c = col * factor;
        m.gradient(
            Varnish,
            [last + half, next + half, next - half, last - half],
            [c * 0.74, c * 0.82, c, c * 0.94],
        );
        last = next;
    }
    for side in [-1., 1.] {
        let end = p + vec3(0., 0.004, side * (width * 0.5 - 0.37));
        for u in [-0.117, 0.117] {
            m.ground(Metal, end + Vec3::X * u, 0.041, 0.041, ink(0x372d25));
        }
    }
}

// Tidal stains are fixed to the wood, not to the animated water surface.
// Share the ring vertices between adjacent bands geometrically so emergent
// pile stumps stay capped even when part of the intertidal zone has gone.
fn pile(m: &mut Canvas, p: Vec3, height: f32, decay: f32, key: u64) {
    let high = TIDE + 1.08 + 0.29 * district::sample(key);
    let dark = TIDE + 0.21 * district::sample(key ^ 12);
    let timber = ink(0x6d503b).lerp(ink(0x453d32), decay);
    let ring = |i: u64, h: f32| {
        let t = i as f32 * TAU / 10.;
        let r = 0.241 - h * 0.008;
        p + vec3(r * t.sin(), h, r * t.cos())
    };
    for i in 0..10 {
        let id = district::hash(key ^ (57 * i));
        let band = |j: u64| high + 0.127 * district::sample(key ^ (j % 10));
        let mut a = ring(i, -5.9);
        let mut b = ring(i + 1, -5.9);
        for (u, v, base, cap, finish) in [
            (dark, dark, ink(0x2a2722), ink(0x353831), Stone),
            (band(i), band(i + 1), ink(0x32311f), ink(0x616039), Stone),
            (height, height, timber * 0.39, timber, Varnish),
        ] {
            let c = ring(i + 1, v.min(height));
            let d = ring(i, u.min(height));
            let tint = 0.71 + 0.44 * district::sample(id);
            if a != d && b != c {
                m.gradient(
                    finish,
                    [a, b, c, d],
                    [base, base, cap, cap * 0.87].map(|c| c * tint),
                );
            } else if a != d {
                m.tri(finish, a, b, d, base * tint);
            } else if b != c {
                m.tri(finish, a, b, c, base * tint);
            }
            a = d;
            b = c;
        }
        m.tri(Varnish, p + Vec3::Y * height, a, b, timber * 0.86);
    }
}

/// Painted decimetre staff on the harbour-facing side of a fixed pile.
/// The yellow bar marks the original mean sea elevation in both scenarios.
fn staff(m: &mut Canvas, p: Vec3, decay: f32) {
    let pole = p + vec3(-0.12, TIDE, 0.282);
    let pale = ink(0xe9dfb9).lerp(ink(0x594938), decay);
    let red = ink(0x99351f).lerp(ink(0x43322c), decay);
    m.block(Stone, pole + Vec3::Y * 0.36, vec3(0.247, 2.88, 0.049), pale);
    for n in -10_i32..=17 {
        let major = n.rem_euclid(5) == 0;
        let width = if major { 0.23 } else { 0.124 };
        let patch = pole + vec3(-0.115 + width * 0.5, n as f32 * 0.1, 0.026);
        m.front(
            Sign,
            patch,
            width,
            if major { 0.064 } else { 0.039 },
            if n == 0 { ink(0xf7b32c) } else { red },
        );
    }
}

fn crane(m: &mut Canvas, decay: f32) {
    let red = ink(0xb4542c).lerp(ink(0x684235), decay);
    let cream = ink(0xe5bc79).lerp(ink(0x957154), decay);
    let iron = ink(0x444743).lerp(ink(0x853e28), decay);
    let paint = if decay > 0.24 { Oxide } else { Enamel };
    for sign in [-1., 1.] {
        for side in [-1., 1.] {
            let foot = vec3(sign * 1.92, 0., side * 1.91);
            let top = vec3(sign * 1.21, 5.2, side * 1.14);
            m.block(
                Stone,
                foot + Vec3::Y * 0.27,
                vec3(0.93, 0.71, 0.93),
                ink(0x806c59),
            );
            m.block(Metal, foot + Vec3::Y * 0.655, vec3(0.89, 0.07, 0.89), iron);
            m.rod(paint, foot, top, 0.27, red);
            m.rod(Metal, foot, top * vec3(-1., 1., 1.), 0.096, red);
            m.rod(Metal, foot, top * vec3(1., 1., -1.), 0.096, red);
        }
    }
    m.tube(Metal, Vec3::Y * 4.9, Vec3::Y * 5.64, 2.28, 2.28, 18, iron);
    for h in [4.98, 5.49] {
        m.tube(
            paint,
            Vec3::Y * h,
            Vec3::Y * (h + 0.113),
            2.39,
            2.39,
            18,
            red * 0.71,
        );
    }
    for i in 0..32 {
        let (x, z) = (TAU * i as f32 / 32.).sin_cos();
        let p = vec3(x * 2.276, 5.28, z * 2.276);
        m.facing(p, p, |m| {
            m.ledge(Metal, Vec3::ZERO, vec3(0.16, 0.26, 0.14), iron * 1.31)
        });
    }
    m.block(paint, vec3(-0.2, 5.88, 0.), vec3(6.11, 0.48, 4.86), red);
    m.block(
        paint,
        vec3(-1.41, 7.21, 0.),
        vec3(3.31, 2.23, 3.56),
        red * 0.81,
    );
    // Ventilated winch enclosure and stacked ballast slabs.
    for side in [-1., 1.] {
        m.facing(vec3(-1.41, 7.21, side * 1.78), Vec3::Z * side, |m| {
            for x in [-0.92, 0.14, 1.06] {
                m.ledge(
                    paint,
                    vec3(x, 0., 0.024),
                    vec3(0.14, 2.23, 0.117),
                    red * 1.24,
                );
            }
            let vent = vec3(-0.38, 0.23, 0.018);
            m.front(Metal, vent, 0.87, 1.23, iron * 0.42);
            for j in -4..=4 {
                m.rect(
                    Metal,
                    vent + vec3(0., j as f32 * 0.134, 0.045),
                    Vec3::X * 0.88,
                    vec3(0., 0.086, -0.075),
                    red,
                );
            }
            m.front(Sign, vec3(0.61, 0.22, 0.041), 0.72, 0.61, cream);
            lettering(m, vec3(0.61, 0.22, 0.062), "6T", 0.33, iron);
        });
    }
    m.block(Metal, vec3(-1.41, 8.39, 0.), vec3(3.54, 0.14, 3.72), iron);
    for j in 0..3 {
        m.block(
            Spall,
            vec3(-3.38, 6.34 + j as f32 * 0.423, 0.),
            vec3(0.87, 0.405, 3.51),
            ink(0x8c8272),
        );
    }
    for z in [-1.21, 1.21] {
        m.block(
            paint,
            vec3(-3.57, 6.484, z),
            vec3(0.61, 1.68, 0.156),
            red * 0.79,
        );
    }
    m.block(paint, vec3(1.18, 6.68, 1.68), vec3(2.04, 1.2, 1.63), cream);
    let glass = ink(0x3e5457);
    let center = vec3(1.18, 7.81, 1.68);
    for (dir, span, z) in [
        (Vec3::Z, 2.04, 0.805),
        (-Vec3::Z, 2.04, 0.805),
        (Vec3::X, 1.63, 1.015),
        (-Vec3::X, 1.63, 1.015),
    ] {
        m.facing(center + dir * z, dir, |m| {
            for x in [-0.475, 0., 0.475] {
                m.block(
                    Metal,
                    vec3(span * x, 0., 0.),
                    vec3(0.079, 1.17, 0.097),
                    cream,
                );
            }
            for x in [-0.25, 0.25] {
                m.gradient(
                    Glass,
                    points(Vec3::X * (span * x), Vec3::X * (span * 0.5), Vec3::Y * 1.12),
                    [glass * 0.38, glass * 0.63, glass * 1.63, glass * 1.17],
                );
            }
            for y in [-0.53, 0.52] {
                m.block(Metal, vec3(0., y, 0.), vec3(span, 0.085, 0.101), iron);
            }
            if dir == Vec3::X {
                m.rod(
                    Metal,
                    vec3(0., 0.49, 0.078),
                    vec3(0.29, -0.17, 0.083),
                    0.024,
                    iron,
                );
                m.rod(
                    Metal,
                    vec3(0.31, -0.48, 0.085),
                    vec3(0.27, 0.145, 0.085),
                    0.031,
                    iron,
                );
            }
        });
    }
    m.block(paint, vec3(1.18, 8.43, 1.68), vec3(2.29, 0.14, 1.91), red);
    m.block(Metal, vec3(1.18, 8.35, 1.68), vec3(2.46, 0.046, 1.98), iron);
    // Access ladder and bent, intermittent railings on the maintenance walk.
    for dx in [-0.29, 0.29] {
        let base = vec3(-1.72 + dx, -0.072, -2.52);
        m.rod(Metal, base, base + Vec3::Y * 7.23, 0.043, iron);
        let anchor = base + Vec3::Y * 5.95;
        m.rod(Metal, anchor, anchor + Vec3::Z * 0.17, 0.047, iron);
    }
    for j in 0..19 {
        let p = vec3(-1.72, 0.27 + j as f32 * 0.32, -2.52);
        m.rod(Metal, p - Vec3::X * 0.29, p + Vec3::X * 0.29, 0.033, iron);
    }
    for (j, (a, b)) in [
        ((-3.19, 2.36), (0.05, 2.36)),
        ((-3.19, -2.36), (-2.03, -2.36)),
        ((-1.41, -2.36), (2.76, -2.36)),
        ((2.76, -2.36), (2.76, 0.72)),
    ]
    .into_iter()
    .enumerate()
    {
        let p = vec3(a.0, 6.12, a.1);
        let q = vec3(b.0, 6.12, b.1);
        if decay > 0.18 + district::sample(j as u64 + 34) * 0.21 {
            continue;
        }
        let drop = 0.67 * decay * district::sample(j as u64 + 289);
        let r = q + Vec3::Y * (1.09 - drop);
        let s = p + Vec3::Y * 1.09;
        for t in [0., 0.5, 1.] {
            m.rod(Metal, p.lerp(q, t), s.lerp(r, t), 0.036, cream);
        }
        for t in [0.55, 1.] {
            m.rod(Metal, p.lerp(s, t), q.lerp(r, t), 0.038, cream);
        }
    }
    for d in [-0.64, 0.64] {
        let origin = vec3(1.21, 6.49, d);
        let upper = vec3(-1.6, 12.8, d);
        let end = vec3(13.1, 17.9, d);
        let rise = vec3(-0.87, 0.83, 0.);
        m.rod(Metal, upper, vec3(-2.82, 6., d), 0.144, red);
        m.rod(Metal, upper, origin, 0.121, red);
        for p in [upper, end, origin] {
            m.tube(
                Metal,
                p - Vec3::Z * 0.13,
                p + Vec3::Z * 0.13,
                0.28,
                0.28,
                10,
                iron,
            );
            m.tube(
                paint,
                p - Vec3::Z * 0.18,
                p + Vec3::Z * 0.18,
                0.145,
                0.145,
                8,
                red,
            );
        }
        m.rod(Metal, end, end + rise, 0.11, red);
        m.cable(upper, end + rise, 0.29, 0.032, iron);
        m.cable(upper - Vec3::Y * 0.22, end, 0.34, 0.037, iron);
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
    for y in [4.04, 4.31] {
        m.block(paint, vec3(13.1, y, 0.), vec3(0.62, 0.113, 0.76), cream);
    }
    let eye = vec3(13.1, 3.56, 0.);
    m.rod(Metal, eye, eye + Vec3::Y * 0.33, 0.096, iron);
    let mut prev = eye;
    for j in 1..=9 {
        let angle = j as f32 * 0.56;
        let next = eye + vec3(-angle.sin(), angle.cos() - 1., 0.) * 0.262;
        m.tube(
            Metal,
            prev,
            next,
            0.104,
            if j == 9 { 0.018 } else { 0.104 },
            6,
            iron,
        );
        prev = next;
    }
}

fn cleat(m: &mut Canvas, at: Vec3, iron: Tone, scale: f32) {
    m.block(
        Metal,
        at + Vec3::Y * 0.064 * scale,
        vec3(0.16, 0.158, 0.13) * scale,
        iron,
    );
    m.block(
        Metal,
        at + Vec3::Y * 0.143 * scale,
        vec3(0.39, 0.065, 0.107) * scale,
        iron,
    );
}

/// Revolve a low-sided tube in a plane. White tape divides the lifebuoy
/// into quarters; old tyres and the coils of rope have a uniform finish.
fn looped(m: &mut Canvas, center: Vec3, u: Vec3, v: Vec3, r: f32, tint: Tone, tape: bool) {
    let mut a = center + u;
    for j in 1..=16 {
        let (sn, cs) = (j as f32 * TAU / 16.).sin_cos();
        let b = center + u * cs + v * sn;
        let color = if tape && j % 4 == 1 {
            ink(0xe7daba)
        } else {
            tint
        };
        m.tube(Stone, a, b, r, r, 4, color);
        a = b;
    }
}

/// Hull sections run from transom to stem. The antifouling paint extends
/// below the tide, with a dark weed line just over the surface.
fn launch(m: &mut Canvas, n: usize, foundering: f32) {
    let hull =
        rgb(&[0x236464, 0x245669, 0x46685f, 0x93432f], n as u64).lerp(ink(0x51443a), foundering);
    let ivory = ink(0xdac9a4).lerp(ink(0x8d7259), foundering);
    let timber = ink(0x865734);
    let iron = ink(0x313939);
    let boot = ink(0x923e28);
    let sections = [
        (-4.8, 1.01, 1.39),
        (-4.28, 1.24, 1.27),
        (-3.4, 1.36, 1.18),
        (-1.2, 1.53, 1.07),
        (1.2, 1.49, 1.16),
        (2.87, 1.31, 1.28),
        (3.97, 0.93, 1.47),
        (4.71, 0.49, 1.72),
        (5.17, 0.012, 1.94),
    ];
    let station = |(x, w, h): (f32, f32, f32), d: f32| {
        [
            vec3(x, -0.94, w * d * 0.36),
            vec3(x, 0.001, w * d * 0.79),
            vec3(x, 0.138, w * d * 0.84),
            vec3(x, 0.217, w * d * 0.86),
            vec3(x, h - 0.27, w * d * 0.99),
            vec3(x, h - 0.151, w * d),
            vec3(x, h, w * d),
        ]
    };
    let paint = [
        boot * 0.42,
        boot,
        iron * 0.8,
        hull * 0.57,
        hull,
        ivory,
        hull,
    ];
    for d in [-1., 1.] {
        for pair in sections.windows(2) {
            let (a, b) = if d > 0. {
                (station(pair[0], d), station(pair[1], d))
            } else {
                (station(pair[1], d), station(pair[0], d))
            };
            for j in 0..6 {
                let c = paint[j + 1];
                let low = if j == 3 { paint[j] } else { c * 0.86 };
                m.gradient(Metal, [a[j], b[j], b[j + 1], a[j + 1]], [low, low, c, c]);
            }
            let (u, v) = (a[6], b[6]);
            m.gradient(
                Stone,
                [u, v, v.with_z(0.), u.with_z(0.)],
                [timber * 0.61, timber * 0.68, timber * 1.18, timber],
            );
            m.rod(Stone, u, v, 0.066, ivory);
            m.rod(Stone, a[5], b[5], 0.052, iron);
            if pair[0].0 >= 1.2 || pair[0].0 < -3.4 {
                let rail = Vec3::Y * 0.49;
                m.rod(Metal, u + rail, v + rail, 0.026, iron);
                let post = station(pair[0], d)[6];
                m.rod(Metal, post, post + rail, 0.028, iron);
            }
        }
        // Drop fenders from the gunwale on short individual lanyards.
        for (x, y, z, col) in [
            (-3.4, 1.18, 1.36, ivory),
            (-1.2, 1.07, 1.53, iron),
            (1.2, 1.16, 1.49, ivory),
        ] {
            let rail = vec3(x, y, d * z);
            let eye = rail + vec3(0.04, -0.21, d * 0.14);
            let base = eye + vec3(-0.11, -0.46, d * 0.017);
            m.rod(Stone, rail, eye, 0.024, timber);
            m.tube(Metal, eye, base, 0.104, 0.149, 8, col);
            m.tube(Metal, base, base - Vec3::Y * 0.105, 0.149, 0.043, 8, iron);
        }
        for p in FAIRLEADS {
            cleat(m, p.with_z(d * p.z.abs()), iron, 1.);
        }
    }
    // Close the stern, which faces the camera on the east quay.
    let left = station(sections[0], -1.);
    let right = station(sections[0], 1.);
    for j in 0..6 {
        m.quad(
            Metal,
            [left[j], right[j], right[j + 1], left[j + 1]],
            paint[j + 1],
        );
    }
    for p in [
        station(sections[8], 1.)[6],
        station(sections[2], -1.)[6],
        station(sections[2], 1.)[6],
    ] {
        m.rod(Metal, p, p + Vec3::Y * 0.49, 0.03, iron);
    }
    m.rod(
        Metal,
        left[6] + Vec3::Y * 0.49,
        right[6] + Vec3::Y * 0.49,
        0.028,
        iron,
    );
    cabin(m, n, hull, ivory, iron);
    m.block(Stone, vec3(2.81, 1.41, 0.), vec3(1.33, 0.48, 1.24), timber);
    m.block(Metal, vec3(2.81, 1.68, 0.), vec3(1.42, 0.094, 1.32), hull);
    // Mast and stays terminate on the deck fittings, never in mid-air.
    let head = vec3(1.6, 7.35, 0.);
    m.tube(Stone, vec3(1.6, 1.13, 0.), head, 0.126, 0.062, 7, timber);
    m.tube(Metal, head, head + Vec3::Y * 0.87, 0.045, 0.024, 5, iron);
    m.rod(
        Stone,
        vec3(1.6, 5.39, -1.84),
        vec3(1.6, 5.39, 1.84),
        0.061,
        timber,
    );
    for d in [-1., 1.] {
        // The after stay meets the chainplate forward of the wheelhouse.
        let plate = vec3(0.31, 1.13, 1.501 * d);
        m.block(Metal, plate, vec3(0.124, 0.156, 0.079), iron);
        m.rod(Metal, head, plate, 0.023, iron);
        let stop = FAIRLEADS[1].with_z(0.93 * d) + Vec3::Y * 0.128;
        m.rod(Metal, head, stop, 0.023, iron);
        let pendant = vec3(1.6, 5.39, 1.67 * d);
        m.rod(Metal, head, pendant, 0.016, iron);
        m.tube(
            Metal,
            pendant,
            pendant - Vec3::Y * 0.17,
            0.041,
            0.15,
            7,
            iron,
        );
        m.tube(
            Glass,
            pendant - Vec3::Y * 0.17,
            pendant - Vec3::Y * 0.29,
            0.112,
            0.068,
            8,
            ivory,
        );
    }
    m.tube(
        Glass,
        head - Vec3::Y * 0.13,
        head + Vec3::Y * 0.11,
        0.123,
        0.114,
        8,
        ivory,
    );
}

fn cabin(m: &mut Canvas, n: usize, hull: Tone, ivory: Tone, iron: Tone) {
    let glass = ink(0x3b5158);
    let timber = ink(0x654332);
    let safety = ink(0xd05c29);
    m.block(Stone, vec3(-1.43, 1.59, 0.), vec3(2.93, 1.15, 2.23), ivory);
    m.block(
        Metal,
        vec3(-1.43, 2.15, 0.),
        vec3(3.02, 0.098, 2.32),
        timber,
    );
    m.block(Metal, vec3(-1.43, 2.57, 0.), vec3(2.89, 0.87, 2.19), ivory);
    m.block(Metal, vec3(-1.43, 3.05, 0.), vec3(3.38, 0.145, 2.57), hull);
    m.block(Metal, vec3(-1.43, 3.15, 0.), vec3(3.27, 0.063, 2.49), ivory);
    let panes = |m: &mut Canvas, w: f32| {
        for i in -1..=1 {
            let x = i as f32 * w;
            let tint = glass * (1. + i as f32 * 0.16);
            m.front(Metal, vec3(x, 2.586, 0.), w - 0.07, 0.74, iron);
            m.gradient(
                Glass,
                points(
                    vec3(x, 2.586, 0.012),
                    Vec3::X * (w - 0.137),
                    Vec3::Y * 0.651,
                ),
                [tint * 0.31, tint * 0.52, tint * 1.54, tint * 1.89],
            );
            m.front(Metal, vec3(x, 2.783, 0.018), w - 0.126, 0.033, iron);
        }
    };
    for d in [-1., 1.] {
        m.facing(vec3(-1.43, 0., 1.105 * d), Vec3::Z * d, |m| {
            panes(m, 0.934);
            m.front(Metal, vec3(0., 1.385, 0.02), 2.94, 0.139, hull);
            let plate = vec3(0.411 * d, 1.806, 0.03);
            m.front(Metal, plate, 1.381, 0.476, hull * 0.62);
            lettering(
                m,
                plate + Vec3::Z * 0.009,
                ["B 42", "B 16", "B 10", "B 71"][n],
                0.292,
                ivory,
            );
            looped(
                m,
                vec3(-0.818 * d, 1.77, 0.104),
                Vec3::X * 0.294,
                Vec3::Y * 0.294,
                0.084,
                safety,
                true,
            );
            let lamp = vec3(0.89 * d, 3.167, 0.);
            m.block(
                Metal,
                lamp + Vec3::Y * 0.094,
                vec3(0.41, 0.185, 0.251),
                iron,
            );
            let lens = ink(if d > 0. { 0x167852 } else { 0xad3425 });
            m.front(Glass, lamp + vec3(0., 0.092, 0.132), 0.317, 0.124, lens);
        });
    }
    m.facing(Vec3::X * 0.022, Vec3::X, |m| panes(m, 0.716));
    m.facing(Vec3::NEG_X * 2.89, Vec3::NEG_X, |m| {
        panes(m, 0.706);
        m.ledge(
            Metal,
            vec3(0., 2.054, 0.045),
            vec3(0.824, 1.683, 0.087),
            timber,
        );
        m.front(Metal, vec3(0., 1.65, 0.094), 0.696, 0.724, timber * 0.72);
        m.front(Glass, vec3(0., 2.512, 0.094), 0.673, 0.57, glass);
        m.ledge(
            Metal,
            vec3(0.245, 1.96, 0.12),
            vec3(0.189, 0.053, 0.083),
            iron,
        );
        for x in [-0.741, 0.741] {
            for j in 0..4 {
                m.front(
                    Metal,
                    vec3(x, 1.62 + j as f32 * 0.082, 0.021),
                    0.351,
                    0.036,
                    hull * 0.49,
                );
            }
        }
    });
    m.tube(
        Metal,
        vec3(-2.49, 3.15, -0.63),
        vec3(-2.49, 4.09, -0.63),
        0.159,
        0.158,
        8,
        iron,
    );
    m.tube(
        Metal,
        vec3(-2.49, 4.07, -0.63),
        vec3(-2.49, 4.15, -0.63),
        0.229,
        0.152,
        8,
        iron,
    );
    m.rod(
        Metal,
        vec3(-2.55, 3.16, 0.76),
        vec3(-2.99, 5.13, 0.76),
        0.022,
        iron,
    );
    let hub = vec3(-0.862, 3.526, 0.);
    m.tube(Metal, hub - Vec3::Y * 0.41, hub, 0.103, 0.055, 6, iron);
    m.block(Metal, hub, vec3(0.177, 0.172, 1.43), ivory);
    m.block(
        Metal,
        hub + Vec3::Y * 0.093,
        vec3(0.231, 0.121, 0.369),
        hull,
    );
}

/// Slatted fish crates, a coil of line and marker floats.
fn landing(m: &mut Canvas, n: usize) {
    let paint = rgb(&[0x57767a, 0x375b62, 0x73583a], n as u64);
    let rope = ink(0xb69c6f);
    let steel = ink(0x444039);
    m.shade(Vec3::Y * 0.011, 4.13, 2.71, 0.59);
    for j in 0..3 {
        let base = vec3(
            if j == 0 { -0.65 } else { 0.58 },
            if j == 2 { 0.539 } else { 0. },
            0.,
        );
        m.local(
            base,
            Quat::from_rotation_y(if j == 2 { 0.132 } else { 0. }),
            |m| {
                m.block(Stone, vec3(0., 0.22, 0.), vec3(1.04, 0.451, 0.809), steel);
                for k in 0..4 {
                    let y = 0.07 + k as f32 * 0.141;
                    m.block(Metal, Vec3::Y * y, vec3(1.104, 0.106, 0.857), paint);
                }
                for x in [-0.46, 0.46] {
                    m.block(
                        Stone,
                        vec3(x, 0.267, 0.),
                        vec3(0.073, 0.535, 0.908),
                        rope * 0.74,
                    );
                }
            },
        );
    }
    for i in 0..3 {
        let r = 0.284 + i as f32 * 0.073;
        looped(
            m,
            vec3(-1.812, 0.041, 0.),
            Vec3::X * r,
            Vec3::Z * r,
            0.04,
            rope,
            false,
        );
        let p = vec3(-0.948 + i as f32 * 0.302, 0.549, 0.04);
        let buoy = ink(if i == 1 { 0xb9a773 } else { 0xce5320 });
        m.tube(Metal, p, p + Vec3::Y * 0.17, 0.086, 0.157, 7, buoy);
        m.tube(
            Metal,
            p + Vec3::Y * 0.17,
            p + Vec3::Y * 0.357,
            0.157,
            0.045,
            7,
            buoy,
        );
        m.rod(Stone, p + Vec3::Y * 0.35, p + Vec3::Y * 0.42, 0.032, steel);
    }
}

fn quayside(m: &mut Canvas, p: Vec3, side: f32, metal: Tone, ladder: bool) {
    let iron = ink(0x262829);
    let tire = p + vec3(-0.86, -0.67, side * 0.303);
    looped(
        m,
        tire,
        Vec3::X * 0.373,
        Vec3::Y * 0.373,
        0.114,
        iron,
        false,
    );
    for dx in [-0.156, 0.156] {
        m.rod(
            Stone,
            p + vec3(-0.86 + dx, 0., side * 0.084),
            tire + vec3(dx, 0.345, 0.),
            0.042,
            metal,
        );
    }
    if ladder {
        let center = p + vec3(-2.18, 0., side * 0.261);
        for dx in [-0.342, 0.342] {
            let top = center + Vec3::X * dx + Vec3::Y * 0.51;
            m.rod(Metal, top, top - Vec3::Y * 2.61, 0.043, metal);
            m.rod(Metal, top, top - Vec3::Z * side * 0.652, 0.042, metal);
            m.rod(
                Metal,
                top - Vec3::Z * side * 0.652,
                top - vec3(0., 0.61, side * 0.652),
                0.042,
                metal,
            );
        }
        for j in 0..6 {
            let h = center - Vec3::Y * (0.16 + j as f32 * 0.32);
            m.rod(Metal, h - Vec3::X * 0.34, h + Vec3::X * 0.34, 0.035, metal);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use district::{Climate, DEFAULT_SEED, District, MEAN_SEA_M, Snapshot};

    #[test]
    fn worn_piles_reach_below_ebb_and_stop_at_the_broken_head() {
        use bevy::mesh::VertexAttributeValues;
        for head in [0.9, -0.542, -1.71, -2.78] {
            let mut m = Canvas::default();
            pile(&mut m, Vec3::ZERO, head, 0.79, 3773);
            let mut low = 0f32;
            let mut high = -9f32;
            let mut count = 0;
            for (_, mesh) in m.bake() {
                let Some(VertexAttributeValues::Float32x3(pos)) =
                    mesh.attribute(Mesh::ATTRIBUTE_POSITION)
                else {
                    panic!("missing piles")
                };
                count += pos.len();
                for p in pos {
                    low = low.min(p[1]);
                    high = high.max(p[1]);
                }
            }
            assert!(low < -5.8 && (high - head).abs() < 1e-5);
            assert!((70..=150).contains(&count));
        }
    }

    #[test]
    fn new_quay_detail_has_a_bounded_cost_and_succumbs_to_retreat() {
        let mut state = Snapshot::fresh(&District::new(DEFAULT_SEED));
        let count = |state: &Snapshot| {
            let mut m = Canvas::default();
            build(&mut m, &mut Canvas::default(), state);
            m.bake()
                .iter()
                .map(|(_, mesh)| mesh.count_vertices())
                .sum::<usize>()
        };
        let cost = count(&state);
        assert!((30_000..120_000).contains(&cost), "quay cost {cost}");
        for site in &mut state.remains {
            site.loss_mm = 6.;
        }
        assert_eq!(count(&state), 0);
    }

    #[test]
    fn moving_fairleads_clear_both_tides_and_disappear_after_foundering() {
        let mut state = Snapshot::fresh(&District::new(DEFAULT_SEED));
        let mut dock = Canvas::default();
        let mut boats = Canvas::default();
        let lines = build(&mut dock, &mut boats, &state);
        assert_eq!(lines.len(), 6);
        for climate in [Climate::Bellwater, Climate::HighWater] {
            for hour in [0, 6, 18] {
                let sea = climate.sea_level_m(hour * 3600);
                let rise = sea - MEAN_SEA_M;
                let mut rope = Canvas::default();
                for line in &lines {
                    let fitting = line.fairlead.y + rise;
                    assert!(line.fixed.y > sea && fitting > sea + 1.);
                    line.draw(&mut rope, rise);
                }
                assert_eq!(rope.bake().len(), 1);
            }
        }
        for site in &mut state.remains {
            site.loss_mm = 3.;
        }
        let mut boats = Canvas::default();
        assert!(build(&mut dock, &mut boats, &state).is_empty());
        assert!(boats.bake().is_empty());
    }
}
