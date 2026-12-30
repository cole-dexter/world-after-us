//! Street-side joinery, drainage and stepped masonry in wall coordinates.
//! Every fitting is keyed to a bay, level or opening. Do not re-seed
//! surviving courses when the bay above them fails.
use super::*;

impl Wall<'_> {
    /// An open zinc trough projects beyond the coping. When a storey
    /// falls, the original gutter and hopper go with it. Broken pipe
    /// sections below remain attached by independent cast brackets.
    pub(super) fn drainage(&self, m: &mut Canvas, x: f32, h: f32) {
        let iron = self.front.iron;
        let b = self.b;
        let weather = b.weathering;
        let rust = (0.72 * b.corrosion + 0.28 * weather.chloride).min(1.);
        let zinc = ink(0x607b7c).lerp(ink(0x8c4827), rust);
        let sound = b.levels == self.l.floors;
        let fixing = weather.connection.max(b.corrosion);
        let shoulder = vec3(x, h - 0.17, 0.274);
        if sound && fixing < 0.52 + sample(self.key ^ 720) * 0.45 {
            let span = Vec3::X * self.w;
            let base = vec3(0., h + 0.076, 0.353);
            // Back upstand, open channel and front bead. The dark invert
            // is visible from the air. The formed underside faces down.
            let edge = |dy, dz| base + vec3(0., dy, dz);
            let a = edge(0.028, -0.113);
            let b = edge(-0.073, -0.096);
            let c = edge(-0.11, 0.021);
            let d = edge(-0.056, 0.109);
            let e = edge(0.017, 0.115);
            for (p, q) in [(a, b), (b, c), (c, d), (d, e)] {
                m.rect(Metal, (p + q) * 0.5, span, q - p, zinc);
                m.rect(Metal, (p + q) * 0.5, -span, q - p, zinc * 0.32);
            }
            m.rod(Metal, e - span * 0.5, e + span * 0.5, 0.018, zinc * 1.43);
            let mouth = vec3(x, h - 0.032, 0.35);
            m.tube(Metal, shoulder, mouth, 0.073, 0.15, 6, iron);
            m.tube(Metal, mouth - Vec3::Y * 0.044, mouth, 0.162, 0.162, 6, zinc);
        }
        for j in 0..b.levels {
            let key = hash(self.key ^ (j as u64 + 0xace));
            if fixing > 0.52 + sample(key) * 0.48 {
                continue;
            }
            let y = F * j as f32;
            let start = vec3(x, (y - 0.17).max(0.31), shoulder.z);
            let stop = shoulder.with_y(y + F - 0.17);
            let collar = start.with_y(y + 0.76);
            let coat = iron.lerp(ink(0x884128), rust * sample(key ^ 486));
            m.rod(Metal, start, stop, 0.064, coat);
            m.ledge(
                Metal,
                collar - Vec3::Z * 0.091,
                vec3(0.246, 0.082, 0.206),
                coat * 0.7,
            );
            m.rod(
                Metal,
                collar - Vec3::Y * 0.037,
                collar + Vec3::Y * 0.037,
                0.077,
                zinc,
            );
            if j == 0 {
                let spout = vec3(x, 0.116, 0.456);
                m.rod(Metal, start, spout, 0.065, coat);
                let axis = (spout - start).normalize();
                m.rod(Metal, spout - axis * 0.05, spout, 0.078, zinc);
                m.tube(
                    Metal,
                    spout - axis * 0.025,
                    spout - axis * 0.023,
                    0.067,
                    0.067,
                    8,
                    ink(0x171718),
                );
            }
        }
    }

    /// Staggered rusticated corner stones with a bevel, drip shadow and
    /// individually weathered joints. Both jambs stop below the cornice.
    pub(super) fn courses(&self, m: &mut Canvas, base: f32, top: f32) {
        if base >= top {
            return;
        }
        let wash = self.front.trim;
        let joint = self.b.weathering.mortar;
        let relief = self.b.spall.max(joint);
        let coping = top - 0.285;
        let stone = wash.lerp(self.front.shell, self.b.damp * 0.6);
        if self.b.levels == self.l.floors {
            // Two splayed courses catch the light at the roof edge.
            let at = |y, z| vec3(0., y + coping, z);
            let x = Vec3::X * self.w;
            for (a, b, shade) in [
                (at(-0.14, 0.082), at(-0.11, 0.147), 0.51),
                (at(-0.11, 0.147), at(-0.075, 0.147), 0.94),
                (at(-0.075, 0.147), at(-0.071, 0.136), 0.71),
                (at(-0.071, 0.136), at(0., 0.196), 0.73),
            ] {
                m.rect(Stone, (a + b) * 0.5, x, b - a, stone * shade);
            }
        }
        if !matches!(
            self.l.style,
            Style::Tenement | Style::Hotel | Style::Terrace
        ) {
            return;
        }
        for side in [-1., 1.] {
            let root = side * self.w * 0.5;
            let mut rng = Rng(hash(self.key ^ if side < 0. { 1283 } else { 34 }));
            for i in 0..((top - base) / F).round() as usize * 7 {
                let y = base + i as f32 * F / 7.;
                let width = if i % 2 == 0 { 0.448 } else { 0.303 };
                let depth = 0.059 - rng.range(0., 0.048) * relief;
                let tint = stone * rng.range(0.63, 0.88);
                if rng.f() * 0.68 + 0.33 < relief {
                    continue;
                }
                let height = F / 7. - 0.013 - 0.034 * joint;
                let p = vec3(root - side * width * 0.5, y + F / 14., depth);
                let dx = Vec3::X * width;
                let dy = Vec3::Y * height;
                let dz = Vec3::Z * depth;
                m.gradient(
                    Stone,
                    points(p, dx, dy),
                    [tint * 0.81, tint * 0.77, tint, tint],
                );
                m.rect(
                    Stone,
                    p - (dx * side + dz) * 0.5,
                    dz * side,
                    dy,
                    tint * 0.67,
                );
                m.rect(Stone, p + (dy - dz) * 0.5, dx, -dz, tint);
            }
        }
    }

    /// Segmental brick lintels on the workers' dwellings. The mortar bed
    /// remains visible as the individual voussoirs loosen and drop out.
    pub(super) fn lintel(&self, m: &mut Canvas, p: Vec3, width: f32, key: u64) {
        let weather = self.b.weathering;
        let loss = (weather.mortar * 0.73 + self.b.spall * 0.27).min(1.);
        let brick = self.front.shell.lerp(ink(0xad593e), 0.63);
        let count = if self.l.style == Style::Foundry {
            19
        } else {
            11
        };
        let mut rng = Rng(hash(key ^ 0xe18));
        let edge = |i: f32, lift: f32| {
            let t = 2. * i / count as f32 - 1.;
            p + vec3(
                t * (width * 0.5 + 0.091 + 0.089 * lift),
                0.012 + 0.136 * (1. - t * t) + 0.209 * lift,
                0.,
            )
        };
        let gap = 0.026 + 0.1 * loss;
        for i in 0..count {
            let color = if i == count / 2 {
                self.front.trim
            } else {
                brick
            } * rng.range(0.76, 1.16);
            let height = if i == count / 2 { 1.23 } else { 1. };
            let dz = Vec3::Z * (0.061 - loss * rng.f() * 0.046);
            if 0.43 + rng.f() * 0.62 < loss {
                continue;
            }
            let a = i as f32 + gap;
            let b = i as f32 + 1. - gap;
            let q = [edge(a, 0.), edge(b, 0.), edge(b, height), edge(a, height)];
            m.gradient(
                Stone,
                q.map(|v| v + dz),
                [color * 0.64, color * 0.71, color, color],
            );
            m.quad(Stone, [q[3] + dz, q[2] + dz, q[2], q[3]], color);
        }
    }

    /// Service equipment belongs to the street frontage. A single set of
    /// conduits runs down the pier to two meter boxes feeding the shop.
    pub(super) fn service(&self, m: &mut Canvas) {
        let b = self.b;
        let green = ink(0x657979).lerp(ink(0x743c24), b.corrosion);
        let steel = self.front.iron;
        let span = Vec3::X * (self.w * 0.5 - 0.31);
        let line = vec3(0., F + 0.232, 0.218);
        let sag = 0.132 + b.weathering.connection * 0.41;
        if b.corrosion < 0.71 && !matches!(self.l.style, Style::Cinema) {
            for side in [-1., 1.] {
                let p = line + span * side;
                m.cable(p, line, sag, 0.016, steel * 0.51);
                m.ledge(Metal, p - Vec3::Z * 0.087, vec3(0.071, 0.11, 0.201), steel);
            }
            m.ledge(
                Metal,
                line - Vec3::Z * 0.06,
                vec3(0.265, 0.203, 0.18),
                green,
            );
        }
        if self.key & 1 == 0 || b.corrosion > 0.85 {
            return;
        }
        let anchor = span.with_y(1.253).with_z(0.42) - Vec3::X * 0.073;
        let panel = vec3(0.328, 0.483, 0.184);
        m.block(Metal, anchor, panel, green);
        let cover = anchor + Vec3::Z * 0.097;
        m.front(Metal, cover, 0.291, 0.451, green * 1.34);
        m.front(
            Stone,
            cover + vec3(0., 0.081, 0.005),
            0.218,
            0.115,
            ink(0x242320),
        );
        m.front(
            Glass,
            cover + vec3(0., 0.08, 0.008),
            0.18,
            0.076,
            ink(0x77878d),
        );
        for i in 0..4 {
            m.front(
                Metal,
                cover + vec3(0., -0.078 - i as f32 * 0.021, 0.009),
                0.18,
                0.012,
                steel * 0.41,
            );
        }
        for side in [-1., 1.] {
            let tip = anchor + Vec3::X * side * 0.079;
            m.tube(
                Metal,
                tip.with_y(0.329),
                tip.with_y(1.03),
                0.019,
                0.019,
                5,
                steel,
            );
            m.tube(
                Metal,
                tip.with_y(1.48),
                tip.with_y(2.55),
                0.019,
                0.019,
                5,
                steel,
            );
        }
    }
}

