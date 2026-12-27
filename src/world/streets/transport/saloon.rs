//! Tram 216. A clear line of sight through both driving cabs and a centre
//! aisle. The sill, stale varnish, exposed fasteners and missing boards
//! weather with the same metal and glazing state as the exterior.
use super::*;

/// Four rebated frame members instead of a dark quad across the aperture.
pub(super) fn rim(m: &mut Canvas, p: Vec3, outer: Vec2, inner: Vec2, depth: f32, tint: Tone) {
    let width = (outer - inner) * 0.5;
    for side in [-1., 1.] {
        m.block(
            Metal,
            p + Vec3::X * (side * (outer.x - width.x) * 0.5),
            vec3(width.x, outer.y, depth),
            tint,
        );
        m.block(
            Metal,
            p + Vec3::Y * (side * (outer.y - width.y) * 0.5),
            vec3(inner.x, width.y, depth),
            tint,
        );
    }
}

pub(super) fn doors(m: &mut Canvas, x: f32, c: Tone) {
    let y = 2.11;
    m.block(Metal, vec3(x, 1.073, 0.), vec3(1.115, 0.94, 0.111), c);
    m.block(Metal, vec3(x, 2.740, 0.), vec3(1.115, 0.155, 0.111), c);
    for dx in [-0.247, 0.247] {
        rim(
            m,
            vec3(x + dx, y, 0.),
            vec2(0.494, 1.20),
            vec2(0.405, 1.06),
            0.111,
            c,
        );
        m.block(
            Metal,
            vec3(x + dx * 2.09, y, 0.),
            vec3(0.052, 1.18, 0.107),
            c,
        );
    }
}

struct Timber {
    iron: Tone,
    oak: Tone,
    edge: Tone,
    patina: f32,
}

fn bench(m: &mut Canvas, s: &Timber, seed: u64) {
    let mut rng = Rng(seed);
    let mut rail = |m: &mut Canvas, at: Vec3, size: Vec3| {
        // Keep the seat frames after a slat has fallen away.
        let wear = rng.range(0.50, 1.4);
        if s.patina < wear {
            m.block(Varnish, at, size, s.oak * rng.range(0.83, 1.12));
        }
    };
    for i in 0..7 {
        let y = i as f32;
        rail(
            m,
            vec3(0., 0.45 + y * 0.004, 0.142 - y * 0.057),
            vec3(0.724, 0.033, 0.052),
        );
    }
    for i in 0..9 {
        let y = i as f32;
        rail(
            m,
            vec3(0., 0.523 + y * 0.062, -0.244 - y * 0.0095),
            vec3(0.726, 0.056, 0.034),
        );
    }
    for side in [-1., 1.] {
        let q = Vec3::X * (side * 0.292);
        m.block(Metal, q + Vec3::Y * 0.420, vec3(0.032, 0.043, 0.47), s.iron);
        for z in [-0.187, 0.135] {
            let leg = q + Vec3::Z * z;
            m.rod(Metal, leg, leg + Vec3::Y * 0.41, 0.020, s.iron);
            m.block(Metal, leg, vec3(0.089, 0.035, 0.095), s.iron);
        }
        m.rod(
            Metal,
            q + vec3(0., 0.39, -0.253),
            q + vec3(0., 1.09, -0.357),
            0.016,
            s.iron,
        );
    }
    m.rod(
        Metal,
        vec3(-0.366, 1.083, -0.338),
        vec3(0.366, 1.083, -0.338),
        0.026,
        s.edge,
    );
}

