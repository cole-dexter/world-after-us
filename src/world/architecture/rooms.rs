//! Short interior sightlines. All openings terminate inside their parent bay,
//! so the two street fronts and two potential fractures stay independent.
use super::interiors::FLOOR;
use super::*;

/// An inset service lobby behind the shop. The 3.12 m depth and 0.71 m
/// half-width leave 17 cm between two perpendicular lobbies in an 8 m bay.
pub(super) fn passage(m: &mut Canvas, wall: &Wall) {
    let f = wall.front;
    let b = wall.b;
    let plaster = ink(0xc3ac86).lerp(ink(0x786858), b.damp) * 0.61;
    let oak = ink(0x865435).lerp(ink(0x4f4939), b.rot);
    let span = wall.w * 0.5 - 0.71;
    for side in [-1., 1.] {
        let center = vec3(side * (0.71 + span * 0.5), 1.3, -1.88);
        m.gradient(
            Render,
            points(center, Vec3::X * span, Vec3::Y * 2.6),
            [plaster * 0.36, plaster * 0.43, plaster, plaster * 0.85],
        );
        let jamb = vec3(0.71 * side, 1.25, -1.88);
        m.rect(
            Render,
            jamb - Vec3::Z * 0.62,
            Vec3::Z * side * 1.24,
            Vec3::Y * 2.5,
            plaster * 0.54,
        );
        m.ledge(Varnish, jamb, vec3(0.102, 2.5, 0.165), oak);
        for y in [0.17, 0.9] {
            m.block(
                Varnish,
                vec3(0.69 * side, y, -2.5),
                vec3(0.062, 0.092, 1.24),
                oak,
            );
        }
    }
    m.front(Render, vec3(0., 1.25, -3.12), 1.42, 2.5, plaster * 0.38);
    m.ground(Varnish, vec3(0., FLOOR, -2.45), 1.42, 1.34, oak * 0.77);
    m.rect(
        Render,
        vec3(0., 2.49, -2.525),
        Vec3::X * 1.42,
        Vec3::Z * 1.19,
        plaster * 0.46,
    );
    m.ledge(Varnish, vec3(0., 2.39, -1.88), vec3(1.54, 0.22, 0.18), oak);
    // Anchor the back of each fitting to the same wall plane. A shared
    // centre would drive the deeper counter through the wall.
    let rear = -3.12;
    let hatch = vec3(0., 1.61, rear + 0.035);
    m.front(Glass, hatch, 1.02, 0.97, ink(0x536061));
    for x in [-0.51, 0., 0.51] {
        m.ledge(
            Varnish,
            hatch + Vec3::X * x,
            vec3(0.064, 1., 0.07),
            f.trim * 0.78,
        );
    }
    for y in [-0.49, 0.09, 0.49] {
        m.ledge(
            Varnish,
            vec3(0., hatch.y + y, rear + 0.093 * 0.5),
            vec3(1.14, 0.064, 0.093),
            f.trim * 0.62,
        );
    }
    if b.rot < 0.47 + 0.33 * sample(wall.key ^ 2304) {
        m.ledge(
            Varnish,
            vec3(0., hatch.y - 0.58, rear + 0.48 * 0.5),
            vec3(1.24, 0.105, 0.48),
            oak * 1.44,
        );
        for side in [-1., 1.] {
            m.block(
                Varnish,
                vec3(0.44 * side, 0.52, -2.91),
                vec3(0.087, 1., 0.084),
                oak,
            );
        }
        let runner = vec3(0., FLOOR + 0.008, -1.34);
        m.ground(Render, runner, 1.19, 1.58, f.paint);
        for z in [-0.69, 0.69] {
            m.ground(
                Render,
                runner + vec3(0., 0.004, z),
                1.16,
                0.042,
                f.trim * 0.71,
            );
        }
    }
}

/// The silhouette inside a shattered aperture survives the loss of the glass.
/// Chair rails, wainscot and hanging mirrors disappear with the room joinery.
pub(super) fn back_wall(m: &mut Canvas, wall: &Wall, p: Vec3, width: f32, key: u64) {
    let b = wall.b;
    let side = if sample(key ^ 341) > 0.5 { 1. } else { -1. };
    let span = width.min(1.7);
    let timber = ink(0x915c39).lerp(ink(0x493a2c), b.rot);
    let cream = ink(0xe5cda2).lerp(ink(0x836b59), b.damp);
    let picture = p + vec3(span * side * 0.18, 0.11, 0.012);
    let w = span * (0.28 + sample(key ^ 9) * 0.18);
    m.front(Render, picture, w, 0.74, cream * 0.68);
    if b.rot < 0.43 + sample(key ^ 603) * 0.32 {
        let skew = 0.3 * b.rot * side;
        m.local(
            picture + Vec3::Z * 0.038,
            Quat::from_rotation_z(skew),
            |m| {
                m.ledge(Varnish, Vec3::ZERO, vec3(w, 0.74, 0.061), timber);
                m.front(Glass, Vec3::Z * 0.034, w - 0.092, 0.64, ink(0x665e55));
            },
        );
    }
    if b.rot < 0.69 + 0.19 * sample(key ^ 438) {
        let rail = p + vec3(0., -0.51, 0.026);
        m.front(
            Varnish,
            rail - Vec3::Y * 0.38,
            width + 0.41,
            0.76,
            timber * 0.63,
        );
        m.ledge(
            Varnish,
            rail,
            vec3(width + 0.42, 0.077, 0.085),
            timber * 1.33,
        );
        for j in -2..=2 {
            m.front(
                Varnish,
                rail + vec3(width * j as f32 * 0.21, -0.39, 0.014),
                0.058,
                0.73,
                timber,
            );
        }
    }
}

