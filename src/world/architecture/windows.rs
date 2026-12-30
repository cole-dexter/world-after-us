//! Near bays are built around the openings so the masonry really obscures
//! the recessed glass at grazing angles. Distant bays share a solid backing.
use super::*;

pub(super) const CENTER: f32 = 1.72;
const RECESS: f32 = 0.22;
// Keep the corner recesses shallow. Two orthogonal centre rooms fit
// inside even the narrowest 8 m bay without overlapping one another.
fn room_depth(p: Vec3) -> f32 {
    if p.x.abs() < 0.01 { 2.43 } else { 1.03 }
}

fn plaster(wall: &Wall, key: u64) -> Tone {
    let finish = rgb(&[0xc9ab80, 0xbba699, 0x87a69c, 0xe2c898], hash(key ^ 411));
    let moisture = wall.b.damp * 0.51 + wall.b.spall * 0.36;
    finish.lerp(ink(0x72634d), moisture)
}

/// Old float glass is rarely coplanar across a sash. Vary the normal a
/// little within each sheet so reflections bend across the putty joints.
/// The glass still seals the entire opening, with no overlapping surfaces.
pub(super) fn glazing(
    m: &mut Canvas,
    material: Finish,
    p: Vec3,
    width: f32,
    height: f32,
    transom: f32,
    tint: Tone,
    key: u64,
) {
    let mut rng = Rng(hash(key ^ 0xf1e7));
    let split = p.y + height * transom;
    let lower = p.y - height * 0.5;
    let upper = p.y + height * 0.5;
    for side in [-1., 1.] {
        let x = p.x + side * width * 0.25;
        for (base, top) in [(lower, split), (split, upper)] {
            let bow = rng.range(0.004, 0.018);
            let lean = vec3(rng.range(-0.021, 0.021), rng.range(-0.016, 0.016), 1.);
            let normal = |x, y| (lean + vec3(x, y, 0.) * bow).normalize();
            let c = tint * rng.range(0.83, 1.09);
            let foot = c * (0.29 + (base - lower) / height);
            let head = c * (0.37 + (top - lower) / height * 1.26);
            m.square(
                material,
                points(
                    vec3(x, (base + top) * 0.5, p.z),
                    Vec3::X * (width * 0.5),
                    Vec3::Y * (top - base),
                ),
                [
                    normal(-1., -1.),
                    normal(1., -1.),
                    normal(1., 1.),
                    normal(-1., 1.),
                ],
                stamp(0, 1),
                [foot, foot * 1.26, head * 0.83, head],
            );
        }
    }
}

fn sash_height(style: Style) -> f32 {
    match style {
        Style::Cinema => 0.,
        Style::Terrace | Style::Tenement => 0.065,
        _ => 0.19,
    }
}

fn broken_sash(b: Bay, key: u64) -> bool {
    sample(key ^ 507) < (b.crack * 0.75 + b.spall * 0.35 + 0.035)
}

fn furnished(wall: &Wall, key: u64) -> bool {
    sample(key ^ 893) < 0.84 && wall.l.style != Style::Foundry && sample(key ^ 413) > wall.b.rot
}

pub(super) struct Grid {
    pub count: u64,
    pub width: f32,
    pub height: f32,
    span: f32,
    base: f32,
}

impl Grid {
    pub fn new(wall: &Wall, base: f32) -> Self {
        use Style::*;
        let (count, width, height) = match wall.l.style {
            Foundry => (2, wall.w * 0.39, 1.85),
            Cinema => (2, 1.05, 1.85),
            Exchange | Arcade => (3, wall.w * 0.163, 2.16),
            _ => (3, wall.w * 0.163, 1.85),
        };
        Self {
            count,
            width,
            height,
            span: wall.w,
            base,
        }
    }

    pub fn center(&self, i: u64) -> f32 {
        self.span * ((i as f32 + 0.5) / self.count as f32 - 0.5)
    }

