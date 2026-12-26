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