/// Opening in the *centre* third of a newly exposed cross-section. The
/// outer thirds stay blind, to leave room for perpendicular window recesses.
pub(super) fn stair(m: &mut Canvas, wall: &Wall, door: Vec3, tint: Tone, key: u64) {
    let half = wall.w / 6.;
    let foot = door - vec3(0., 1.09, 0.04);
    let finish = tint.lerp(ink(0x857161), wall.b.damp);
    let lintel = foot + vec3(-door.x, 2.75, 0.);
    m.front(Render, lintel, 2. * half, 1.16, finish * 0.77);
    let depth = 1.20;
    for side in [-1., 1.] {
        let jamb = foot + vec3(side * 0.565, 1.09, 0.);
        let outer = vec3(half * side, jamb.y, jamb.z);
        m.front(
            Render,
            (jamb + outer) * 0.5,
            (jamb.x - outer.x).abs(),
            2.18,
            finish,
        );
        let near = jamb - Vec3::Y * 1.09;
        let far = near - Vec3::Z * depth;
        let face = [near, far, far + Vec3::Y * 2.97, near + Vec3::Y * 2.18];
        let vertices = if side < 0. {
            face
        } else {
            [face[1], face[0], face[3], face[2]]
        };
        m.gradient(
            Render,
            vertices,
            [finish * 0.43, finish * 0.51, finish * 0.73, finish * 0.59],
        );
    }
    m.rect(
        Stone,
        foot + vec3(0., 2.575, -depth * 0.5),
        Vec3::X * 1.13,
        vec3(0., -0.79, depth),
        finish * 0.31,
    );
    let rear = foot + vec3(0., 1.485, -depth);
    m.front(Brick, rear, 1.13, 2.97, finish * 0.39);
    let stone = wall.front.trim.lerp(ink(0x685038), wall.b.spall);
    for j in 0..5 {
        let rise = 0.157 * (j + 1) as f32;
        let step = foot + vec3(0., rise * 0.5, -(j as f32 + 0.5) * depth / 5.);
        m.block(
            Stone,
            step,
            vec3(1.13, rise, depth / 5.),
            stone * (0.91 - 0.12 * j as f32),
        );
    }
    if wall.b.corrosion < 0.57 + 0.33 * sample(key ^ 78) {
        let rail = foot + vec3(0.48, 0.98, 0.);
        // Leave a hand clearance before the back wall.
        let top = rail + vec3(0., 0.79, -depth) * ((depth - 0.08) / depth);
        m.rod(Metal, rail, top, 0.043, wall.front.iron);
        for t in [0.12, 0.88] {
            let bracket = rail.lerp(top, t);
            m.rod(
                Metal,
                bracket,
                bracket + Vec3::X * 0.09,
                0.029,
                wall.front.iron,
            );
        }
    }
}