    /// Painted louvres sit proud of the damp backing. Hinges loosen and
    /// individual slats disappear before the frame loses its purchase.
    pub fn shutters(&self, m: &mut Canvas, wall: &Wall, p: Vec3, key: u64) {
        let rot = wall.b.rot;
        for side in [-1., 1.] {
            let id = hash(key ^ if side > 0. { 79 } else { 122 });
            if rot > 0.41 + 0.47 * sample(id) {
                continue;
            }
            let angle = 0.04 + sample(id ^ 391).powi(5) * (0.56 + rot * 0.95);
            let hinge = p + vec3((self.width * 0.5 + 0.073) * side, 0., 0.082);
            let paint = wall.front.paint.lerp(ink(0x866347), rot * 0.65);
            for y in [-0.61, 0.61] {
                m.ledge(
                    Metal,
                    hinge + vec3(0., y, -0.039),
                    vec3(0.063, 0.089, 0.105),
                    wall.front.iron,
                );
            }
            m.local(hinge, Quat::from_rotation_y(-side * angle), |m| {
                let center = Vec3::X * (side * 0.204);
                m.block(Stone, center, vec3(0.408, self.height, 0.06), paint * 0.48);
                for dir in [-1., 1.] {
                    let stile = center + vec3(dir * 0.179, 0., 0.034);
                    m.front(Stone, stile, 0.05, self.height, paint * 1.14);
                }
                for j in 0..14 {
                    if rot * 0.59 > sample(id ^ (j + 144)) + 0.012 {
                        continue;
                    }
                    let y = (j as f32 - 6.5) * 0.126;
                    let at = center + vec3(0., y, 0.056);
                    m.gradient(
                        Stone,
                        points(at, Vec3::X * 0.31, vec3(0., 0.106, -0.048)),
                        [paint * 1.28, paint * 1.28, paint * 0.82, paint * 0.82],
                    );
                }
                for y in [-0.87, 0., 0.87] {
                    m.front(
                        Stone,
                        center + vec3(0., y, 0.084),
                        0.396,
                        0.079,
                        paint * 1.31,
                    );
                }
            });
        }
    }

    // Cracks and patches must stay on masonry even when seen from the side.
    pub fn solid(&self, p: Vec3, radius: Vec3) -> bool {
        p.y - radius.y > self.base
            && p.x.abs() + radius.x < self.span * 0.5
            && ((p.y % F - CENTER).abs() > self.height * 0.5 + radius.y
                || (0..self.count)
                    .all(|i| (p.x - self.center(i)).abs() > self.width * 0.5 + radius.x))
    }

    pub fn masonry(&self, m: &mut Canvas, wall: &Wall, floor: f32) {
        let f = wall.front;
        let b = wall.b;
        let top = b.levels as f32 * F;
        let center = floor + CENTER;
        let bot = center - self.height * 0.5;
        let head = center + self.height * 0.5;
        let shell =
            f.shell * (0.62 + (center - self.base) / (top - self.base) * (0.4 - 0.12 * b.spall));
        let band = |m: &mut Canvas, left: f32, right: f32, low: f32, high: f32, shade: [f32; 4]| {
            m.gradient(
                f.material,
                points(
                    vec3((left + right) * 0.5, (low + high) * 0.5, 0.),
                    Vec3::X * (right - left),
                    Vec3::Y * (high - low),
                ),
                shade.map(|v| shell * v),
            );
        };
        let edge = self.span * 0.5;
        // Cast contact under the string course and accumulate water stains
        // beneath each sill. A single pier joins each pair of neighbours.
        let grime = (0.16 + b.damp * 0.34 + b.spall * 0.25 + b.corrosion * 0.12).min(0.8);
        let foot = if floor == 0. {
            0.46 - grime * 0.28
        } else {
            0.94
        };
        let low = if floor == 0. {
            masonry::plinth(m, wall)
        } else {
            floor
        };
        band(
            m,
            -edge,
            edge,
            head,
            floor + F,
            [0.87, 0.91, 0.48 - grime * 0.25, 0.54],
        );
        let mut left = -edge;
        for i in 0..self.count {
            let x = self.center(i);
            let right = x - self.width * 0.5;
            let mut rng = Rng(hash(wall.key ^ (floor as u64 * 77 + i)));
            let wet = grime * rng.range(0.35, 0.84);
            band(m, left, right, bot, head, [0.98, 0.85, 0.79, 0.89]);
            band(m, left, right, low, bot, [foot, foot, 0.85, 0.98]);
            left = x + self.width * 0.5;
            // Rain runs down from either end of the sill. Concentrate it
            // into two unequal streaks and feather them towards the ground.
            let a = right + rng.range(0.045, 0.16);
            let z = left - rng.range(0.05, 0.23);
            let dark = (0.46 - 0.48 * wet).max(0.12);
            let light = 0.68 - 0.18 * wet;
            band(m, right, a, low, bot, [foot, foot - 0.29 * wet, dark, 0.5]);
            band(
                m,
                a,
                z,
                low,
                bot,
                [foot - 0.14 * wet, foot, light, light * 0.9],
            );
            band(
                m,
                z,
                left,
                low,
                bot,
                [foot, foot - 0.23 * wet, dark, light * 0.54],
            );
        }
        band(m, left, edge, bot, head, [0.98, 0.73, 0.65, 0.84]);
        band(m, left, edge, low, bot, [foot, foot * 0.72, 0.73, 0.98]);
    }

