//! Equipment is attached to a structural bay. It leaves with the top slab.
//! Rotate the plan once per building so the four roofs complement each other.
use super::*;

pub(super) fn terrace(m: &mut Canvas, s: Scene, l: &Lot, k: usize, b: Bay, f: &Front, key: u64) {
    let orientation = Quat::from_rotation_y((key & 3) as f32 * FRAC_PI_2);
    let plan = (k + (hash(l.key ^ 12081) as usize & 3)) % 4;
    let iron = f.iron;
    let zinc = ink(0x899595).lerp(ink(0x7d4931), b.corrosion);
    if !s.far() {
        // Lap joints in the roofing felt, flashing at exposed edges and
        // dark patches where moisture collects below the surface.
        for row in 1..l.w as i32 {
            m.ground(
                Stone,
                vec3(row as f32 - l.w * 0.5, 0.014, 0.),
                0.036,
                l.d,
                ink(0x514f4b),
            );
        }
        if b.damp > 0.08 {
            let mut rng = Rng(key);
            for _ in 0..4 {
                let p = vec3(
                    rng.range(-0.35, 0.35) * l.w,
                    0.019,
                    rng.range(-0.35, 0.35) * l.d,
                );
                m.patch(
                    Stone,
                    p,
                    Vec2::new(1.8, 1.26) * b.damp,
                    9,
                    rng.0,
                    ink(0x5e6156),
                );
            }
        }
    }
    m.local(Vec3::ZERO, orientation, |m| {
        match plan {
            0 => {
                // A masonry stair enclosure and a vent chase rising past it.
                m.block(
                    Brick,
                    vec3(-0.3, 1.32, -0.6),
                    vec3(3.62, 2.64, 3.28),
                    f.shell * 0.83,
                );
                m.block(
                    Stone,
                    vec3(-0.3, 2.73, -0.6),
                    vec3(3.87, 0.2, 3.5),
                    f.trim * 0.74,
                );
                m.block(Metal, vec3(-0.3, 2.85, -0.6), vec3(3.72, 0.08, 3.42), iron);
                m.block(
                    Brick,
                    vec3(1.85, 1.68, -1.08),
                    vec3(0.82, 3.36, 1.28),
                    f.shell * 0.72,
                );
                m.block(
                    Stone,
                    vec3(1.85, 3.43, -1.08),
                    vec3(0.94, 0.14, 1.4),
                    f.trim,
                );
                if !s.far() {
                    m.ledge(
                        Metal,
                        vec3(-0.22, 1.07, 1.055),
                        vec3(1.16, 2.14, 0.09),
                        iron,
                    );
                    m.front(Metal, vec3(-0.22, 1.03, 1.11), 1.04, 2.06, f.paint * 0.85);
                    m.ledge(Metal, vec3(-0.22, 2.22, 1.25), vec3(1.53, 0.085, 0.6), zinc);
                    for i in 0..6 {
                        m.front(
                            Metal,
                            vec3(-0.22, 0.32 + 0.077 * i as f32, 1.13),
                            0.77,
                            0.05,
                            iron,
                        );
                    }
                    m.block(Metal, vec3(0.18, 1.05, 1.15), vec3(0.14, 0.046, 0.12), zinc);
                    for z in [-1.36, -0.8] {
                        let p = vec3(1.85, 3.48, z);
                        m.tube(Brick, p, p + Vec3::Y * 0.6, 0.21, 0.16, 8, ink(0xa76445));
                        m.tube(
                            Metal,
                            p + Vec3::Y * 0.59,
                            p + Vec3::Y * 0.63,
                            0.125,
                            0.125,
                            8,
                            iron * 0.42,
                        );
                    }
                    for z in [-1.23, -0.5] {
                        m.rod(
                            Metal,
                            vec3(-2.32, 0.14, z),
                            vec3(-2.32, 3.44, z),
                            0.047,
                            iron,
                        );
                        m.rod(
                            Metal,
                            vec3(-2.32, 3.44, z),
                            vec3(-1.9, 2.84, z),
                            0.047,
                            iron,
                        );
                    }
                    for j in 1..=10 {
                        let a = vec3(-2.32, 0.29 * j as f32, -1.23);
                        m.rod(Metal, a, a + Vec3::Z * 0.73, 0.03, iron);
                    }
                }
            }
            1 => {
                // A glazed lantern running along the upper corridor.
                m.block(Stone, Vec3::Y * 0.32, vec3(5.08, 0.64, 2.72), f.trim * 0.62);
                m.block(Metal, Vec3::Y * 0.66, vec3(5.2, 0.08, 2.83), iron);
                for side in [-1., 1.] {
                    let a = vec3(0., 0.7, 1.39 * side);
                    let peak = Vec3::Y * 1.65;
                    let dx = Vec3::X * 2.55 * side;
                    let tint = ink(0x4b6b76).lerp(ink(0x313b35), b.damp * 0.7);
                    m.tri(Metal, a + dx, peak + dx, dx + Vec3::Y * 0.7, iron);
                    if s.far() {
                        m.rect(Glass, (peak + a) * 0.5, dx * 2., peak - a, tint);
                    } else {
                        for j in 0..6 {
                            let p = a + dx * (j as f32 / 3. - 1.);
                            let q = peak + p - a;
                            m.rod(Metal, p, q, 0.058, iron);
                            if sample(key ^ (j + 22)) > b.crack * 0.53 {
                                m.quad(
                                    Glass,
                                    [p, p + dx / 3., q + dx / 3., q],
                                    tint * (0.76 + 0.48 * sample(key ^ j)),
                                );
                            }
                        }
                        m.rod(Metal, a + dx, peak + dx, 0.058, iron);
                        let mid = a.lerp(peak, 0.5) + Vec3::Y * 0.018;
                        m.rod(Metal, mid - dx, mid + dx, 0.035, iron);
                    }
                }
                m.rod(
                    Metal,
                    vec3(-2.62, 1.65, 0.),
                    vec3(2.62, 1.65, 0.),
                    0.083,
                    zinc,
                );
            }
            2 if !s.far() => {
                // Two different equipment cases share a supply plenum.
                for dx in [-1.24, 1.24] {
                    let h = if dx < 0. { 1.24 } else { 0.91 };
                    m.block(Stone, vec3(dx, h * 0.5, -0.47), vec3(1.79, h, 1.68), zinc);
                    m.block(Metal, vec3(dx, h, -0.47), vec3(1.86, 0.11, 1.76), iron);
                    let pt = vec3(dx, h + 0.06, -0.47);
                    m.tube(
                        Metal,
                        pt,
                        pt + Vec3::Y * 0.055,
                        0.57,
                        0.59,
                        12,
                        ink(0x252c2a),
                    );
                    if s.near() {
                        for j in 0..5 {
                            m.front(
                                Metal,
                                vec3(dx, h * (0.23 + j as f32 * 0.13), 0.385),
                                1.48,
                                0.047,
                                iron,
                            );
                            let (sn, cs) = (TAU * j as f32 / 5.).sin_cos();
                            let a = pt + Vec3::Y * 0.067;
                            m.tri(
                                Metal,
                                a,
                                a + vec3(cs, 0., sn) * 0.52,
                                a + vec3(sn + cs, 0., sn - cs) * 0.33,
                                zinc * 0.48,
                            );
                        }
                    }
                    m.block(
                        Metal,
                        vec3(dx, 0.5, -1.62),
                        vec3(0.63, 0.48, 0.88),
                        zinc * 0.78,
                    );
                }
                m.block(
                    Metal,
                    vec3(0., 0.5, -2.27),
                    vec3(3.1, 0.49, 0.51),
                    zinc * 0.8,
                );
                m.block(Metal, vec3(0., 0.16, -2.27), vec3(0.83, 0.32, 0.73), iron);
            }
            _ if !s.far() => {
                // Aerial and old ceramic flues, with a coax running to a hatch.
                let p = vec3(-2.66, 0., -2.);
                m.block(Stone, p + Vec3::Y * 0.14, vec3(0.71, 0.28, 0.71), f.trim);
                m.rod(Metal, p, p + Vec3::Y * 4.26, 0.045, iron);
                for j in 0..4 {
                    let q = p + Vec3::Y * (3.22 + j as f32 * 0.29);
                    let d = Vec3::X * (0.92 - j as f32 * 0.105);
                    m.rod(Metal, q - d, q + d, 0.028, iron);
                }
                m.cable(
                    p + Vec3::Y * 3.2,
                    vec3(0.87, 0.34, -1.75),
                    0.46,
                    0.022,
                    iron,
                );
                m.block(Metal, vec3(1.33, 0.16, -1.82), vec3(1.26, 0.32, 1.), zinc);
                m.block(
                    Brick,
                    vec3(1.6, 0.58, 1.75),
                    vec3(2.22, 1.16, 0.92),
                    f.shell,
                );
                m.block(Stone, vec3(1.6, 1.21, 1.75), vec3(2.34, 0.11, 1.04), f.trim);
                for j in 0..3 {
                    let q = vec3(0.96 + 0.64 * j as f32, 1.25, 1.75);
                    m.tube(Brick, q, q + Vec3::Y * 0.68, 0.25, 0.18, 8, ink(0xa5593b));
                    m.tube(
                        Metal,
                        q + Vec3::Y * 0.66,
                        q + Vec3::Y * 0.73,
                        0.215,
                        0.215,
                        8,
                        iron,
                    );
                }
            }
            _ => {}
        }
    });
}

/// Overlapping terracotta courses and raised channels. A row spans the
/// whole bay, keeping the vertex count proportional to rows plus columns.
pub(super) fn pantiles(m: &mut Canvas, span: Vec3, eave: Vec3, ridge: Vec3, tint: Tone, key: u64) {
    let rise = ridge - eave;
    let rows = (rise.length() / 0.32).round() as u64;
    let cols = (span.length() / 0.28).round() as i32;
    let step = rise / rows as f32;
    for i in 0..rows {
        let tint = tint * (0.89 + sample(key ^ (i + 771)) * 0.23);
        let p = eave + step * (i as f32 + 0.5);
        m.gradient(
            Stone,
            points(p, span, step),
            [tint * 1.07, tint, tint * 0.51, tint * 0.58],
        );
    }
    let rib = span.normalize() * 0.052;
    for j in 0..cols {
        let p = eave + span * ((j as f32 + 0.5) / cols as f32 - 0.5);
        let crown = p + Vec3::Y * 0.042;
        m.quad(
            Stone,
            [p - rib, crown, crown + rise, p - rib + rise],
            tint * 0.86,
        );
        m.quad(Stone, [crown, p + rib, p + rib + rise, crown + rise], tint);
    }
}