/// Fixtures left in the cutaway. Persist the pipe riser after the brackets
/// and timber trim are gone. The wall lining recedes with slab/joint damage.
pub(super) fn remnants(m: &mut Canvas, wall: &Wall, base: Vec3, level: usize, key: u64) {
    let b = wall.b;
    let deck = b.weathering.decks[level];
    let wood = ink(0x895e3d).lerp(ink(0x4a3830), b.rot);
    let extent = wall.w / 3. - 0.26;
    let corner = base + vec3(-extent * 0.5 + 0.096, 0., 0.161);
    let hinge_loss = b.corrosion.max(b.weathering.connection);
    let rust = wall.front.iron.lerp(ink(0x924c28), deck.damp);
    if hinge_loss < 0.69 + sample(key ^ 57) * 0.29 {
        let head = corner + Vec3::Y * F;
        m.rod(Metal, corner, head, 0.046, rust);
        for dy in [0.46, 2.71] {
            let p = corner + Vec3::Y * dy;
            m.tube(Oxide, p, p + Vec3::Y * 0.119, 0.068, 0.068, 6, rust);
            m.ledge(Metal, p - Vec3::Z * 0.078, vec3(0.12, 0.072, 0.16), rust);
        }
        if key.is_multiple_of(5) {
            let elbow = corner + Vec3::Y * 0.61;
            m.rod(Metal, elbow, elbow + Vec3::X * 0.65, 0.032, rust);
        }
    }
    let trim = wall.front.trim.lerp(ink(0x796a56), deck.damp);
    let rail = base + vec3(0., 2.51, 0.083);
    if deck.joint < 0.4 + sample(key ^ 103) * 0.51 {
        m.ledge(Stone, rail, vec3(extent, 0.094, 0.14), trim);
    }
    let wall_damage = b.frame.storeys[level].wall;
    for j in 0..6 {
        let id = district::hash(key ^ (j + 45));
        let peeled = sample(id);
        if peeled + 0.59 * wall_damage > 1.18 {
            continue;
        }
        let dx = extent / 6.;
        let height = 0.069 + peeled * (0.24 + deck.damp * 0.42);
        let p = rail + vec3(dx * (j as f32 - 2.5), 0.69, -0.041);
        let a = p - Vec3::X * dx * 0.49;
        let d = p + Vec3::X * dx * 0.49;
        let curl = 0.14 * peeled * deck.damp;
        let c = trim * (0.51 + peeled * 0.46);
        m.gradient(
            Spall,
            [
                a + vec3(0.05, -height * 0.62, curl),
                d + vec3(-0.02, -height, curl * 1.58),
                d,
                a,
            ],
            [c * 0.68, c * 0.85, c, c],
        );
    }
    // Exposed ceiling laths and lengths of fallen trim follow local damage.
    for i in -2..=2 {
        let id = district::hash(key ^ (i + 815) as u64);
        if b.rot + deck.slab * 0.18 > 0.56 + sample(id) * 0.46 {
            continue;
        }
        let length = -base.z * (0.56 + sample(id ^ 62) * 0.44);
        let a = base + vec3(extent * i as f32 * 0.19, F - 0.16, 0.);
        let drop = (deck.joint * 0.43 + b.rot * 0.31) * sample(id ^ 391).powi(3);
        let tip = a + vec3(0., -drop, length);
        let along = Vec3::X * 0.085;
        m.rect(
            Varnish,
            (a + tip) * 0.5 - Vec3::Y * 0.08,
            along,
            tip - a,
            wood,
        );
        m.front(Varnish, tip - Vec3::Y * 0.04, 0.085, 0.08, wood * 1.4);
        for sign in [-1., 1.] {
            let mid = (a + tip) * 0.5 + along * (0.5 * sign) - Vec3::Y * 0.04;
            m.rect(Varnish, mid, (a - tip) * sign, Vec3::Y * 0.08, wood * 0.76);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Detail;
    use bevy::mesh::VertexAttributeValues;
    use district::{DEFAULT_SEED, Timeline};

    #[test]
    fn lobby_and_stair_have_real_clearance_and_damage_strips_their_fittings() {
        let history = Timeline::new(DEFAULT_SEED);
        let l = &history.map.lots[0];
        let measure = |loss| {
            let mut b = history.now.buildings[0][0];
            b.rot = loss;
            b.corrosion = loss;
            b.weathering.decks[1].slab = loss;
            b.weathering.decks[1].joint = loss;
            let front = Front::new(l, b);
            let wall = Wall {
                l,
                b,
                front: &front,
                w: 8.,
                key: l.key,
                s: Scene {
                    map: &history.map,
                    state: &history.now,
                    block: l.block,
                    detail: Detail::Near,
                },
            };
            let mut m = Canvas::default();
            passage(&mut m, &wall);
            let mut count = 0;
            let mut deep = false;
            for (_, mesh) in m.bake() {
                count += mesh.count_vertices();
                let Some(VertexAttributeValues::Float32x3(points)) =
                    mesh.attribute(Mesh::ATTRIBUTE_POSITION)
                else {
                    panic!("missing passage positions")
                };
                for &[x, _, z] in points {
                    assert!(z >= -3.13);
                    if z < -2. {
                        assert!(x.abs() - z < 4., "lobbies intersect at a corner");
                        deep |= z < -3.;
                    }
                }
            }
            assert!(deep);
            let mut m = Canvas::default();
            let at = vec3(0., F, -2.);
            stair(
                &mut m,
                &wall,
                at + vec3(0.52, 1.17, 0.04),
                front.trim,
                l.key,
            );
            remnants(&mut m, &wall, at, 1, l.key);
            let mut depth: f32 = 0.;
            for (_, mesh) in m.bake() {
                count += mesh.count_vertices();
                let Some(VertexAttributeValues::Float32x3(points)) =
                    mesh.attribute(Mesh::ATTRIBUTE_POSITION)
                else {
                    panic!("missing stair positions")
                };
                for &[x, y, z] in points {
                    assert!(x.abs() <= 1.34 && y > F - 0.01 && y <= F * 2. + 0.001);
                    depth = depth.max(-z);
                }
            }
            assert!((3.19..=3.21).contains(&depth));
            count
        };
        let fresh = measure(0.);
        assert!(fresh < 1100);
        assert!(measure(1.) + 200 < fresh);
    }
}