    pub fn draw(&self, m: &mut Canvas, wall: &Wall, p: Vec3, key: u64) {
        let b = wall.b;
        let f = wall.front;
        let w = self.width;
        let h = self.height;
        let broken = broken_sash(b, key);
        let glass = if broken {
            ink(0x252927)
        } else {
            rgb(
                &[0x586666, 0x45585c, 0x6d7976, 0x384949, 0x455763],
                hash(key),
            )
        };
        if wall.s.far() {
            m.front(Glass, p + Vec3::Z * 0.032, w, h, glass * 0.82);
            return;
        }

        let near = wall.s.near();
        let pivot = p + Vec3::Z * if near { -RECESS } else { 0.032 };
        let sash = sash_height(wall.l.style);
        let cross = pivot + vec3(0., h * sash, 0.042);
        let frame = f.frame.lerp(f.iron, b.rot * 0.7);
        m.front(Metal, cross, w, 0.076, frame);
        if !broken {
            m.front(Metal, pivot + Vec3::Z * 0.049, 0.059, h, frame);
        }
        if !near {
            m.front(
                Stone,
                p + Vec3::Z * 0.013,
                w + 0.23,
                h + 0.16,
                ink(0x333638),
            );
            m.gradient(
                Glass,
                points(pivot, Vec3::X * w, Vec3::Y * h),
                [glass * 0.36, glass * 0.57, glass * 1.32, glass * 1.61],
            );
            m.front(Stone, p + vec3(0., -h * 0.5, 0.061), w + 0.32, 0.12, f.trim);
            return;
        }

        // Side reveals narrow toward the sash, with ambient occlusion in
        // the recess. The stone head and projecting sill close top and bottom.
        let up = Vec3::Y * h * 0.5;
        for side in [-1., 1.] {
            let outer = p + Vec3::X * (w * 0.5 * side);
            let inner = outer - vec3(0.049 * side, 0., RECESS);
            let reveal = f.trim * 0.73;
            m.gradient(
                Stone,
                [
                    outer - up * side,
                    outer + up * side,
                    inner + up * side,
                    inner - up * side,
                ],
                [reveal, reveal * 0.89, reveal * 0.29, reveal * 0.39],
            );
            m.front(
                Stone,
                outer + vec3(0.044 * side, 0., 0.012),
                0.092,
                h,
                f.trim * 0.87,
            );
            m.front(
                Metal,
                inner + vec3(-0.031 * side, 0., 0.025),
                0.087,
                h,
                frame * 0.72,
            );
        }
        let ornate = matches!(wall.l.style, Style::Arcade | Style::Exchange | Style::Hotel);
        m.ledge(
            Stone,
            p + up + vec3(0., 0.079, -0.069),
            vec3(w + 0.33, 0.17, 0.39),
            f.trim * 0.92,
        );
        m.ledge(
            Stone,
            p - up - vec3(0., 0.061, 0.),
            vec3(w + 0.39, 0.135, 0.53),
            f.trim,
        );
        if ornate {
            m.ledge(
                Stone,
                p + up + vec3(0., 0.18, 0.104),
                vec3(w + 0.49, 0.077, 0.225),
                f.trim,
            );
        }
        if wall.l.style == Style::Foundry {
            for dx in [-0.25, 0.25] {
                m.front(Metal, pivot + vec3(w * dx, 0., 0.05), 0.055, h, frame);
            }
            m.front(Metal, pivot + vec3(0., -0.34, 0.045), w, 0.052, frame);
        }
        if broken {
            self.recess(m, pivot, room_depth(p), plaster(wall, key) * 0.61);
            self.shards(m, pivot, key);
        } else {
            self.panes(m, pivot, glass, wall, key, sash);
        }
    }

