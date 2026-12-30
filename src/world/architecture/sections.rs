//! Blind party walls retain a record of the rooms that once abutted them.
//! Within a building, a lost bay leaves the other rooms open to the weather.
use super::*;

impl Wall<'_> {
    pub(super) fn party(&self, m: &mut Canvas, other: u8) {
        let h = self.b.levels as f32 * F;
        let brick = self.front.shell * 0.65;
        // When the building next door loses its final storey, expose the
        // weathered masonry down to the former skirting. The green tide mark
        // in this particular survey belongs only on the ground floor.
        let foot = if other == 0 {
            masonry::exposed_base(m, self, -0.015)
        } else {
            0.
        };
        m.front(
            Brick,
            vec3(0., (foot + h) * 0.5, -0.015),
            self.w,
            h - foot,
            brick,
        );
        if self.s.far() {
            return;
        }
        for level in other..self.b.levels {
            let mut rng = Rng(self.key ^ (level as u64 * 486));
            let y = level as f32 * F;
            let offset = rng.range(-0.15, 0.16) * self.w;
            let plaster = rgb(
                &[0xb79973, 0x8b9689, 0xaca090, 0x8e745e, 0xb39582],
                hash(rng.0),
            )
            .lerp(brick, self.b.spall * 0.69);
            for (a, b) in [
                (-self.w * 0.48, offset - 0.1),
                (offset + 0.1, self.w * 0.48),
            ] {
                let top = F - rng.range(0.21, 0.52);
                let strip = (b - a) / 5.;
                for j in 0..5 {
                    let h = top - rng.range(0., 0.94) * self.b.crack;
                    let tint = plaster * rng.range(0.98, 1.02);
                    if level == 0 {
                        continue;
                    }
                    m.front(
                        Render,
                        vec3(a + strip * (j as f32 + 0.5), y + 0.16 + h * 0.5, 0.01),
                        strip,
                        h,
                        tint,
                    );
                }
            }
            m.ledge(
                Stone,
                vec3(0., y + 0.07, 0.03),
                vec3(self.w, 0.14, 0.22),
                self.front.trim * 0.61,
            );
            m.ledge(
                Brick,
                vec3(offset, y + F * 0.5, 0.07),
                vec3(0.18, F, 0.27),
                brick,
            );
            if self.s.near() {
                for j in -4..=4 {
                    let p = vec3(j as f32 * self.w / 10., y + 0.081, 0.2);
                    m.block(
                        Stone,
                        p,
                        vec3(0.12, 0.17, rng.range(0.2, 0.53)),
                        ink(0x674933),
                    );
                }
                m.front(
                    Stone,
                    vec3(-self.w * 0.29, y + 1.64, 0.025),
                    1.04,
                    0.8,
                    plaster * 1.22,
                );
                for dy in [0.40, 1.78, 2.025] {
                    let p = vec3(offset + 0.11, y + dy, 0.018);
                    m.rod(
                        Metal,
                        p,
                        p + Vec3::X * rng.range(0.35, 1.28),
                        0.026,
                        self.front.iron,
                    );
                }
            }
        }
        if self.b.ivy > 0.09 {
            crate::world::botany::ivy(m, self.w, h, self.b.ivy, self.key, self.s.near());
        }
    }

    fn shorn_partition(&self, m: &mut Canvas, n: u8, x: f32, reach: f32, failed: Bay, key: u64) {
        let y = f32::from(n) * F;
        let erosion = self.b.frame.recession_mm[n as usize] * 0.001;
        let damage = self.b.frame.storeys[n as usize].wall;
        let projected = (failed.frame.return_m - erosion).max(0.) * (1. - 0.64 * damage);
        let brick = self.front.shell.lerp(ink(0x99583b), 0.71);
        let render = ink(0xb7aa8d).lerp(ink(0x706251), self.b.damp);
        let count = if self.s.near() { 21 } else { 8 };
        let course = F / count as f32;
        let mut prev = 0.;
        for j in 0..count {
            let k = hash(key ^ j as u64);
            let height = y + (j as f32 + 0.5) * course;
            let tooth = sample(k).mul_add(0.19, 0.51 * sample(key ^ (503 + j / 3) as u64));
            let projection = 0.07 + projected * tooth;
            let length = reach + projection;
            let width = 0.19 - 0.14 * erosion;
            let end = vec3(x, height, projection);
            let paint = 0.65 + 0.18 * sample(k ^ 368);
            m.block(
                Brick,
                end - Vec3::Z * length * 0.5,
                vec3(width, course, length),
                brick * paint,
            );
            if self.s.near() {
                let exposed = projection.min(0.31) + sample(k ^ 803) * 0.62;
                let plaster = (length - exposed).max(0.1);
                m.block(
                    Render,
                    vec3(x, height, -reach + plaster * 0.5),
                    vec3(width + 0.032, course, plaster),
                    render * paint,
                );
                let clay = rgb(&[0xb47851, 0x995335, 0x844b3b, 0xa55c42, 0x724033], k);
                for layer in [-1., 1.] {
                    let p = end
                        + vec3(
                            0.,
                            layer * course * 0.24,
                            0.016 + 0.056 * sample(k ^ (if layer > 0. { 218 } else { 91 })),
                        );
                    m.ledge(
                        Spall,
                        p,
                        vec3(width * 1.01, course * 0.44, 0.18),
                        clay * paint,
                    );
                }
                if prev > projection + 0.16 {
                    let p = end + Vec3::Y * (-course * 0.5);
                    m.tri(
                        Spall,
                        p - Vec3::X * 0.086,
                        p + Vec3::X * 0.067,
                        p + vec3(0., 0.048, 0.14),
                        clay,
                    );
                }
            }
            prev = projection;
        }
    }

    pub(super) fn cutaway(&self, m: &mut Canvas, failed: Bay) {
        let other = failed.levels;
        let f = self.front;
        for n in other..self.b.levels {
            let y = n as f32 * F;
            let mut rng = Rng(self.key ^ (n as u64 * 705));
            let w = self.w;
            let plaster = rgb(
                &[0x79675d, 0x55645b, 0x997d66, 0x797575, 0x926753],
                hash(rng.0),
            );
            if self.s.far() {
                m.front(Brick, vec3(0., y + F * 0.5, -0.08), w, F, plaster);
                continue;
            }
            let modern = failed.frame.return_m > 0.;
            let reach = if modern {
                1.39 + 0.62 * failed.frame.return_m
            } else {
                1.82
            };
            // A shallow return behind a broken edge. The floor is visible
            // from above and the underside is visible from the pavement.
            let foot = if n == 0 {
                masonry::exposed_base(m, self, -reach)
            } else {
                0.
            };
            let recessed = self.s.near() && modern && n > 0;
            let center = vec3(0., y + (F + foot) * 0.5, -reach);
            if recessed {
                for side in [-1., 1.] {
                    m.front(
                        Render,
                        center + Vec3::X * side * w / 3.,
                        w / 3.,
                        F - foot,
                        plaster * 0.59,
                    );
                }
            } else {
                m.front(Render, center, w, F - foot, plaster * 0.59);
            }
            m.ground(
                Stone,
                vec3(0., y + 0.08, -reach * 0.5),
                w,
                reach,
                ink(0x765442),
            );
            m.rect(
                Stone,
                vec3(0., y + F - 0.14, -reach * 0.5),
                Vec3::X * w,
                Vec3::Z * reach,
                ink(0x61503c),
            );
            if self.s.near() {
                broken_edge(m, self, n, failed.frame.overhang_m);
            } else {
                m.ledge(
                    Stone,
                    vec3(0., y + F - 0.09, 0.),
                    vec3(w, 0.18, (2. * failed.frame.overhang_m).max(0.32)),
                    f.trim * 0.71,
                );
            }
            for i in 0..4 {
                let x = (i as f32 / 3. - 0.5) * (w - 0.21);
                if modern {
                    self.shorn_partition(
                        m,
                        n,
                        x,
                        reach,
                        failed,
                        hash(self.key ^ ((n as u64 + 1) * 33 + i as u64)),
                    );
                } else {
                    m.block(
                        Brick,
                        vec3(x, y + F * 0.5, -0.81),
                        vec3(0.21, F, 2.),
                        f.shell * 0.8,
                    );
                }
            }
            for i in -1i32..=1 {
                let x = w * i as f32 / 3.;
                let room = hash(self.key ^ ((u64::from(n) + 2) * 559) ^ ((i + 2) as u64 * 127));
                let swing = if modern {
                    0.39 * sample(room) - 0.19
                } else {
                    0.
                };
                let door = vec3(x + 0.36 + swing, y + 1.17, -reach + 0.04);
                let stair = recessed && i == 0;
                if !stair {
                    m.front(Stone, door, 1.16, 2.18, ink(0x2b2524));
                }
                for side in [-1., 1.] {
                    m.ledge(
                        Stone,
                        door + Vec3::X * 0.61 * side,
                        vec3(0.1, 2.23, 0.19),
                        f.trim * 0.49,
                    );
                }
                if !self.s.near() {
                    continue;
                }
                m.ledge(
                    Stone,
                    door + Vec3::Y * 1.13,
                    vec3(1.34, 0.11, 0.19),
                    f.trim * 0.51,
                );
                if modern {
                    let wall_tone = rgb(&[0xbcb49a, 0x916743, 0x759381, 0xc38f7e, 0x7f7d81], room)
                        .lerp(plaster, self.b.spall);
                    if stair {
                        rooms::stair(m, self, door, wall_tone, room);
                    } else {
                        m.front(
                            Render,
                            vec3(x, y + 1.67, -reach + 0.013),
                            w / 3. - 0.22,
                            3.01,
                            wall_tone * 0.92,
                        );
                    }
                    rooms::remnants(m, self, vec3(x, y, -reach), n as usize, room);
                    let patch = vec3(x - 0.77, y + 1.65, -reach + 0.042);
                    if sample(room ^ 627) > 0.38 {
                        // The pale rectangle and nail holes are left behind
                        // when a picture falls away from the wallpaper.
                        let color = wall_tone * 0.98;
                        m.front(Render, patch, 0.63, 0.79, color);
                        if sample(room ^ 468) > self.b.rot * 1.3 + 0.42 {
                            m.local(
                                patch + vec3(0., 0., 0.037),
                                Quat::from_rotation_z(swing * 0.37),
                                |m| {
                                    m.block(
                                        Stone,
                                        Vec3::ZERO,
                                        vec3(0.64, 0.74, 0.05),
                                        ink(0x51371f),
                                    );
                                    m.front(Sign, vec3(0., 0., 0.028), 0.54, 0.64, ink(0xb3a690));
                                    m.front(
                                        Render,
                                        vec3(0., 0., 0.032),
                                        0.46,
                                        0.53,
                                        wall_tone * 0.39,
                                    );
                                },
                            );
                        }
                    }
                    if !stair && sample(room ^ 703) > 0.39 + 0.42 * self.b.rot {
                        m.ledge(
                            Varnish,
                            door + vec3(0., -0.02, 0.029),
                            vec3(1.054, 2.08, 0.061),
                            ink(0x614432),
                        );
                        for h in [-0.54, 0.42] {
                            m.front(Render, door + vec3(0., h, 0.069), 0.79, 0.75, ink(0x71543b));
                        }
                        m.block(
                            Metal,
                            door + vec3(0.37, -0.1, 0.091),
                            vec3(0.13, 0.061, 0.078),
                            ink(0xad8d4d),
                        );
                    }
                    m.block(
                        Stone,
                        vec3(x, y + 0.141, -reach + 0.05),
                        vec3(w / 3. - 0.13, 0.13, 0.056),
                        ink(0x4b392d),
                    );
                }
                let p = vec3(x - 0.67, y + 0.49, -reach + 0.75);
                match if modern {
                    room % 5
                } else {
                    (hash(rng.0) ^ u64::from(i.unsigned_abs())) % 3
                } {
                    0 => {
                        // A porcelain basin with its pipe still in the wall.
                        m.block(Stone, p, vec3(0.57, 0.84, 0.54), f.trim * 0.76);
                        m.block(Stone, p + Vec3::Y * 0.43, vec3(0.81, 0.12, 0.65), f.trim);
                        m.rod(
                            Metal,
                            p + vec3(0., 0.48, -0.18),
                            p + vec3(0., 0.72, -0.18),
                            0.039,
                            f.iron,
                        );
                    }
                    1 => {
                        if self.b.rot < 0.71 {
                            m.fitting(
                                Fitting::Cabinet,
                                vec3(x - 0.66, y + 0.08, -reach + 0.19),
                                rng.range(-0.18, 0.18),
                                vec3(0.86, 1., 1.3),
                                0.89 - self.b.rot * 0.72,
                            );
                        }
                    }
                    3 if self.b.rot < 0.66 => {
                        m.fitting(
                            Fitting::Table,
                            vec3(x, y + 0.08, -0.87),
                            rng.range(-0.43, 0.41),
                            vec3(0.75, 0.93, 0.79),
                            0.82 - self.b.rot * 0.58,
                        );
                    }
                    4 if !stair => {
                        let a = vec3(x - 0.24, y + 0.24, -reach + 0.14);
                        for j in 0..11 {
                            m.ledge(
                                Metal,
                                a + vec3(-0.096 * j as f32, 0.25, 0.),
                                vec3(0.073, 0.57, 0.12),
                                ink(0xb8a98b) * 0.87,
                            );
                        }
                        m.rod(Oxide, a - Vec3::X * 1.06, a + Vec3::X * 0.17, 0.036, f.iron);
                    }
                    _ => {
                        let a = vec3(x, y + F - 0.14, -0.8);
                        m.rod(Metal, a, a - Vec3::Y * 0.68, 0.015, f.iron);
                        m.tube(
                            Metal,
                            a - Vec3::Y * 0.8,
                            a - Vec3::Y * 0.62,
                            0.18,
                            0.04,
                            8,
                            f.paint,
                        );
                    }
                }
                // Fragments still inside the room come from the broken
                // partition, following the retained surface fraction.
                for _ in 0..4 {
                    let p = vec3(x + rng.range(-0.83, 0.81), y + 0.08, rng.range(-0.65, -0.1));
                    let r = rng.range(0.047, 0.21) * (1. - self.b.spall * 0.58);
                    debris::mineral(m, p, r, rng.0, f.shell * 0.83);
                }
            }
        }
    }
}