fn desk(m: &mut Canvas, s: &Timber) {
    // Folding driver stool and brass controller drum, facing the end glass.
    let p = vec3(-0.48, 1.711, -0.095);
    m.block(
        Varnish,
        p + vec3(0., -0.062, 0.),
        vec3(1.24, 0.073, 0.437),
        s.oak,
    );
    let c = p - Vec3::X * 0.18;
    m.tube(
        Metal,
        c - Vec3::Y * 0.12,
        c + Vec3::Y * 0.14,
        0.126,
        0.104,
        20,
        s.iron,
    );
    m.tube(
        Metal,
        c + Vec3::Y * 0.119,
        c + Vec3::Y * 0.153,
        0.12,
        0.12,
        20,
        s.edge,
    );
    let knob = c + vec3(0.192, 0.167, -0.1);
    m.rod(Metal, c + Vec3::Y * 0.145, knob, 0.021, s.edge);
    m.tube(
        Varnish,
        knob,
        knob + Vec3::Y * 0.086,
        0.022,
        0.029,
        9,
        s.oak,
    );
    for i in 0..8 {
        let t = 0.34 * i as f32;
        let a = vec3(t.cos(), 0., t.sin()) * 0.091;
        m.rod(
            Metal,
            c + a + Vec3::Y * 0.149,
            c + a + Vec3::Y * 0.158,
            0.008,
            s.iron,
        );
    }
    for n in [0., 1.] {
        let h = p + vec3(0.170 + n * 0.208, 0.049, -0.02);
        let axis = vec3(0., 0.67, -0.74);
        m.tube(Metal, h - axis * 0.081, h, 0.093, 0.095, 18, s.iron);
        m.tube(Glass, h, h + axis * 0.01, 0.081, 0.081, 18, ink(0xe0d5b6));
        m.rod(
            Metal,
            h + axis * 0.012,
            h + axis * 0.013 + vec3(0.043, 0.028, 0.023),
            0.004,
            s.iron,
        );
    }
    let a = vec3(-0.51, 0.891, -0.613);
    m.tube(Metal, a, a + Vec3::Y * 0.554, 0.062, 0.036, 10, s.iron);
    m.tube(
        Varnish,
        a + Vec3::Y * 0.54,
        a + Vec3::Y * 0.583,
        0.178,
        0.195,
        16,
        s.oak,
    );
    m.rod(
        Metal,
        vec3(-1.128, 1.2, -0.906),
        vec3(-0.079, 1.2, -0.906),
        0.018,
        s.edge,
    );
    m.rod(
        Metal,
        vec3(-0.09, 0.883, -0.906),
        vec3(-0.09, 2.806, -0.906),
        0.018,
        s.edge,
    );
}

fn loop_handle(m: &mut Canvas, p: Vec3, c: Tone, grip: Tone, lean: f32) {
    let a = p + vec3(-0.050, -0.151, lean);
    let b = p + vec3(0.050, -0.151, lean);
    m.rod(Varnish, p, a, 0.009, c);
    m.rod(Varnish, p, b, 0.009, c);
    m.rod(Metal, a, b, 0.013, grip);
}

