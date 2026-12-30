//! The old lime wash has a tide mark and a definite top and bottom.
//! Use the full scan on exposed ground-floor walls and only its foot under
//! the first row of windows. Keep this local datum through detail changes.
use super::*;

const SCAN_M: f32 = 2.7;

fn waterline(m: &mut Canvas, wall: &Wall, z: f32, h: f32) -> f32 {
    let p = points(vec3(0., h * 0.5, z), Vec3::X * wall.w, Vec3::Y * h);
    let along = (m.at(Vec3::X) - m.at(Vec3::ZERO)).normalize();
    // Lock the courses across adjacent bays, including on rotated walls.
    // Leave a margin at the top and bottom to prevent vertical wrap in mips.
    let uv = p.map(|v| Vec2::new(along.dot(m.at(v)) / SCAN_M, 0.98 - v.y / SCAN_M));
    let top = ink(0xfff4dd).lerp(wall.front.shell, 0.17);
    let foot = top.lerp(ink(0x524737), 0.27 + wall.b.damp * 0.51);
    m.square(Spall, p, [Vec3::Z; 4], uv, [foot, foot, top, top]);
    h
}

pub(super) fn plinth(m: &mut Canvas, wall: &Wall) -> f32 {
    // The lowest sill is 0.64 m above the curb, with a 13 cm apron.
    waterline(m, wall, 0., 0.48)
}

pub(super) fn exposed_base(m: &mut Canvas, wall: &Wall, z: f32) -> f32 {
    waterline(m, wall, z, SCAN_M * 0.96)
}

pub(super) fn piers(m: &mut Canvas, wall: &Wall, base: f32, top: f32) {
    if top <= base {
        return;
    }
    let trim = wall.front.trim;
    let cinema = wall.l.style == Style::Cinema;
    for side in [-1., 1.] {
        let x = side * (wall.w * 0.5 - 0.19);
        m.ledge(
            if cinema { Render } else { Ashlar },
            vec3(x, (top + base) * 0.5, 0.066),
            vec3(0.31, top - base, 0.202),
            trim,
        );
        if !wall.s.near() {
            continue;
        }
        // Stone capitals catch the raking light. Keep the outside shoulder
        // flush with the end of the bay and leave room for the downpipe.
        for level in (base / F) as u8..wall.b.levels {
            let y = (level + 1) as f32 * F;
            let k = wall.key ^ (level as u64 + if side > 0. { 294 } else { 571 });
            let stone = trim * (0.82 + sample(k) * 0.26);
            let p = vec3(x - 0.029 * side, y - 0.19, 0.093);
            m.ledge(Stone, p, vec3(0.42, 0.16, 0.218), stone);
            m.ledge(
                Stone,
                p - vec3(0., 0.117, 0.),
                vec3(0.36, 0.058, 0.191),
                stone * 0.74,
            );
            if cinema {
                // Inset channels echo the gilded fins on the front elevation.
                for dx in [-0.066, 0.066] {
                    let p = vec3(x + dx, y - 1.83, 0.171);
                    m.front(Stone, p, 0.036, F - 0.62, stone * 0.38);
                    m.front(Stone, p + Vec3::X * 0.027, 0.014, F - 0.62, stone * 1.34);
                }
            }
        }
    }
}

/// Segmental hoods over piano nobile windows. The centre voussoir
/// projects further than the flanking stones. Local mortar loss opens the
/// joints before individual pieces of the hood fall.
pub(super) fn pediment(m: &mut Canvas, wall: &Wall, head: Vec3, width: f32, key: u64) {
    let level = (head.y / F) as usize;
    let deck = wall.b.weathering.decks[level];
    let damage = (0.49 * wall.b.weathering.mortar + 0.31 * wall.b.spall + 0.2 * deck.joint).min(1.);
    let trim = wall.front.trim.lerp(ink(0x9a7755), deck.damp * 0.4);
    let edge = |t: f32, lift: f32| {
        let x = t * (width * 0.5 + 0.17 + 0.075 * lift);
        let y = 0.164 + 0.164 * (1. - t * t) + 0.12 * lift;
        head + vec3(x, y, 0.)
    };
    for j in 0..9 {
        let id = hash(key ^ (1248 + j));
        if damage > 0.34 + 0.59 * sample(id) {
            continue;
        }
        let t = (j as f32 - 4.) / 4.5;
        let half = 0.109 - damage * 0.015;
        let reach = if j == 4 { 0.274 } else { 0.209 };
        let front = Vec3::Z * (reach - 0.07 * sample(id ^ 238) * damage);
        let a = edge(t - half, 0.);
        let b = edge(t + half, 0.);
        let c = edge(t + half, 1.);
        let d = edge(t - half, 1.);
        let col = trim * (0.78 + 0.29 * sample(id ^ 643));
        m.gradient(
            Stone,
            [a + front, b + front, c + front, d + front],
            [col * 0.68, col * 0.74, col, col],
        );
        m.quad(Stone, [a, b, b + front, a + front], col * 0.71);
        m.quad(Stone, [d + front, c + front, c, d], col);
        if damage > 0.18 || j == 0 || j == 4 || j == 8 {
            m.quad(Stone, [a, a + front, d + front, d], col * 0.82);
            m.quad(Stone, [b + front, b, c, c + front], col * 0.73);
        }
    }
}

