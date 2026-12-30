//! The paired sideboards are deeper than the sign writing and the
//! transom. Local +Z faces the pavement. All dimensions are in metres.
use super::*;

pub(super) const FLOOR: f32 = 0.057;

/// Visual freshness only. Use warm days since the last delivery.
/// Reconstruct just
/// the first few weeks, quantised to the same interval as block geometry.
pub(super) fn spoilage(s: Scene) -> f32 {
    use district::{DAY, STEP};
    let chunks = s.state.seconds / STEP;
    let mut age = 0.;
    for d in 0..(chunks * (STEP / DAY)).min(90) {
        let temp = s.state.climate.weather(s.map.seed, d * DAY).temp_c;
        age += (temp / 24.).clamp(0.25, 1.6) / 20.;
        if age >= 1. {
            return 1.;
        }
    }
    age
}

/// One street has the pastry counter, the other still carries loaves.
pub(super) fn pastries(m: &mut Canvas, w: &Wall, base: Vec3) -> bool {
    if (m.at(Vec3::Z) - m.at(Vec3::ZERO)).x < 0.99 {
        return false;
    }
    let worn = w.b.rot;
    let age = spoilage(w.s);
    let bone = ink(0xfff4ce).lerp(ink(0x8f795d), worn);
    let stripe = w.front.paint;
    let brass = ink(0xcb9540).lerp(ink(0x544939), w.b.corrosion);
    let timber = ink(0xb37638).lerp(ink(0x3d2b20), worn);
    // Glazed stoneware on a footed stand. Keep the display out of the
    // centre mullion, which still casts a shadow on the cloth.
    let stand = base + vec3(-0.41, 0.019, 0.012);
    m.local(stand, Quat::IDENTITY, |m| {
        let mut last = (0., 0.14);
        for (j, (h, r)) in [
            (0.025, 0.145),
            (0.046, 0.077),
            (0.082, 0.044),
            (0.127, 0.043),
            (0.166, 0.153),
            (0.173, 0.19),
            (0.181, 0.19),
            (0.19, 0.195),
        ]
        .into_iter()
        .enumerate()
        {
            let c = match j {
                1 | 6 => stripe,
                3 => brass,
                _ => bone,
            };
            m.tube(Sign, Vec3::Y * last.0, Vec3::Y * h, last.1, r, 18, c);
            last = (h, r);
        }
        m.shade(Vec3::Y * 0.001, 0.41, 0.4, 0.61);
        if age < 0.82 {
            let p = Vec3::Y * 0.19;
            m.fitting(
                Fitting::Cake,
                p,
                sample(w.key) * TAU,
                vec3(1.3, 1.4 - age, 1.3),
                1.35 - age,
            );
            m.shade(p + Vec3::Y * 0.001, 0.36, 0.36, 0.55);
        }
    });
    let board = base + vec3(0.35, 0.033, 0.);
    m.block(Stone, board, vec3(0.774, 0.028, 0.46), timber);
    m.ground(Sign, board + Vec3::Y * 0.015, 0.714, 0.426, bone * 0.85);
    for side in [-1., 1.] {
        let a = board + Vec3::X * side * 0.37;
        m.rod(
            Metal,
            a - Vec3::Z * 0.1,
            a + vec3(0., 0.06, -0.08),
            0.009,
            brass,
        );
        m.rod(
            Metal,
            a + Vec3::Z * 0.1,
            a + vec3(0., 0.06, 0.08),
            0.009,
            brass,
        );
        m.rod(
            Metal,
            a + vec3(0., 0.06, -0.08),
            a + vec3(0., 0.06, 0.08),
            0.009,
            brass,
        );
    }
    for j in 0..9 {
        let k = w.key ^ (j + 511);
        if age > 0.48 + 0.48 * sample(k) {
            continue;
        }
        let pt = board
            + vec3(
                (j % 3) as f32 * 0.232 - 0.232,
                0.016,
                (j / 3) as f32 * 0.132 - 0.132,
            );
        let size = 1.01 + 0.1 * sample(k ^ 51);
        m.fitting(
            Fitting::Croissant,
            pt,
            (sample(k ^ 73) - 0.5) * 0.38,
            vec3(size, 1.16 - age * 0.74, size),
            (1.48 - age) * (1. - 0.12 * sample(k ^ 44)),
        );
        m.shade(pt, 0.265, 0.132, 0.63);
    }
    true
}