impl Wall<'_> {
    // The red Oriel canopy wraps the corner. Each bay owns one exposed
    // end and the neighbouring canopy seals the opposite, straight one.
    pub(super) fn marquee(&self, m: &mut Canvas, lead: bool) {
        let b = self.b;
        let near = self.s.near();
        let steel = self.front.iron;
        let faded = self.front.paint.lerp(ink(0xa67858), b.corrosion * 0.58);
        let gold = ink(0xe8b660).lerp(steel, b.corrosion * 0.92);
        let number = if lead { "7 - 9" } else { "ORIEL" };
        let face = if lead { -1. } else { 1. };
        let tip = vec3(self.w * 0.5 * face, 3.12, 1.32);
        let ivory = ink(0xffefc7).lerp(ink(0xa29377), b.damp * 0.27 + b.rot * 0.61);
        m.facing(tip, Vec3::X * face, |m| {
            m.ledge(Metal, Vec3::ZERO, vec3(1.945, 0.823, 0.082), steel);
            m.front(Stone, Vec3::Z * 0.048, 1.884, 0.731, ivory);
            lettering(m, Vec3::Z * 0.057, number, 0.346, ink(0x4f251d));
            if !near {
                return;
            }
            for side in [-1., 1.] {
                m.ledge(
                    Metal,
                    vec3(0., 0.448 * side, 0.),
                    vec3(2.321, 0.067, 0.146),
                    gold,
                );
                m.ledge(
                    Metal,
                    vec3(0., 0.262 * side, 0.058),
                    vec3(1.926, 0.024, 0.049),
                    faded,
                );
            }
        });
        if !near {
            return;
        }
        // Half-round cast corner post, a pair of fine enamel bands and
        // individual unlit bulbs. Lost caps expose their dark sockets.
        let corner = tip.with_z(2.381);
        m.tube(
            Metal,
            corner - Vec3::Y * 0.49,
            corner + Vec3::Y * 0.49,
            0.121,
            0.121,
            12,
            faded,
        );
        for j in [-1., 1.] {
            let collar = corner + Vec3::Y * (0.448 * j);
            m.rod(
                Metal,
                collar - Vec3::Y * 0.036,
                collar + Vec3::Y * 0.036,
                0.162,
                gold,
            );
            let base = vec3(0., 2.54, 1.41 + j * 0.78);
            m.ledge(Metal, base, vec3(self.w, 0.071, 0.136), steel * 0.69);
            for i in 0..26 {
                let p = base + Vec3::X * self.w * ((i as f32 + 0.5) / 26. - 0.5);
                if b.corrosion < sample(hash(self.key ^ (i + 949))) {
                    m.tube(Glass, p - Vec3::Y * 0.087, p, 0.046, 0.033, 5, ivory * 0.58);
                }
            }
        }
        for i in -3..=3 {
            let a = vec3(i as f32 * self.w * 0.147, 2.54, 0.158);
            m.block(
                Metal,
                a + Vec3::Z * 1.109,
                vec3(0.083, 0.073, 2.218),
                faded * 0.67,
            );
        }
        if b.levels > 1 {
            // Diagonal tie rods at the edge of the canopy.
            for x in [-0.39, 0.39] {
                let a = vec3(self.w * x, 4.943, 0.092);
                let foot = a.with_y(3.691).with_z(2.22);
                m.ledge(Metal, a, vec3(0.237, 0.247, 0.207), steel);
                m.rod(Metal, a, foot, 0.033, steel);
                m.rod(
                    Metal,
                    a.lerp(foot, 0.22),
                    a.lerp(foot, 0.31),
                    0.057,
                    gold * 0.71,
                );
            }
        }
    }

    /// A stepped cornice, matching copper grill and fan in relief over the
    /// central fins on the cinema. Retain the carved stone if the copper goes.
    pub(super) fn crown(&self, m: &mut Canvas, h: f32) {
        let trim = self.front.trim;
        let b = self.b;
        if b.levels != self.l.floors {
            return;
        }
        let copper = ink(0x36736c).lerp(ink(0x494637), b.corrosion);
        let gilt = ink(0xc28e47).lerp(ink(0x5b6850), b.corrosion);
        for i in -2i32..=2 {
            let rise = 1.32 - i.abs() as f32 * 0.35;
            let p = vec3(i as f32 * 0.728, h + rise * 0.5, 0.);
            m.block(Render, p, vec3(0.728, rise, 0.617), trim * 0.88);
            m.block(
                Metal,
                p + Vec3::Y * rise * 0.5,
                vec3(0.737, 0.087, 0.683),
                copper,
            );
            if self.s.near() && i != 0 {
                for j in [-1., 0., 1.] {
                    let top = p + vec3(j * 0.166, 0.011, 0.319);
                    m.front(Stone, top, 0.092, rise - 0.27, trim * 0.48);
                    m.front(Metal, top.with_z(0.326), 0.052, rise - 0.27, gilt);
                }
            }
        }
        if !self.s.near() {
            return;
        }
        let center = vec3(0., h + 0.17, 0.352);
        for i in -6i32..=6 {
            let dir = |i: f32| {
                let (s, c) = (i / 13. * std::f32::consts::PI).sin_cos();
                vec3(s, c, 0.)
            };
            let radius = 0.943 - i.abs() as f32 * 0.016;
            let a = center + dir(i as f32 + 0.48) * radius;
            let mid = center + dir(i as f32) * radius + Vec3::Z * 0.059;
            let end = center + dir(i as f32 - 0.48) * radius;
            m.tri(Metal, center, a, mid, copper);
            m.tri(Metal, center, mid, end, copper * 0.76);
            if b.corrosion < 0.61 + sample(self.key ^ (i + 39) as u64) * 0.27 {
                m.rod(Metal, center, mid, 0.018, gilt);
            }
        }
        m.tube(
            Metal,
            center,
            center + Vec3::Z * 0.11,
            0.296,
            0.248,
            20,
            gilt,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Detail;
    use district::{DEFAULT_SEED, District, Snapshot};

    #[test]
    fn failed_members_leave_their_own_visible_traces() {
        let map = District::new(DEFAULT_SEED);
        let state = Snapshot::fresh(&map);
        let (i, l) = map
            .lots
            .iter()
            .enumerate()
            .find(|(_, l)| l.style == Style::Tenement)
            .unwrap();
        let fresh = state.buildings[i][0];
        let front = Front::new(l, fresh);
        let measure = |b: Bay| {
            let wall = Wall {
                s: Scene {
                    map: &map,
                    state: &state,
                    block: l.block,
                    detail: Detail::Near,
                },
                l,
                b,
                front: &front,
                key: l.key,
                w: l.w,
            };
            let mut canvas = Canvas::default();
            let h = b.levels as f32 * F;
            let total = |m: Canvas| {
                m.bake()
                    .iter()
                    .map(|(_, mesh)| mesh.count_vertices())
                    .sum::<usize>()
            };
            wall.drainage(&mut canvas, l.w * 0.5 - 0.4, h);
            let pipe = total(canvas);
            let mut canvas = Canvas::default();
            wall.courses(&mut canvas, F, h);
            wall.lintel(&mut canvas, Vec3::Y * 5., 1.36, l.key);
            (pipe, total(canvas))
        };
        let (pipe, masonry) = measure(fresh);
        assert!(pipe > 0 && masonry > 0);
        let mut bay = fresh;
        bay.weathering.connection = 1.;
        assert_eq!(measure(bay), (0, masonry));
        bay = fresh;
        bay.weathering.mortar = 1.;
        let (sound_pipe, loose) = measure(bay);
        assert_eq!(pipe, sound_pipe);
        assert!(loose < masonry);
        bay = fresh;
        bay.levels -= 1;
        assert!(measure(bay).0 < pipe);
    }
}