/// Carved brackets carry the projecting slabs. Their broken noses expose
/// more of the shaded soffit as the masonry flakes away.
pub(super) fn corbels(m: &mut Canvas, wall: &Wall, x: f32, y: f32, span: f32, key: u64) {
    for side in [-1., 1.] {
        let chip = wall.b.spall * sample(key ^ if side > 0. { 18 } else { 74 });
        let stone = wall.front.trim * (0.74 - chip * 0.28);
        let seat = vec3(x + side * span * 0.34, y - 0.074, 0.);
        let dx = Vec3::X * 0.108;
        let mut a = seat + vec3(0., -0.414, 0.178);
        m.rect(
            Stone,
            a - Vec3::Z * 0.089,
            dx * 2.,
            Vec3::Z * 0.178,
            stone * 0.56,
        );
        for (rise, reach) in [(-0.294, 0.244), (-0.146, 0.602), (0., 0.716)] {
            let b = seat + vec3(0., rise, reach * (1. - 0.56 * chip));
            let root = vec3(b.x, b.y, 0.);
            let low = vec3(a.x, a.y, 0.);
            m.gradient(
                Stone,
                [a - dx, a + dx, b + dx, b - dx],
                [stone * 0.72, stone * 0.72, stone, stone],
            );
            m.quad(Stone, [low + dx, root + dx, b + dx, a + dx], stone);
            m.quad(Stone, [low - dx, a - dx, b - dx, root - dx], stone);
            a = b;
        }
    }
}

/// Remaining headers follow the four unequal heights of the support.
/// Individual faces shrink and vanish with the failed bay's mineral loss.
pub(super) fn crest(m: &mut Canvas, head: [Vec3; 4], key: u64, tint: Tone, wear: f32) {
    let interpolate = |x: f32, d: f32| {
        // Match the two underlying triangles at the diagonal.
        if x >= d {
            head[0] * (1. - x) + head[1] * (x - d) + head[2] * d
        } else {
            head[0] * (1. - d) + head[3] * (d - x) + head[2] * x
        }
    };
    let n = ((head[1].x - head[0].x) / 0.213).round().clamp(2., 8.) as u64;
    for j in 0..n {
        let mut rng = Rng(hash(key ^ (518 + j)));
        if wear > rng.range(0.02, 0.53) {
            continue;
        }
        let a = (j as f32 + 0.029) / n as f32;
        let b = (j as f32 + 0.966) / n as f32;
        let z = rng.range(0.51, 0.98);
        let base = [
            interpolate(a, 0.04),
            interpolate(b, 0.04),
            interpolate(b, z),
            interpolate(a, z),
        ];
        let mut upper = base;
        let high = rng.range(0.059, 0.136) * (1. - wear);
        for p in &mut upper {
            p.y += high * rng.range(0.54, 1.);
            p.x += rng.range(-0.008, 0.008);
        }
        let clay = ink(0xb26841).lerp(tint, 0.36 + wear) * rng.range(0.65, 1.);
        for i in 0..4 {
            let next = (i + 1) % 4;
            m.gradient(
                Stone,
                [base[i], base[next], upper[next], upper[i]],
                [clay * 0.47, clay * 0.54, clay, clay],
            );
        }
        m.quad(Stone, upper, clay.lerp(tint, 0.57));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Detail;
    use bevy::mesh::VertexAttributeValues;
    use district::{DEFAULT_SEED, District, Snapshot};

    #[test]
    fn lost_neighbour_exposes_one_waterline_below_the_first_floor() {
        let map = District::new(DEFAULT_SEED);
        let state = Snapshot::fresh(&map);
        let l = &map.lots[0];
        let b = state.buildings[0][0];
        let front = Front::new(l, b);
        for detail in [Detail::Near, Detail::Middle, Detail::Far] {
            let wall = Wall {
                s: Scene {
                    map: &map,
                    state: &state,
                    block: l.block,
                    detail,
                },
                l,
                b,
                front: &front,
                w: l.w,
                key: l.key,
            };
            let base = |other| {
                let mut m = Canvas::default();
                wall.party(&mut m, other);
                m.bake().into_iter().find(|(f, _)| *f == Spall)
            };
            assert!(base(1).is_none());
            let (_, mesh) = base(0).unwrap();
            let Some(VertexAttributeValues::Float32x3(points)) =
                mesh.attribute(Mesh::ATTRIBUTE_POSITION)
            else {
                panic!("missing positions");
            };
            let Some(VertexAttributeValues::Float32x2(uv)) = mesh.attribute(Mesh::ATTRIBUTE_UV_0)
            else {
                panic!("missing texture coordinates");
            };
            assert_eq!(points.len(), 4);
            assert!(points.iter().all(|p| (0.0..F).contains(&p[1])));
            assert!(uv.iter().all(|p| (0.0..1.).contains(&p[1])));
            assert!(uv[0][1] > uv[3][1]);
            assert!(((uv[1][0] - uv[0][0]) * SCAN_M - l.w).abs() < 0.0001);
        }
    }
}