    /// Close street windows have interior depth cues even from below. A
    /// metal rail survives longer than the pleated material and blind.
    pub fn joinery(&self, m: &mut Canvas, wall: &Wall, p: Vec3, key: u64) {
        let b = wall.b;
        let w = self.width;
        let h = self.height;
        let center = p - Vec3::Z * RECESS;
        let broken = broken_sash(b, key);
        let paint = wall.front.frame.lerp(wall.front.iron, b.rot * 0.7);
        // Leading faces are already drawn with each sash. Return the
        // stiles and the underside of the rail into the glazed plane.
        let span = Vec3::X * w;
        let sash = sash_height(wall.l.style);
        let rail = center + vec3(0., h * sash - 0.038, 0.021);
        m.rect(Metal, rail, span, Vec3::Z * 0.042, paint * 0.68);
        m.rect(
            Metal,
            rail + Vec3::Y * 0.076,
            span,
            Vec3::NEG_Z * 0.042,
            paint,
        );
        if !broken {
            for side in [-1., 1.] {
                let edge = center + vec3(0.0295 * side, 0., 0.0245);
                m.rect(
                    Metal,
                    edge,
                    Vec3::NEG_Z * side * 0.049,
                    Vec3::Y * h,
                    paint * 0.81,
                );
            }
        }
        if (!furnished(wall, key) && !broken) || b.rot > 0.79 {
            return;
        }
        let linen = ink(0xd3b58f).lerp(ink(0x775a46), b.damp * 0.72);
        let metal = wall.front.iron;
        // A pendant, lampshade or the tarnished cable that once carried it.
        if sample(key ^ 673) > 0.43 {
            let hook = center
                + vec3(
                    (sample(key ^ 287) - 0.5) * w * 0.54,
                    h * 0.5 + 0.375 * 0.762 / room_depth(p),
                    -0.762,
                );
            let drop = hook - Vec3::Y * (0.53 + sample(key ^ 653) * 0.32);
            m.rect(
                Metal,
                (hook + drop) * 0.5,
                Vec3::X * 0.018,
                hook - drop,
                metal,
            );
            if b.rot < 0.33 + sample(key ^ 344) * 0.42 {
                m.tube(Stone, drop - Vec3::Y * 0.211, drop, 0.219, 0.087, 6, linen);
                m.tube(
                    Glass,
                    drop - Vec3::Y * 0.273,
                    drop - Vec3::Y * 0.158,
                    0.046,
                    0.064,
                    5,
                    linen * 0.57,
                );
            }
        } else {
            // Books left on the lower shelf. The volumes fade into the
            // shadow, then disappear individually as the room gets damp.
            let shelf = center + vec3(0., -h * 0.29, -0.62);
            m.ledge(Varnish, shelf, vec3(w * 0.74, 0.057, 0.26), ink(0x674a32));
            for side in [-1., 1.] {
                let foot = shelf + vec3(side * w * 0.31, -0.028, 0.);
                m.rect(
                    Metal,
                    foot - Vec3::Y * 0.34,
                    Vec3::X * 0.033,
                    Vec3::Y * 0.68,
                    metal,
                );
            }
            for i in 0..6 {
                let id = hash(key ^ (i + 1133));
                if sample(id) < b.rot {
                    continue;
                }
                let t = 0.103 * i as f32 - 0.276;
                let height = 0.18 + 0.13 * sample(id ^ 334);
                m.front(
                    Stone,
                    shelf + vec3(t, 0.027 + height * 0.5, 0.096),
                    0.095,
                    height,
                    rgb(&[0x785039, 0x484738, 0x937756, 0x554638], id),
                );
            }
        }
    }

    /// Back-wall furnishings and loose hinged lights only at street LOD.
    pub fn inset(&self, m: &mut Canvas, wall: &Wall, p: Vec3, key: u64) {
        let width = self.width;
        let height = self.height;
        let depth = room_depth(p);
        let center = p - Vec3::Z * RECESS;
        let broken = broken_sash(wall.b, key);
        let rear = center - Vec3::Z * depth;
        if broken || !furnished(wall, key) || sample(key ^ 893) < 0.63 {
            rooms::back_wall(m, wall, rear, width, key);
        }
        let corrosion = wall.b.weathering.connection.max(wall.b.corrosion);
        if !broken || corrosion > 0.5 + sample(key ^ 359) * 0.45 || sample(key ^ 698) > 0.77 {
            return;
        }
        let side = if sample(key ^ 45) < 0.5 { -1. } else { 1. };
        let reach = width * 0.5 - 0.086;
        let sash = sash_height(wall.l.style);
        let rise = height * (0.5 + sash) - 0.105;
        let pivot = center + vec3(side * reach, -height * 0.5 + rise * 0.5 + 0.041, 0.052);
        let angle = side * (0.27 + sample(key ^ 888) * 0.91);
        let trim = wall.front.frame.lerp(ink(0x684331), wall.b.rot);
        let rotation =
            Quat::from_rotation_y(angle) * Quat::from_rotation_z(side * corrosion * 0.29);
        m.local(pivot, rotation, |m| {
            for x in [0., -side * reach] {
                m.block(Varnish, Vec3::X * x, vec3(0.052, rise, 0.058), trim);
            }
            for y in [-0.5, 0.5] {
                m.block(
                    Varnish,
                    vec3(-side * reach * 0.5, y * rise, 0.),
                    vec3(reach, 0.067, 0.058),
                    trim * 0.86,
                );
            }
            m.ledge(
                Metal,
                vec3(-side * reach, 0., 0.055),
                vec3(0.058, 0.126, 0.079),
                wall.front.iron,
            );
        });
    }