pub(super) fn fit(
    m: &mut Canvas,
    age: f32,
    growth: f32,
    weather: f32,
    trim: Tone,
    cream: Tone,
    dark: Tone,
) {
    let patina = (age * 0.71 + weather * 0.47 + 0.2 * growth).min(1.);
    let s = Timber {
        iron: ink(0x203b3b).lerp(ink(0x6e402a), age),
        oak: ink(0xc88e55).lerp(ink(0x514942), patina),
        edge: ink(0xe5b564).lerp(trim * 0.73, age),
        patina,
    };
    let mut rng = Rng(22167);
    // Internal roof, beading, floorboards, side panels.
    m.block(
        Metal,
        vec3(0., 2.906, 0.),
        vec3(2.419, 0.096, 11.19),
        cream * 0.83,
    );
    for i in -8..=8 {
        let x = i as f32 * 0.141;
        m.block(
            Varnish,
            vec3(x, 0.871, 0.),
            vec3(0.137, 0.036, 11.25),
            s.oak * rng.range(0.54, 0.76),
        );
    }
    for side in [-1., 1.] {
        m.block(
            Metal,
            vec3(1.218 * side, 1.30, 0.),
            vec3(0.049, 0.842, 10.59),
            s.iron,
        );
        m.block(
            Varnish,
            vec3(1.185 * side, 1.712, 0.),
            vec3(0.11, 0.032, 10.59),
            s.oak,
        );
        m.block(
            Varnish,
            vec3(1.188 * side, 2.803, 0.),
            vec3(0.105, 0.106, 10.59),
            s.oak,
        );
        m.block(
            Metal,
            vec3(0., 1.26, side * 5.57),
            vec3(2.39, 0.84, 0.106),
            s.iron,
        );
        m.facing(Vec3::Z * 5.412 * side, Vec3::Z * side, |m| desk(m, &s));
        for z in [-5.44, 5.44] {
            let a = vec3(1.084 * side, 1.691, z);
            m.rod(Metal, a, a + Vec3::Y * 1.187, 0.083, cream * 0.92);
            m.block(
                Metal,
                vec3(1.089 * side, 2.26, z),
                vec3(0.17, 1.18, 0.29),
                s.iron,
            );
        }
        for i in -3i32..=3 {
            let z = i as f32 * 0.875;
            let dir = if i < 0 { -1. } else { 1. };
            m.facing(vec3(0.806 * side, 0.889, z), Vec3::Z * dir, |m| {
                bench(m, &s, 20103 + ((i + 3) as u64) * 139 + u64::from(side > 0.))
            });
        }
        // The longitudinal rails are supported at three seat backs.
        let at = vec3(0.391 * side, 2.632, 0.);
        m.rod(Metal, at - Vec3::Z * 4.6, at + Vec3::Z * 4.6, 0.019, s.edge);
        for i in -4..=4 {
            let q = at + Vec3::Z * (i as f32 * 1.08);
            m.rod(Metal, q, q + Vec3::Y * 0.242, 0.016, s.iron);
            if i % 2 == 0 {
                m.rod(Metal, q, q - Vec3::Y * 1.748, 0.019, s.edge);
                m.tube(
                    Metal,
                    q - Vec3::Y * 1.75,
                    q - Vec3::Y * 1.632,
                    0.047,
                    0.029,
                    8,
                    dark,
                );
            }
            if rng.range(0.16, 1.31) > patina {
                loop_handle(
                    m,
                    q + Vec3::Z * 0.262,
                    s.oak,
                    cream,
                    rng.range(-0.086, 0.049),
                );
            }
        }
    }
    for z in -4..=4 {
        let top = vec3(0., 2.833, z as f32 * 1.08);
        m.block(Metal, top, vec3(2.31, 0.041, 0.053), cream * 0.65);
        let centre = top - Vec3::Y * 0.035;
        m.tube(Metal, centre, top, 0.181, 0.163, 18, s.edge);
        m.tube(
            Glass,
            centre - Vec3::Y * 0.08,
            centre,
            0.114,
            0.149,
            18,
            cream,
        );
    }
    // Travel litter in the aisle and blown leaves through missing panes.
    for k in 0..(4. + growth * 84.) as usize {
        let p = vec3(
            rng.range(-0.608, 0.6),
            0.891 + rng.range(0., 0.009),
            rng.range(-4.9, 4.84),
        );
        if k < 4 {
            m.local(p, Quat::from_rotation_y(rng.range(-3., 3.)), |m| {
                m.block(Stone, Vec3::ZERO, vec3(0.054, 0.001, 0.086), ink(0xe2ceae));
                m.block(
                    Metal,
                    Vec3::Y * 0.001,
                    vec3(0.043, 0.001, 0.012),
                    ink(0x965038),
                );
            });
        } else {
            tuft(m, p, rng.range(0.042, 0.116), &mut rng, 2);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::mesh::VertexAttributeValues;
    /// Count all intersections along the aisle. A window laid over a dark
    /// quad (or a leftover full-width body panel) fails this test.
    fn aisle(wear: f32) -> (usize, usize) {
        let mut m = Canvas::default();
        super::super::tram(&mut m, 0., 0., true, wear);
        let mut transparent = 0;
        let mut solid = 0;
        let ray = vec3(0.054, 2.04, 0.);
        for (kind, mesh) in m.bake() {
            if kind == Shade {
                continue;
            }
            let Some(VertexAttributeValues::Float32x3(points)) =
                mesh.attribute(Mesh::ATTRIBUTE_POSITION)
            else {
                panic!()
            };
            let ids = mesh.indices().unwrap().iter().collect::<Vec<_>>();
            for tri in ids.as_chunks::<3>().0 {
                let [a, b, c] = tri.map(|i| Vec3::from_array(points[i]));
                let edge = (b - a).cross(c - a);
                if edge.z.abs() < 1e-7 {
                    continue;
                }
                let p = ray + Vec3::Z * (edge.dot(a - ray) / edge.z);
                if [(a, b), (b, c), (c, a)]
                    .iter()
                    .all(|&(a, b)| (b - a).cross(p - a).dot(edge) > 0.)
                {
                    if kind == Pane {
                        transparent += 1;
                    } else {
                        solid += 1;
                    }
                }
            }
        }
        (transparent, solid)
    }

    #[test]
    fn glass_breaks_without_revealing_a_solid_backing() {
        assert_eq!(aisle(0.), (2, 0));
        assert_eq!(aisle(1.5), (0, 0));
    }
}