/// The fractured edge is generated only where the neighbour actually
/// lost this storey. The line of the tear is stable through subsequent
/// damage. A joint losing bearing brings the exposed face towards the wall.
fn broken_edge(m: &mut Canvas, wall: &Wall, level: u8, overhang: f32) {
    let salt = hash(wall.key ^ (level as u64 + 9619));
    let y = (level + 1) as f32 * F;
    let deck = wall.b.weathering.decks[level as usize];
    let damage = (0.16 + 0.36 * deck.joint + 0.23 * wall.b.spall + 0.25 * deck.slab).min(1.);
    let iron = wall.b.corrosion;
    let steel_radius = 0.015 * (1. - iron) - 0.005 * deck.joint;
    let dust = ink(0xc7b8a1).lerp(ink(0x766956), damage);
    let steel = ink(0x675447).lerp(ink(0x80391c), iron);
    let thickness = if level + 1 == wall.b.levels {
        0.144
    } else {
        0.22
    };
    let count = (wall.w / 0.29).ceil() as u64;
    let edge = |i: u64| {
        let x = wall.w * (i as f32 / count as f32 - 0.5);
        let k = hash(salt ^ i);
        let large = sample(salt ^ (i / 3 + 708));
        let reach = if overhang > 0. {
            let eaten = 0.001 * wall.b.frame.recession_mm[level as usize];
            0.028
                + (overhang * (0.48 + 0.62 * large) * (1. - 0.52 * damage) - eaten).max(0.)
                + 0.072 * sample(k)
        } else {
            0.08 + (0.14 + 0.43 * large) * (1. - damage) + sample(k) * 0.094
        };
        let foot = vec3(x, y - 0.14, reach);
        let nose = foot
            + vec3(
                0.,
                thickness * (0.24 + 0.51 * sample(k ^ 859)),
                0.13 * (sample(k ^ 634) - 0.37),
            );
        let top = foot + vec3(0., thickness, 0.059 - 0.106 * sample(k ^ 727));
        [foot, nose, top]
    };
    let mut a = edge(0);
    for i in 1..=count {
        let k = hash(salt ^ i);
        let b = edge(i);
        let col = dust * (0.71 + 0.36 * sample(k ^ 642));
        let top = wall.front.trim * 0.67;
        m.quad(
            Stone,
            [a[0].with_z(0.), b[0].with_z(0.), b[0], a[0]],
            col * 0.33,
        );
        m.gradient(
            Stone,
            [a[0], b[0], b[1], a[1]],
            [col * 0.49, col * 0.51, col, col],
        );
        m.quad(Stone, [a[1], b[1], b[2], a[2]], col * 0.91);
        m.gradient(
            Stone,
            [a[2], b[2], b[2].with_z(0.), a[2].with_z(0.)],
            [col, col, top, top],
        );
        if i == 1 || i == count {
            let mut side = if i == 1 { a } else { b };
            if i == 1 {
                side.reverse();
            }
            m.quad(
                Stone,
                [side[0], side[0].with_z(0.), side[2].with_z(0.), side[2]],
                col * 0.64,
            );
            m.tri(Stone, side[0], side[2], side[1], col * 0.79);
        }
        // Broken bars bend away from their still embedded ends. A rib of
        // concrete remains between the bends on less eroded spans.
        if steel_radius > 0.004 && sample(k ^ 481) > 0.63 + iron * 0.3 {
            let start = a[1].lerp(b[1], 0.54).with_y(y - 0.079);
            let p = start + vec3(0.027, 0.013, 0.146);
            let v = vec3(sample(k ^ 336) - 0.54, -0.45 - sample(k ^ 511), 0.56)
                * (0.18 + 0.35 * sample(k ^ 227));
            m.rod(Oxide, start - Vec3::Z * 0.076, p, steel_radius, steel);
            m.rod(
                Oxide,
                p,
                p + v * 0.36 + Vec3::Z * 0.051,
                steel_radius,
                steel,
            );
            m.rod(
                Oxide,
                p + v * 0.36 + Vec3::Z * 0.051,
                p + v,
                steel_radius,
                steel,
            );
        }
        a = b;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Detail;
    use bevy::mesh::VertexAttributeValues;
    use district::{DEFAULT_SEED, Timeline};

    #[test]
    fn fractured_deck_loses_exposed_steel_and_projection_as_support_is_lost() {
        let t = Timeline::new(DEFAULT_SEED);
        let l = &t.map.lots[0];
        let tip = |loss| {
            let mut b = t.now.buildings[0][0];
            b.weathering.decks[0].joint = loss;
            b.weathering.decks[0].slab = loss;
            b.spall = loss;
            b.corrosion = loss;
            let f = Front::new(l, b);
            let wall = Wall {
                l,
                b,
                front: &f,
                w: l.w,
                key: l.key,
                s: Scene {
                    map: &t.map,
                    state: &t.now,
                    block: l.block,
                    detail: Detail::Near,
                },
            };
            let mut m = Canvas::default();
            broken_edge(&mut m, &wall, 0, 0.42);
            let mut reach = 0f32;
            let mut steel = 0;
            for (kind, mesh) in m.bake() {
                if kind == Oxide {
                    steel = mesh.count_vertices();
                }
                if kind == Stone {
                    let Some(VertexAttributeValues::Float32x3(v)) =
                        mesh.attribute(Mesh::ATTRIBUTE_POSITION)
                    else {
                        panic!("no edge")
                    };
                    for p in v {
                        reach = reach.max(p[2]);
                    }
                }
            }
            (reach, steel)
        };
        let fresh = tip(0.);
        let old = tip(1.);
        assert!(fresh.0 > old.0 && old.0 > 0.);
        assert!(fresh.1 > 0);
        assert_eq!(old.1, 0);
    }
}