    fn recess(&self, m: &mut Canvas, p: Vec3, depth: f32, color: Tone) {
        let dims = points(p, Vec3::X * self.width, Vec3::Y * self.height);
        // The reveal opens into a wider, taller room. Leave solid wall
        // between adjacent rooms, including the two perpendicular runs
        // of rooms where the façades turn the corner.
        let half = self.span / (2. * self.count as f32);
        let expand = (half - self.width * 0.5 - 0.082).min(0.46);
        let rear = points(
            p - Vec3::Z * depth,
            Vec3::X * (self.width + 2. * expand),
            Vec3::Y * (self.height + 0.75),
        );
        m.gradient(
            Render,
            rear,
            [color * 0.51, color * 0.71, color, color * 1.24],
        );
        for i in 0..4 {
            let j = (i + 1) % 4;
            m.gradient(
                Render,
                [dims[i], dims[j], rear[j], rear[i]],
                [color * 1.82, color * 1.51, color * 0.4, color * 0.57],
            );
        }
    }

    fn shards(&self, m: &mut Canvas, p: Vec3, key: u64) {
        let w = self.width;
        let h = self.height;
        let mut rng = Rng(hash(key ^ 5021));
        for edge in [-1., 1.] {
            let base = p + Vec3::Y * (edge * h * 0.5);
            let mut x = -0.5;
            for j in 0..4 {
                let right = if j == 3 {
                    0.5
                } else {
                    (j as f32 - 1.) * 0.25 + rng.range(-0.088, 0.088)
                };
                let point = rng.range(x, right) * w;
                let drop = rng.range(0.03, 0.41) * h;
                let tint = ink(0x657d80) * rng.range(0.48, 1.14);
                if rng.f() > 0.27 {
                    m.tri(
                        Glass,
                        base + Vec3::X * (right * w * edge),
                        base + Vec3::X * (x * w * edge),
                        base + vec3(point * edge, -drop * edge, 0.017),
                        tint,
                    );
                }
                x = right;
            }
        }
    }