/// The glTF's shelves sit 281 mm apart. Place the goods on their top
/// faces, with a few empty spots and progressively fewer intact objects.
pub(super) fn pantry(m: &mut Canvas, w: &Wall, x: f32) {
    let wood = ink(0x814629).lerp(ink(0x534733), w.b.rot);
    let bindings = [0x9e4737, 0x315e62, 0xab7b36, 0x324535, 0xe2c6a1, 0x73443b];
    let books = matches!(w.front.store, "BOOKS" | "POST" | "RECORDS");
    let boards = [0.379, 0.661, 0.942, 1.224, 1.505, 1.787];
    for side in [-1., 1.] {
        let p = vec3(x + side * 0.537, FLOOR, -1.85);
        m.fitting(
            Fitting::Cabinet,
            p,
            0.,
            vec3(1.03, 1., 1.37),
            1.06 - 0.65 * w.b.rot,
        );
        m.front(Stone, p + vec3(0., 1.03, -0.01), 1., 2., wood * 0.55);
        let mut rng = Rng(hash(
            w.key ^ (side < 0.) as u64 ^ if x < 0. { 4 } else { 8 },
        ));
        for (j, height) in boards.into_iter().enumerate() {
            if j < 2 && (w.front.store == "BAKERY" || books) {
                continue;
            }
            let shelf = p + vec3(0., height + 0.002, 0.2);
            let row = rng.0;
            let count = if books { 9 } else { 5 };
            for k in 0..count {
                let dim = rng.range(0.138, 0.23);
                let tone = rgb(&bindings, if books { rng.0 } else { row });
                let paint = tone.lerp(wood, 0.57 * w.b.rot);
                if rng.f() < 0.14 + 0.88 * w.b.rot {
                    continue;
                }
                let foot = shelf + vec3(((k as f32 + 0.5) / count as f32 - 0.5) * 0.86, 0., 0.);
                if books {
                    m.block(
                        Stone,
                        foot + Vec3::Y * dim * 0.5,
                        vec3(0.082, dim, 0.215),
                        paint,
                    );
                    m.front(
                        Sign,
                        foot + vec3(0., dim * 0.73, 0.109),
                        0.06,
                        0.023,
                        ink(0xe3ba6a),
                    );
                } else {
                    let cap = foot + Vec3::Y * dim;
                    m.tube(Sign, foot, cap, 0.064, 0.063, 8, paint);
                    m.tube(
                        Metal,
                        cap,
                        cap + Vec3::Y * 0.022,
                        0.066,
                        0.066,
                        8,
                        ink(0xd8a756),
                    );
                    m.front(
                        Sign,
                        foot + vec3(0., dim * 0.56, 0.065),
                        0.077,
                        0.062,
                        ink(0xedd9aa),
                    );
                }
            }
        }
    }
}

/// A pair of bentwood stools and two cups, left at different angles.
pub(super) fn tea_table(m: &mut Canvas, w: &Wall, x: f32) {
    let age = w.b.rot;
    let enamel = ink(0xf9ece1).lerp(ink(0x79644b), age);
    let steel = w.front.iron;
    let wood = ink(0xb05e2b).lerp(ink(0x5e452d), age);
    let p = vec3(x, FLOOR, -0.97);
    m.fitting(
        Fitting::Table,
        p,
        0.,
        vec3(0.78, 1.36, 1.),
        1.23 - 0.71 * age,
    );
    m.shade(p + Vec3::Y * 0.002, 1.84, 1., 0.55);
    for d in [-1., 1.] {
        let toe = p + vec3(d * 0.84, 0., 0.21 + d * 0.13);
        let seat = toe + Vec3::Y * 0.46;
        if age < 0.66 {
            m.tube(Stone, seat - Vec3::Y * 0.04, seat, 0.165, 0.185, 14, wood);
            for k in 0..4 {
                let (s, c) = (k as f32 * FRAC_PI_2 + 0.38).sin_cos();
                let dir = vec3(s, 0., c);
                m.rod(Metal, toe + dir * 0.163, seat + dir * 0.116, 0.018, steel);
            }
        }
        let foot = p + vec3(d * 0.41, 0.54885 * 1.36, d * 0.098);
        let lip = foot + Vec3::Y * 0.094;
        m.tube(Sign, foot, foot + Vec3::Y * 0.009, 0.062, 0.086, 14, enamel);
        m.tube(Sign, foot + Vec3::Y * 0.009, lip, 0.034, 0.053, 14, enamel);
        m.tube(
            Sign,
            lip,
            lip + Vec3::Y * 0.001,
            0.046,
            0.046,
            14,
            ink(0x392a21),
        );
        let grip = lip + vec3(d * 0.075, -0.029, 0.);
        for y in [0.019, 0.081] {
            m.rod(Sign, grip, foot + vec3(d * 0.04, y, 0.), 0.009, enamel);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Detail;
    use district::{DEFAULT_SEED, District, Snapshot};
    #[test]
    fn bakery_spoilage_respects_the_mesh_tick_and_rewind() {
        let map = District::new(DEFAULT_SEED);
        let mut state = Snapshot::fresh(&map);
        let age = |state: &Snapshot| {
            spoilage(Scene {
                map: &map,
                state,
                block: 9,
                detail: Detail::Near,
            })
        };
        assert_eq!(age(&state), 0.);
        state.seconds = district::STEP;
        let first = age(&state);
        assert!((0.01..0.5).contains(&first));
        state.seconds = 2 * district::STEP - 1;
        assert_eq!(age(&state), first);
        state.seconds = district::LIMIT;
        assert_eq!(age(&state), 1.);
        state.seconds = district::STEP;
        assert_eq!(age(&state), first);
    }
}
