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

    pub(super) fn cutaway(&self, m: &mut Canvas, other: u8) {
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
            let reach = 1.82;
            // A shallow return behind a broken edge. The floor is visible
            // from above and the underside is visible from the pavement.
            let foot = if n == 0 {
                masonry::exposed_base(m, self, -reach)
            } else {
                0.
            };
            m.front(
                Render,
                vec3(0., y + (F + foot) * 0.5, -reach),
                w,
                F - foot,
                plaster * 0.59,
            );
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
            m.ledge(
                Stone,
                vec3(0., y + F - 0.09, 0.),
                vec3(w, 0.18, 0.44),
                f.trim * 0.71,
            );
            for i in 0..4 {
                let x = (i as f32 / 3. - 0.5) * (w - 0.21);
                m.block(
                    Brick,
                    vec3(x, y + F * 0.5, -0.81),
                    vec3(0.21, F, 2.),
                    f.shell * 0.8,
                );
            }
            for i in -1i32..=1 {
                let x = w * i as f32 / 3.;
                let door = vec3(x + 0.36, y + 1.17, -1.78);
                m.front(Stone, door, 1.16, 2.18, ink(0x2b2524));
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
                let p = vec3(x - 0.67, y + 0.49, -1.07);
                match (hash(rng.0) ^ u64::from(i.unsigned_abs())) % 3 {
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
                        m.block(
                            Stone,
                            p + Vec3::Y * 0.26,
                            vec3(0.72, 1.34, 0.49),
                            ink(0x6a4833),
                        );
                        for k in 0..4 {
                            m.ledge(
                                Stone,
                                p + vec3(0., -0.22 + k as f32 * 0.31, 0.255),
                                vec3(0.61, 0.265, 0.12),
                                ink(0x88553a),
                            );
                        }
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
                for _ in 0..3 {
                    let p = vec3(x + rng.range(-0.8, 0.8), y + 0.04, 0.13);
                    let q = p + vec3(0., rng.range(-0.38, 0.08), rng.range(0.25, 0.92));
                    m.rod(Metal, p, q, 0.029, f.iron);
                }
            }
        }
    }
}