    fn panes(&self, m: &mut Canvas, p: Vec3, glass: Tone, wall: &Wall, key: u64, sash: f32) {
        let w = self.width;
        let h = self.height;
        let room = sample(key ^ 893);
        let plaster = plaster(wall, key);
        let depth = room_depth(p);
        self.recess(m, p, depth, plaster * 0.51);
        if !furnished(wall, key) {
            glazing(m, Pane, p, w, h, sash, glass, key);
            return;
        }
        let linen = rgb(
            &[0xbda47f, 0x978a77, 0xd6caaf, 0x877469, 0x82a3a4],
            hash(key ^ 706),
        ) * (0.95 - wall.b.damp * 0.31);
        let top = p + vec3(0., h * 0.5, -0.073);
        if room < 0.33 {
            let drop = sample(key ^ 832) * h * 0.67 + 0.24;
            m.gradient(
                Stone,
                points(top - Vec3::Y * drop * 0.5, Vec3::X * w, Vec3::Y * drop),
                [linen, linen * 0.74, linen * 0.31, linen * 0.48],
            );
            m.front(Stone, top - vec3(0., drop, -0.01), w, 0.041, linen * 0.54);
            for i in 1..=4 {
                let y = drop * i as f32 / 5.;
                m.front(Stone, top + vec3(0., -y, 0.007), w, 0.019, linen * 0.38);
            }
        } else if room < 0.63 {
            for side in [-1., 1.] {
                let width = w * (0.14 + sample(key ^ if side < 0. { 323 } else { 156 }) * 0.29);
                let edge = top + Vec3::X * ((w - width) * side - width) * 0.5;
                let step = Vec3::X * (width / 3.);
                let pleat = |i| edge + step * i as f32 + Vec3::Z * (i % 2) as f32 * 0.046;
                for i in 0..3 {
                    let a = pleat(i);
                    let b = pleat(i + 1);
                    let down = vec3(0.034 * side, h, 0.018);
                    let c = if i % 2 == 0 { linen * 0.49 } else { linen };
                    let d = if i % 2 == 0 { linen } else { linen * 0.51 };
                    m.gradient(
                        Stone,
                        [a - down, b - down, b, a],
                        [c, d, d * 0.51, c * 0.51],
                    );
                }
            }
        } else {
            // Half-open inner doors and a picture on the back wall.
            let side = if sample(key ^ 326) < 0.5 { -1. } else { 1. };
            let door = p + vec3(w * 0.23 * side, -h * 0.09, 0.012 - depth);
            m.front(Stone, door, w * 0.43, h * 0.82, ink(0x251e19));
            m.front(
                Stone,
                door + vec3(-w * 0.1 * side, 0., 0.031),
                w * 0.23,
                h * 0.82,
                plaster * 0.56,
            );
            let picture = p + vec3(-w * 0.23 * side, 0.09, 0.047 - depth);
            m.front(Stone, picture, w * 0.24, 0.49, linen * 0.53);
            m.front(
                Stone,
                picture + Vec3::Z * 0.018,
                w * 0.19,
                0.41,
                glass * 0.53,
            );
        }
        glazing(m, Pane, p, w, h, sash, glass, key);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Detail;
    use district::{DEFAULT_SEED, Timeline};

    #[test]
    fn terrace_shutters_lose_slats_and_frames_to_rot() {
        let history = Timeline::new(DEFAULT_SEED);
        let (index, l) = history
            .map
            .lots
            .iter()
            .enumerate()
            .find(|(_, l)| l.style == Style::Terrace)
            .unwrap();
        let count = |rot| {
            let mut b = history.now.buildings[index][0];
            b.rot = rot;
            let front = Front::new(l, b);
            let wall = Wall {
                l,
                b,
                front: &front,
                w: l.w,
                key: l.key,
                s: Scene {
                    block: l.block,
                    detail: Detail::Near,
                    map: &history.map,
                    state: &history.now,
                },
            };
            let grid = Grid::new(&wall, F);
            let mut m = Canvas::default();
            grid.shutters(&mut m, &wall, Vec3::ZERO, l.key);
            m.bake()
                .iter()
                .map(|(_, mesh)| mesh.count_vertices())
                .sum::<usize>()
        };
        let fresh = count(0.);
        assert!(fresh <= 280);
        assert!((1..fresh).contains(&count(0.40)));
        assert_eq!(count(1.), 0);
    }

    #[test]
    fn damage_keeps_clear_of_openings_and_each_window_has_a_bounded_cost() {
        let history = Timeline::new(DEFAULT_SEED);
        for (index, l) in history.map.lots.iter().enumerate() {
            let b = history.now.buildings[index][0];
            let front = Front::new(l, b);
            let wall = Wall {
                l,
                b,
                front: &front,
                w: l.w,
                key: l.key,
                s: Scene {
                    block: l.block,
                    detail: Detail::Near,
                    map: &history.map,
                    state: &history.now,
                },
            };
            let grid = Grid::new(&wall, F);
            let mid = vec3(grid.center(0), F + CENTER, 0.);
            let radius = Vec3::splat(0.08);
            let edge = mid + Vec3::X * (grid.width * 0.5);
            assert!(!grid.solid(mid, radius));
            assert!(!grid.solid(edge + Vec3::X * 0.05, radius));
            assert!(grid.solid(edge + Vec3::X * 0.11, radius));
            assert!(!grid.solid(mid - Vec3::Y * F, radius));
            let mut mesh = Canvas::default();
            grid.masonry(&mut mesh, &wall, F);
            for i in 0..grid.count {
                grid.draw(&mut mesh, &wall, vec3(grid.center(i), mid.y, 0.), l.key ^ i);
            }
            let vertices: usize = mesh.bake().iter().map(|(_, m)| m.count_vertices()).sum();
            assert!(vertices <= 180 * grid.count as usize);
        }
    }
}
