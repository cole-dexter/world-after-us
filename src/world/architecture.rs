//! Party walls, four independent structural bays, shop interiors, street fronts
//! and roof silhouettes. Every detail is local to a wall, with +Z looking out.
mod envelope;
mod interiors;
mod masonry;
mod rooftops;
mod rooms;
mod sections;
mod shopfronts;
mod windows;
use super::{
    Scene, debris,
    letters::lettering,
    mesh::{Finish::*, *},
};
use bevy::{math::vec3, prelude::*};
use district::{Bay, CURB_M, FLOOR_M as F, Lot, Style, hash, sample, sign};
use std::f32::consts::{FRAC_PI_2, TAU};

struct Front {
    shell: Tone,
    trim: Tone,
    paint: Tone,
    frame: Tone,
    iron: Tone,
    material: Finish,
    store: &'static str,
}
impl Front {
    fn new(lot: &Lot, b: Bay) -> Self {
        use Style::*;
        let i = lot.key;
        let (wall, paint, store) = match lot.style {
            Exchange => (0xd6b889, 0x3e7068, "EXCHANGE"),
            Cinema => (0xead8af, 0xa43e2e, "ORIEL"),
            Hotel => (0xc68d69, 0x1c6366, "MARIS"),
            Market => (0xc8b593, 0x376252, "MARKET"),
            _ => {
                let colors: &[u32] = match lot.style {
                    Tenement => &[0xaf6550, 0xb16b50, 0x8a5042, 0xc27d5a, 0xa1846f, 0x935447],
                    Foundry => &[0x975347, 0xcb8c63, 0x805f4b],
                    Arcade => &[0xe4c185, 0xd5ab77, 0xe9dbbf, 0xcd9882],
                    _ => &[0x99afa8, 0xdeb278, 0xb4b9af, 0xc99074, 0xe2c296, 0x9dabb5],
                };
                let arts = [
                    (0x365654, "LARK"),
                    (0x915345, "COFFEE"),
                    (0x295365, "POST"),
                    (0x626d49, "GARDEN"),
                    (0xa34833, "BOOKS"),
                    (0x246e75, "MIRA"),
                    (0x34424d, "MERCER"),
                    (0x9d6c35, "STUDIO"),
                    (0x324f46, "JUNIPER"),
                    (0x3d5b72, "RECORDS"),
                    (0x9d553c, "CAFE"),
                ];
                let (a, n) = match (lot.block, lot.corner) {
                    (9, 3) => (0x227371, "BAKERY"),
                    (9, 1) => (0x874728, "BOOKS"),
                    _ => arts[(hash(i) % arts.len() as u64) as usize],
                };
                (colors[(i % colors.len() as u64) as usize], a, n)
            }
        };
        let shell = ink(wall).lerp(ink(0x75644e), b.spall * 0.61 + b.crack * 0.18);
        let material = match lot.style {
            Tenement | Foundry => Brick,
            Exchange | Arcade => Ashlar,
            Cinema | Terrace | Market | Hotel => Render,
        };
        let paint = ink(paint).lerp(ink(0x8e795e), b.rot * 0.72);
        let iron = ink(0x304147).lerp(ink(0x964828), b.corrosion);
        let trim = ink(0xe4d9c3).lerp(ink(0x877058), b.spall * 0.84 + b.damp * 0.19);
        let frame = if i & 4 == 0 {
            ink(0xebe2c8) * 0.84
        } else {
            iron
        };
        Self {
            shell,
            trim,
            iron,
            paint,
            frame,
            material,
            store,
        }
    }
}

pub(crate) fn reflectance(lot: &Lot, bay: Bay) -> Vec3 {
    Front::new(lot, bay).shell
}

pub fn build(m: &mut Canvas, s: Scene) {
    for (id, l) in s
        .map
        .lots
        .iter()
        .enumerate()
        .filter(|(_, l)| l.block == s.block)
    {
        let bays = s.state.buildings[id];
        for (k, b) in bays.into_iter().enumerate() {
            let [cx, cz] = l.bay_center(k);
            let front = Front::new(l, b);
            let datum = if s.state.version >= district::STRATA {
                district::terrace_m(l.x) - b.frame.settlement_m
            } else {
                0.
            };
            m.local(vec3(cx, CURB_M + datum, cz), Quat::IDENTITY, |m| {
                if b.levels > 0
                    && s.state.version >= district::STRATA
                    && (datum != 0. || b.frame.settlement_m > 0.)
                {
                    // A level sill on sloping ground needs a continuous plinth.
                    m.block(
                        Stone,
                        vec3(0., -0.25, 0.),
                        vec3(l.w - 0.03, 0.51, l.d - 0.03),
                        ink(0x66635b),
                    );
                }
                let h = b.levels as f32 * F;
                let width = Vec3::new(l.w, 0., l.d);
                if b.levels > 0 {
                    m.ground(Stone, vec3(0., h, 0.), l.w, l.d, ink(0x787975));
                    m.ground(Stone, vec3(0., 0.015, 0.), l.w, l.d, ink(0x635b4f));
                    if s.near() {
                        m.rect(
                            Stone,
                            vec3(0., F - 0.08, 0.),
                            Vec3::X * l.w,
                            Vec3::Z * l.d,
                            ink(0x665841),
                        );
                        // Recessed shop corners close against a central service core.
                        m.block(
                            Stone,
                            vec3(0., F * 0.5, 0.),
                            vec3(l.w - 6.6, F, l.d - 6.6),
                            ink(0x5a4840),
                        );
                    }
                }
                for (bit, axis, w, depth) in [(1, Vec3::X, l.d, l.w), (2, Vec3::Z, l.w, l.d)] {
                    let outward = axis * sign(k, bit);
                    let street = (k & bit) == (l.corner & bit);
                    let outside = m.at(outward * (depth * 0.5 + 1.8));
                    let adjacent = s.map.sites[district::index(outside.x, outside.z)].lot;
                    let exposed = street || depth < 10. || adjacent.is_none();
                    let neighbor = bays[k ^ bit];
                    m.facing(outward * depth * 0.5, outward, |m| {
                        let wall = Wall {
                            s,
                            l,
                            b,
                            front: &front,
                            w,
                            key: l.key ^ (k as u64 * 169 + bit as u64 * 13),
                        };
                        if b.levels == 0 {
                            wall.ruin(m, s.state.ruins[id][k]);
                        } else if exposed {
                            wall.facade(m, street);
                        } else if let Some(adjacent) = adjacent {
                            let opposite = s.map.lots[adjacent].bay(outside.x, outside.z);
                            let other = s.state.buildings[adjacent][opposite].levels;
                            wall.party(m, other);
                        }
                    });
                    // Closing the new, exposed cross section is part of the
                    // support-graph topology, independent of the camera.
                    if b.levels > neighbor.levels {
                        m.facing(-outward * depth * 0.5, -outward, |m| {
                            let wall = Wall {
                                s,
                                l,
                                b,
                                front: &front,
                                w,
                                key: l.key ^ (k as u64 * 169 + bit as u64 * 13),
                            };
                            wall.cutaway(m, neighbor);
                        });
                    }
                }
                if b.levels > 0 {
                    roof(m, s, l, id, k, b, &front, width, h);
                }
            });
        }
    }
}

struct Wall<'a> {
    s: Scene<'a>,
    l: &'a Lot,
    b: Bay,
    front: &'a Front,
    w: f32,
    key: u64,
}

impl Wall<'_> {
    fn facade(&self, m: &mut Canvas, street: bool) {
        let Self {
            s,
            l,
            b,
            front: f,
            w,
            key,
        } = *self;
        let h = b.levels as f32 * F;
        let near = s.near();
        let far = s.far();
        let store = street && !matches!(l.style, Style::Foundry);
        let base = if store { F } else { 0. };
        if h > base && !near {
            let top = f.shell * (1.02 - 0.12 * b.spall);
            let foot = if store {
                base
            } else {
                masonry::plinth(m, self)
            };
            m.gradient(
                f.material,
                points(
                    vec3(0., (h + foot) * 0.5, 0.),
                    Vec3::X * w,
                    Vec3::Y * (h - foot),
                ),
                [f.shell * 0.62, f.shell * 0.62, top, top],
            );
        }
        if store {
            self.shop(m);
        }
        if !far {
            m.ledge(
                Stone,
                vec3(0., h - 0.18, 0.075),
                vec3(w, 0.23, 0.23),
                f.trim * 0.78,
            );
            m.ledge(Stone, vec3(0., h - 0.03, 0.12), vec3(w, 0.14, 0.42), f.trim);
            if near {
                m.ledge(
                    Stone,
                    vec3(0., h - 0.43, 0.035),
                    vec3(w, 0.085, 0.17),
                    f.trim * 0.86,
                );
                if matches!(l.style, Style::Arcade | Style::Hotel | Style::Exchange) {
                    for i in -6..=6 {
                        m.ledge(
                            Stone,
                            vec3(w * i as f32 / 13., h - 0.32, 0.15),
                            vec3(0.15, 0.23, 0.24),
                            f.trim,
                        );
                    }
                }
            }
        }
        let windows = windows::Grid::new(self, base);
        let ww = windows.width;
        for floor in u8::from(store)..b.levels {
            let y = F * floor as f32;
            if !far && floor != 0 {
                let heavy = floor == 1 || l.style == Style::Exchange || l.style == Style::Hotel;
                if near || heavy {
                    m.ledge(
                        Stone,
                        vec3(0., y, 0.065),
                        vec3(w, if heavy { 0.18 } else { 0.084 }, 0.16),
                        f.trim * 0.86,
                    );
                }
            }
            if near {
                windows.masonry(m, self, y);
            }
            for col in 0..windows.count {
                let k = key ^ (floor as u64 * 71 + col + 1);
                let x = windows.center(col);
                let y = y + windows::CENTER;
                windows.draw(m, self, vec3(x, y, 0.), k);
                if near && street {
                    let center = vec3(x, y, 0.);
                    if floor <= 2 {
                        windows.joinery(m, self, center, k);
                    }
                    if floor <= 3 {
                        windows.inset(m, self, center, k);
                    }
                    if matches!(l.style, Style::Arcade | Style::Exchange | Style::Hotel)
                        && (col == 1 || floor == 1)
                    {
                        masonry::pediment(
                            m,
                            self,
                            center + Vec3::Y * (windows.height * 0.5),
                            ww,
                            k,
                        );
                    }
                }
                if near && matches!(l.style, Style::Tenement | Style::Foundry) {
                    self.lintel(m, vec3(x, y + windows.height * 0.5 + 0.154, 0.), ww, k);
                }
                if far {
                    continue;
                }
                if street
                    && floor > 0
                    && matches!(l.style, Style::Terrace | Style::Hotel | Style::Arcade)
                    && (col == 1 || (l.style == Style::Hotel && floor % 2 == 1))
                    && b.spall < sample(k ^ 77)
                {
                    self.balcony(m, x, y - 1.22, ww + 0.88, k);
                }
                if near && street && l.style == Style::Terrace && col != 1 {
                    windows.shutters(m, self, vec3(x, y, 0.), k);
                }
            }
        }
        if far {
            return;
        }
        if matches!(l.style, Style::Cinema | Style::Exchange | Style::Arcade) {
            masonry::piers(m, self, base, h);
        }
        if l.style == Style::Cinema && h > base {
            shopfronts::fluting(m, self, base, h);
            if street {
                self.crown(m, h);
            }
        }
        if near {
            let x = w * 0.5 - 0.4;
            // Bounce light falls off in the angle between wall and paving.
            // Keep this narrow so the back edge dies within the building.
            m.shade(vec3(0., 0.027, 0.13), w * 1.47, 1.68, 0.46);
            m.shade(vec3(0., 0.029, 0.1), w * 1.57, 0.67, 0.59);
            if h > base {
                // Rain collects at the downpipe and leaks at the couplers.
                // The dark trace survives the iron itself.
                m.local(Vec3::ZERO, Quat::from_rotation_x(FRAC_PI_2), |m| {
                    m.shade(
                        vec3(x, 0.003, -(base + h) * 0.5),
                        0.69,
                        h - base,
                        0.44 + b.damp * 0.3 + b.corrosion * 0.17,
                    );
                    for j in u8::from(store)..b.levels {
                        let t = sample(key ^ (j as u64 + 704));
                        m.shade(
                            vec3(x - t * 0.08, 0.003, -(0.63 + j as f32 * F)),
                            0.2 + t * 0.32,
                            1.22,
                            0.23 + b.damp * 0.25 + t * b.corrosion * 0.43,
                        );
                    }
                });
            }
            if street {
                self.courses(m, base, h);
                if store && h > base {
                    self.service(m);
                }
            }
            self.drainage(m, x, h);
            if street && l.style == Style::Tenement && key.is_multiple_of(3) {
                self.escape(m);
            }
            self.weathering(m, &windows);
        }
        if b.ivy > 0.025 {
            super::botany::ivy(m, w, h, b.ivy, key, near);
        }
    }

    fn balcony(&self, m: &mut Canvas, x: f32, y: f32, w: f32, key: u64) {
        let f = self.front;
        m.ledge(Stone, vec3(x, y, 0.53), vec3(w, 0.15, 1.09), f.trim);
        let rail = |m: &mut Canvas, y: f32| {
            m.block(Metal, vec3(x, y, 1.03), vec3(w, 0.059, 0.061), f.iron)
        };
        rail(m, y + 0.97);
        let count = if self.s.near() { 10 } else { 4 };
        for i in 0..=count {
            let dx = w * (i as f32 / count as f32 - 0.5);
            m.front(Metal, vec3(x + dx, y + 0.5, 1.035), 0.044, 0.97, f.iron);
        }
        for sign in [-1., 1.] {
            m.block(
                Metal,
                vec3(x + sign * w * 0.5, y + 0.97, 0.52),
                vec3(0.065, 0.066, 1.07),
                f.iron,
            );
        }
        if self.s.near() {
            masonry::corbels(m, self, x, y, w, key);
            for side in [-1., 1.] {
                let edge = vec3(x + side * w * 0.5, y + 0.5, 0.);
                for j in 1..5 {
                    let p = edge + Vec3::Z * (0.205 * j as f32);
                    m.rect(Metal, p, Vec3::Z * 0.042, Vec3::Y * 0.94, f.iron);
                    m.rect(Metal, p, Vec3::NEG_Z * 0.042, Vec3::Y * 0.94, f.iron);
                }
            }
            rail(m, y + 0.24);
            if sample(key) > 0.47 {
                m.block(
                    Stone,
                    vec3(x - 0.24, y + 0.24, 0.73),
                    vec3(0.84, 0.32, 0.27),
                    ink(0xa25234),
                );
                for j in -3..=3 {
                    let a = vec3(x - 0.24 + j as f32 * 0.1, y + 0.35, 0.73);
                    m.rod(
                        Stone,
                        a,
                        a + vec3(
                            j as f32 * 0.055,
                            0.19 + sample(key ^ (j + 8) as u64) * 0.36,
                            0.1,
                        ),
                        0.018,
                        ink(0x635633),
                    );
                }
            }
        }
    }
    fn shop(&self, m: &mut Canvas) {
        let Self {
            s,
            l,
            b,
            front: f,
            w,
            key,
        } = *self;
        let cinema = l.style == Style::Cinema;
        let cream = ink(0xf7e5bb);
        let p = m.at(Vec3::ZERO) - vec3(l.x, CURB_M, l.z);
        let lead = (m.at(Vec3::X) - m.at(Vec3::ZERO)).dot(p) < 0.;
        let label = if lead {
            f.store
        } else {
            match f.store {
                "ORIEL" => "LAST LIGHT",
                "BAKERY" => "BREAD",
                "BOOKS" => "PAPER",
                "EXCHANGE" => "TIDE HALL",
                "MARIS" => "HOTEL",
                "MARKET" => "ARCADE",
                _ => "",
            }
        };
        if s.far() {
            m.front(Glass, vec3(0., 1.6, 0.), w, 3.2, ink(0x35403d));
            m.front(Stone, vec3(0., 3., 0.04), w, 0.72, f.paint);
            return;
        }
        m.ledge(
            if s.near() && b.rot < 0.59 {
                Varnish
            } else {
                Stone
            },
            vec3(0., F - 0.46, 0.13),
            vec3(w, 0.92, 0.58),
            f.paint,
        );
        m.ledge(
            Stone,
            vec3(0., F - 0.03, 0.185),
            vec3(w, 0.13, 0.76),
            f.trim,
        );
        m.ledge(
            Stone,
            vec3(0., 2.57, 0.13),
            vec3(w, 0.096, 0.63),
            f.trim * 0.68,
        );
        let sides = [-1., 1.];
        for d in sides {
            let x = d * (w * 0.5 - 0.32);
            // Recess the backing bed 42 mm to receive individually worn
            // stone courses, leaving the rear wall in the same position.
            let inset = if s.near() { 0.042 } else { 0. };
            m.block(
                Ashlar,
                vec3(x, 1.31, -0.47 - inset * 0.5),
                vec3(0.57, 2.62, 1.58 - inset),
                f.trim * if s.near() { 0.49 } else { 0.84 },
            );
            m.ledge(
                Stone,
                vec3(x, 0.35, 0.16),
                vec3(0.68, 0.7, 0.41),
                f.trim * 0.69,
            );
            if s.near() {
                m.ledge(Stone, vec3(x, 2.32, 0.12), vec3(0.68, 0.22, 0.57), f.trim);
                shopfronts::pier(m, self, x);
                // A pair of adjacent windows shares a pier. Number the left
                // post of each entrance once, in order along this frontage.
                if d < 0. {
                    let number = 12 + (l.key % 36) * 2 + if lead { 0 } else { 2 };
                    m.front(Stone, vec3(x, 1.51, 0.35), 0.38, 0.21, f.iron);
                    lettering(m, vec3(x, 1.51, 0.353), &number.to_string(), 0.101, cream);
                }
            }
        }
        let window = w * 0.5 - 1.44;
        let open = sample(key ^ 991) < 0.24 + b.rot * 0.59;
        if !s.near() {
            m.front(Glass, vec3(0., 1.25, 0.01), w - 0.55, 2.51, ink(0x354748));
        } else {
            rooms::passage(m, self);
            m.ground(
                Stone,
                vec3(0., interiors::FLOOR, -0.77),
                w - 0.6,
                2.02,
                f.trim * 0.41,
            );
            m.rect(
                Stone,
                vec3(0., 2.49, -0.93),
                Vec3::X * w,
                Vec3::Z * 2.,
                ink(0x382d26),
            );
            self.interior(m);
            m.ledge(
                Stone,
                vec3(0., 0.065, 0.19),
                vec3(1.62, 0.13, 0.72),
                f.trim * 0.7,
            );
            m.ledge(
                Stone,
                vec3(0., 0.19, -0.06),
                vec3(1.54, 0.18, 0.63),
                f.trim * 0.55,
            );
            for d in sides {
                let x = d * (window * 0.5 + 0.78);
                m.ledge(
                    Stone,
                    vec3(x, 0.27, -0.04),
                    vec3(window + 0.18, 0.54, 0.33),
                    f.paint * 0.88,
                );
                m.ledge(
                    Stone,
                    vec3(x, 0.53, 0.02),
                    vec3(window + 0.24, 0.09, 0.43),
                    f.trim,
                );
                for j in [-1., 0., 1.] {
                    m.ledge(
                        Stone,
                        vec3(x + j * window * 0.32, 0.28, 0.125),
                        vec3(window * 0.27, 0.31, 0.045),
                        f.paint * 1.22,
                    );
                }
                if sample((d + 1.) as u64 ^ key ^ 87) > b.crack * 0.92 {
                    windows::glazing(
                        m,
                        Pane,
                        vec3(x, 1.53, 0.005),
                        window + 0.07,
                        2.,
                        0.285,
                        ink(0x638385),
                        key ^ (d + 1.) as u64,
                    );
                    shopfronts::display(m, self, x, window);
                } else {
                    for h in 0..6 {
                        let a = vec3(x + (h as f32 / 6. - 0.5) * window, 0.58, 0.);
                        m.tri(
                            Glass,
                            a,
                            a + Vec3::X * (window * 0.15),
                            a + vec3(0.23, 0.37 * sample(key ^ h), 0.),
                            ink(0x769b9d),
                        );
                    }
                }
                for j in [-1., 0., 1.] {
                    m.block(
                        Metal,
                        vec3(x + j * window * 0.5, 1.57, 0.04),
                        vec3(0.084, 2.1, 0.13),
                        f.paint * 0.65,
                    );
                }
                m.block(
                    Stone,
                    vec3(x, 2.1, 0.05),
                    vec3(window, 0.087, 0.12),
                    f.paint * 0.74,
                );
                // Transom panes with a bevel below the crossbar.
                for j in [-0.34, -0.17, 0.17, 0.34] {
                    m.front(
                        Metal,
                        vec3(x + j * window, 2.315, 0.046),
                        0.037,
                        0.356,
                        f.paint * 0.73,
                    );
                }
                m.ledge(
                    Stone,
                    vec3(x, 2.046, 0.091),
                    vec3(window, 0.036, 0.051),
                    f.paint * 1.24,
                );
                m.ledge(
                    Stone,
                    vec3(d * 0.77, 1.31, -0.14),
                    vec3(0.118, 2.61, 0.58),
                    f.paint,
                );
            }
            m.local(
                vec3(-0.71, 0.22, -0.14),
                Quat::from_rotation_y(if open { 1.04 } else { 0. }),
                |m| {
                    m.block(Stone, vec3(0.7, 0.21, 0.), vec3(1.39, 0.42, 0.13), f.paint);
                    m.front(Pane, vec3(0.7, 1.29, 0.), 1.33, 1.85, ink(0x506265));
                    for dx in [0.06, 1.33] {
                        m.block(Stone, vec3(dx, 1.29, 0.), vec3(0.12, 1.92, 0.13), f.paint);
                    }
                    m.block(
                        Metal,
                        vec3(1.2, 1., 0.12),
                        vec3(0.047, 0.39, 0.09),
                        ink(0xb9904e),
                    );
                    m.block(Stone, vec3(0.7, 2.2, 0.), vec3(1.38, 0.13, 0.16), f.paint);
                    m.front(Stone, vec3(0.7, 1.37, 0.06), 0.61, 0.22, ink(0xdec997));
                    lettering(m, vec3(0.7, 1.37, 0.068), "CLOSED", 0.095, ink(0x402a21));
                },
            );
        }
        if cinema && b.corrosion < 0.8 {
            self.marquee(m, lead);
            let red = f.paint;
            m.block(Metal, vec3(0., 3.12, 1.16), vec3(w, 1.12, 2.48), red);
            m.front(Stone, vec3(0., 3.12, 2.416), w - 0.18, 0.81, cream);
            for d in sides {
                m.block(
                    Metal,
                    vec3(0., 3.12 + 0.51 * d, 1.2),
                    vec3(w, 0.085, 2.64),
                    cream * 0.78,
                );
            }
            lettering(
                m,
                vec3(0., 3.12, 2.432),
                if lead { "ORIEL" } else { "LAST LIGHT" },
                0.48,
                ink(0x372a20),
            );
            if s.near() {
                // Recessed channels around the changeable lettering.
                for side in sides {
                    m.ledge(
                        Metal,
                        vec3(0., 3.12 + side * 0.316, 2.43),
                        vec3(w - 0.15, 0.037, 0.079),
                        f.iron,
                    );
                    m.ledge(
                        Metal,
                        vec3(0., 3.12 + side * 0.464, 2.52),
                        vec3(w, 0.048, 0.16),
                        red * 1.42,
                    );
                }
                for j in 0..19 {
                    m.front(
                        Sign,
                        vec3((j as f32 - 9.) * w / 19., 2.755, 2.435),
                        0.063,
                        0.059,
                        ink(0xe9b451),
                    );
                }
            }
            if lead && b.levels == l.floors {
                let y = F + 3.1;
                m.block(Metal, vec3(3.45, y, 1.), vec3(0.41, 5.94, 1.95), red);
                for normal in [Vec3::X, Vec3::NEG_X] {
                    m.facing(vec3(3.45, y, 1.) + normal * 0.21, normal, |m| {
                        for d in sides {
                            m.front(Metal, vec3(d * 0.83, 0., 0.), 0.071, 5.65, cream);
                        }
                        for (j, ch) in ["O", "R", "I", "E", "L"].iter().enumerate() {
                            lettering(m, vec3(0., (2. - j as f32) * 1.08, 0.02), ch, 0.78, cream);
                        }
                    });
                }
            }
        } else {
            if s.near() {
                if f.store == "BAKERY" {
                    shopfronts::lamps(m, self);
                }
                // Fine, faded gilding inside the moulded fascia.
                let gilding = ink(0xedc37e).lerp(f.paint, b.rot.min(1.));
                for side in sides {
                    m.front(
                        Sign,
                        vec3(0., 3. + side * 0.305, 0.429),
                        w - 0.48,
                        0.022,
                        gilding,
                    );
                    m.front(
                        Sign,
                        vec3((w * 0.5 - 0.24) * side, 3., 0.429),
                        0.022,
                        0.61,
                        gilding,
                    );
                    m.ledge(
                        Stone,
                        vec3(0., 3. + side * 0.36, 0.42),
                        vec3(w, 0.052, 0.08),
                        f.paint * 1.31,
                    );
                }
            }
            if !label.is_empty() {
                // The signwriter's dark offset survives after the gold wears away.
                let p = vec3(0., 3., 0.434);
                if s.near() {
                    lettering(
                        m,
                        p + vec3(0.021, -0.023, -0.008),
                        label,
                        0.411,
                        f.paint * 0.28,
                    );
                }
                let face = cream.lerp(f.paint, (b.rot * 0.78 + b.damp * 0.14).min(1.));
                lettering(m, p, label, 0.411, face);
            }
            if (key % 5 < 3 || f.store == "BAKERY" || l.style == Style::Market) && b.rot < 0.7 {
                shopfronts::awning(m, self);
                for d in sides {
                    let x = d * (w * 0.5 - 0.52);
                    m.rod(
                        Metal,
                        vec3(x, 1.94, 0.24),
                        vec3(x, 2.25, 1.74),
                        0.022,
                        f.iron,
                    );
                }
            } else if s.near() && lead {
                m.rod(
                    Metal,
                    vec3(-2.94, 3.24, 0.27),
                    vec3(-2.94, 3.24, 1.83),
                    0.051,
                    f.iron,
                );
                m.block(
                    Stone,
                    vec3(-2.94, 2.8, 1.24),
                    vec3(0.13, 0.8, 1.07),
                    f.paint,
                );
                for normal in [Vec3::X, Vec3::NEG_X] {
                    m.facing(vec3(-2.94, 2.8, 1.24) + normal * 0.071, normal, |m| {
                        lettering(m, Vec3::ZERO, &f.store[..1], 0.49, cream);
                    });
                }
            }
        }
    }
    fn interior(&self, m: &mut Canvas) {
        let f = self.front;
        let mut rng = Rng(self.key);
        let wood = ink(0x8a563a).lerp(ink(0x514837), self.b.rot);
        let merchandise = [0x954536, 0x485758, 0xce9e62, 0x637260, 0xd3bc8c, 0x354755];
        for d in [-1., 1.] {
            let x = d * self.w * 0.28;
            m.rod(
                Metal,
                vec3(x, 2.52, -0.9),
                vec3(x, 2.06, -0.9),
                0.018,
                f.iron,
            );
            m.tube(
                Metal,
                vec3(x, 1.96, -0.9),
                vec3(x, 2.13, -0.9),
                0.25,
                0.057,
                10,
                f.paint * 1.65,
            );
            // The near display case and its stock share the life of the
            // shop joinery. A damp facade can lose them before the shell.
            if self.b.rot > 0.58 + 0.26 * sample(self.key ^ ((d + 1.) as u64 + 930)) {
                continue;
            }
            if matches!(f.store, "CAFE" | "COFFEE" | "MARIS") {
                interiors::tea_table(m, self, x);
                continue;
            }
            m.block(
                Stone,
                vec3(x, 0.54, -0.76),
                vec3(1.88, 1.04, 0.78),
                wood * 0.62,
            );
            m.block(
                Stone,
                vec3(x, 1.08, -0.76),
                vec3(2., 0.09, 0.89),
                wood * 1.4,
            );
            if matches!(f.store, "BAKERY" | "BOOKS" | "POST" | "RECORDS" | "MARKET") {
                interiors::pantry(m, self, x);
            } else {
                for j in 0..3 {
                    m.block(
                        Stone,
                        vec3(x, 0.87 + j as f32 * 0.43, -1.63),
                        vec3(2.55, 0.064, 0.44),
                        wood,
                    );
                    for k in 0..6 {
                        let a = vec3(x + (k as f32 - 2.5) * 0.36, 1.055 + j as f32 * 0.43, -1.59);
                        m.block(
                            Stone,
                            a,
                            vec3(0.29, rng.range(0.22, 0.36), 0.25),
                            rgb(&merchandise, rng.0),
                        );
                    }
                }
            }
            if shopfronts::counter(m, self, x, &mut rng) {
                continue;
            }
            for j in -2..=2 {
                let a = vec3(x + j as f32 * 0.315, 1.13, -0.74);
                if self.l.style == Style::Cinema {
                    m.block(Stone, a + Vec3::Y * 0.22, vec3(0.18, 0.43, 0.18), f.paint);
                } else {
                    m.tube(
                        Stone,
                        a,
                        a + Vec3::Y * rng.range(0.12, 0.31),
                        0.095,
                        0.123,
                        8,
                        rgb(&merchandise, rng.0),
                    );
                }
            }
        }
    }

    fn escape(&self, m: &mut Canvas) {
        for level in 1..self.b.levels {
            let y = level as f32 * F + 0.19;
            let c = self.front.iron;
            m.ledge(Metal, vec3(0., y, 0.71), vec3(4., 0.13, 1.4), c);
            m.block(Metal, vec3(0., y + 1., 1.37), vec3(4., 0.065, 0.065), c);
            for j in -8..=8 {
                m.front(Metal, vec3(j as f32 * 0.246, y + 0.51, 1.38), 0.034, 1., c);
            }
            if level + 1 < self.b.levels {
                for z in [1.5, 2.07] {
                    m.rod(Metal, vec3(-1.8, y, z), vec3(1.8, y + F, z), 0.061, c);
                    m.rod(
                        Metal,
                        vec3(-1.8, y + 0.87, z),
                        vec3(1.8, y + F + 0.87, z),
                        0.028,
                        c,
                    );
                }
                for j in 0..17 {
                    let t = j as f32 / 17.;
                    m.block(
                        Metal,
                        vec3(t * 3.6 - 1.8, y + t * F, 1.79),
                        vec3(0.23, 0.047, 0.62),
                        c,
                    );
                }
            }
        }
    }
    fn weathering(&self, m: &mut Canvas, windows: &windows::Grid) {
        // The original envelope fixes each defect in place as upper floors
        // fall away. Seeding each defect separately also keeps crack growth
        // from moving the areas of missing render.
        let original = self.l.floors as f32 * F;
        let h = self.b.levels as f32 * F;
        for j in 0..(self.b.crack * 33.) as u64 {
            let mut rng = Rng(hash(self.key ^ (101 + j)));
            let mut p = vec3(
                rng.range(-0.42, 0.42) * self.w,
                rng.range(0.2, original),
                0.009,
            );
            if p.y > h {
                continue;
            }
            let main = rng.range(-0.22, 0.22);
            for i in 0..6 {
                let q = p + vec3(rng.range(-0.105, 0.105) + main, -rng.range(0.11, 0.34), 0.);
                if !windows.solid((p + q) * 0.5, (q - p).abs() * 0.5 + Vec3::splat(0.024)) {
                    break;
                }
                let width = (0.009 + self.b.crack * 0.029) * (1. - 0.128 * i as f32);
                m.rect(
                    Stone,
                    (p + q) * 0.5,
                    q - p,
                    Vec3::Z.cross(q - p).normalize() * width,
                    ink(0x3c352b),
                );
                p = q;
            }
        }
        let along = m.at(Vec3::X) - m.at(Vec3::ZERO);
        for j in 0..(self.b.spall * 32.) as u64 {
            let mut rng = Rng(hash(self.key ^ (312 + j)));
            let a = vec3(
                rng.range(-0.43, 0.43) * self.w,
                rng.range(0.46, original - 0.25),
                rng.range(0.0045, 0.007),
            );
            let radius = rng.range(0.15, 0.55);
            if a.y + radius > h || !windows.solid(a, Vec3::splat(radius)) {
                continue;
            }
            // Grow outwards from a fixed centre, with undercut edges and a
            // darker lip. World coordinates preserve the hidden brick courses.
            let r = radius * (0.39 + 0.61 * self.b.spall);
            let color = ink(0x935946) * rng.range(0.68, 1.09);
            let mut prev = [a + vec3(-0.24, -1., 0.) * r, a + vec3(0.1, -1., 0.) * r];
            for i in 1..=6 {
                let y = i as f32 / 3. - 1.;
                let w = 1. - 0.77 * y * y;
                let next = [
                    a + vec3(-rng.range(0.47, 1.) * w, y, 0.) * r,
                    a + vec3(rng.range(0.41, 1.) * w, y, 0.) * r,
                ];
                let q = [prev[0], prev[1], next[1], next[0]];
                let uv = q.map(|p| {
                    let world = m.at(p);
                    Vec2::new(along.dot(world), -world.y) / 1.44
                });
                let tone = if i == 6 { color * 0.42 } else { color };
                m.square(
                    Brick,
                    q,
                    [Vec3::Z; 4],
                    uv,
                    [color * 0.68, color, tone, tone * 0.68],
                );
                // A brittle shell lifts from the substrate. The broken
                // edge casts its own shadow over the exposed brick. Keep
                // every point inside the original opening clearance test.
                let lip = |p: Vec3| a + (p - a) * 0.86 + Vec3::Z * (0.008 + 0.029 * self.b.spall);
                let trim = self.front.shell.lerp(ink(0xc8b896), 0.32);
                let mut peel = |u: Vec3, v: Vec3| {
                    m.gradient(
                        Render,
                        [u, v, lip(v), lip(u)],
                        [trim * 0.58, trim * 0.69, trim * 0.93, trim],
                    );
                    m.quad(Stone, [lip(u), lip(v), v, u], trim * 0.34);
                };
                peel(prev[1], next[1]);
                peel(next[0], prev[0]);
                if i == 1 {
                    peel(prev[0], prev[1]);
                }
                if i == 6 {
                    peel(next[1], next[0]);
                }
                prev = next;
            }
        }
    }
    fn ruin(&self, m: &mut Canvas, ruin: district::Ruin) {
        // Keep the same foundation cuts across detail levels and ages. The
        // weaker joints separate first, then even the original wall line is
        // obscured by scattered chips and the local soil cover.
        for j in 0..6 {
            let key = hash(self.key ^ (j + 357));
            let mut rng = Rng(key);
            let x = self.w * ((j as f32 + 0.5) / 6. - 0.5);
            let foot = vec3(x, 0., -0.07);
            let world = m.at(foot);
            let site = self.s.state.remains[district::index(world.x, world.z)];
            let original = rng.range(0.17, 1.79);
            let wear = (ruin.disintegration * (1. + 0.23 * site.breakup)).min(1.);
            let burial = 0.001 * ruin.burial_mm.max(site.cover_mm * wear);
            let exposed = original * (1. - wear).powi(2) - burial;
            let tint = self.front.shell.lerp(ink(0x756b54), wear);
            if original >= 0.43 && wear < rng.range(0.24, 0.53) && exposed > 0.21 {
                if self.s.far() && exposed < 0.56 {
                    continue;
                }
                let width = self.w / 6. * (1. - wear * 0.83);
                let depth = 0.38 * (1. - wear * 0.7);
                let mut head = points(
                    foot + Vec3::Y * exposed,
                    Vec3::X * width,
                    Vec3::NEG_Z * depth,
                );
                let base = points(foot, Vec3::X * width, Vec3::NEG_Z * depth);
                for corner in &mut head {
                    corner.y *= rng.range(0.65, 1.);
                    corner.x += wear * rng.range(-0.11, 0.11);
                }
                for i in 0..4 {
                    let next = (i + 1) % 4;
                    m.gradient(
                        Brick,
                        [base[i], base[next], head[next], head[i]],
                        [tint * 0.52, tint * 0.52, tint, tint],
                    );
                }
                m.quad(Stone, head, tint * 0.79);
                if self.s.near() {
                    masonry::crest(m, head, key, tint, wear);
                }
                let steel = 0.022 * (1. - 2. * wear) - site.loss_mm * 0.001;
                if self.s.near() && steel > 0.004 {
                    m.rod(
                        Metal,
                        foot + Vec3::Y * (exposed * 0.61),
                        foot + vec3(0.08, exposed + rng.range(0.12, 0.49) * (1. - wear), 0.),
                        steel,
                        self.front.iron,
                    );
                }
            } else if !self.s.far() {
                // Occasional harder inclusions weather out of the mortar.
                // Even these are small stones rather than standing masonry.
                let tough = sample(key ^ 674).powi(28);
                let size = (exposed * 0.41)
                    .min(0.32)
                    .max(0.158 * tough - burial * 0.095);
                if size < 0.045 || (!self.s.near() && size < 0.19) {
                    continue;
                }
                let mut at = foot + vec3(rng.range(-0.39, 0.39), 0., rng.range(-0.87, 0.21));
                if self.s.state.version >= district::STRATA {
                    let q = m.at(at);
                    at.y = self.s.state.land.elevation(q.x, q.z) - (q.y - CURB_M);
                }
                debris::mineral(m, at, size, key, tint);
                if self.s.near() && size > 0.13 {
                    let offset = vec3(0.37, 0., rng.range(-0.47, 0.27));
                    debris::mineral(m, at + offset, size * 0.49, key ^ 433, tint * 0.85);
                }
            }
        }
    }
}

fn roof(
    m: &mut Canvas,
    s: Scene,
    l: &Lot,
    id: usize,
    k: usize,
    b: Bay,
    f: &Front,
    width: Vec3,
    h: f32,
) {
    let key = hash(l.key ^ (330 + k as u64));
    let mut rng = Rng(key);
    m.local(Vec3::Y * h, Quat::IDENTITY, |m| {
        let sx = sign(k, 1);
        let sz = sign(k, 2);
        if b.levels < l.floors {
            // The newly opened slab has an exposed edge and a column
            // cage. Date them from this bay's most recent floor loss.
            let site = l.roof[k];
            let wear = s
                .state
                .failures
                .iter()
                .rfind(|e| e.lot == id && e.bay == k)
                .map_or(0., |e| debris::exposure(s.state, e, site));
            let steel = 0.045 * (1. - wear * 1.68) - 0.001 * s.state.remains[site].loss_mm * wear;
            for j in 0..7 {
                let t = (j as f32 + 0.5) / 7. - 0.5;
                let height = rng.range(0.18, 1.93) * (1. - wear).powi(2);
                let side = vec3(t * l.w, 0., sz * (l.d * 0.5 - 0.19));
                if height > 0.29 {
                    m.block(
                        Brick,
                        side + Vec3::Y * (height * 0.5),
                        vec3(l.w / 7. * (1. - wear), height, 0.4 * (1. - wear)),
                        f.shell,
                    );
                } else if height > 0.046 && s.near() {
                    debris::mineral(m, side, height, key ^ j, f.shell);
                }
                // Consume the same samples irrespective of visibility.
                let p = vec3(sx * (l.w * 0.5 - 0.22), 0., t * l.d);
                let q = p + vec3(rng.range(-0.2, 0.18), rng.range(0.4, 1.68), 0.) * (1. - wear);
                if !s.far() && steel > 0.005 {
                    m.rod(Metal, p, q, steel, f.iron);
                    m.rod(
                        Metal,
                        q,
                        q + vec3(0.25, 0.27, 0.) * (1. - wear),
                        steel * 0.85,
                        f.iron,
                    );
                }
            }
        } else {
            if !s.far() {
                m.block(
                    Stone,
                    vec3(sx * (width.x * 0.5 - 0.13), 0.25, 0.),
                    vec3(0.24, 0.5, width.z),
                    f.trim * 0.84,
                );
                m.block(
                    Stone,
                    vec3(0., 0.25, sz * (width.z * 0.5 - 0.13)),
                    vec3(width.x, 0.5, 0.24),
                    f.trim * 0.82,
                );
            }
            if l.style == Style::Exchange && k == l.corner {
                tower(m, f, s.far());
            } else if matches!(l.style, Style::Market | Style::Foundry | Style::Terrace) {
                // Half of a zinc or clay pitched roof on each bay.
                let tint = if l.style == Style::Terrace {
                    ink(0x994d3a)
                } else {
                    ink(0x567679)
                };
                let tint = tint.lerp(ink(0x794935), b.corrosion * 0.67);
                let eave = vec3(0., 0.3, sz * (l.d * 0.5 + 0.12));
                let ridge = vec3(0., 2.66, -sz * l.d * 0.5);
                let clay = l.style == Style::Terrace;
                let span = Vec3::X * (l.w * sz);
                if clay && s.near() {
                    rooftops::pantiles(m, span, eave, ridge, tint, key);
                } else {
                    m.rect(
                        if clay { Stone } else { Metal },
                        (eave + ridge) * 0.5,
                        span,
                        ridge - eave,
                        tint,
                    );
                }
                let x = Vec3::X * l.w * 0.5 * sx;
                let mid = vec3(x.x, 0., ridge.z);
                if sx * sz > 0. {
                    m.tri(Stone, eave + x, mid, ridge + x, f.shell);
                } else {
                    m.tri(Stone, eave + x, ridge + x, mid, f.shell);
                }
                if !s.far() {
                    m.rod(
                        Metal,
                        ridge - Vec3::X * l.w * 0.5,
                        ridge + Vec3::X * l.w * 0.5,
                        0.085,
                        tint * 0.89,
                    );
                    if !clay {
                        for i in -4..=4 {
                            let delta = vec3(l.w * i as f32 / 9., 0.03, 0.);
                            m.rod(Metal, eave + delta, ridge + delta, 0.048, tint * 0.76);
                        }
                    }
                    m.block(
                        Brick,
                        vec3(2.18, 1.91, 0.),
                        vec3(0.98, 3.82, 0.72),
                        ink(0x925646),
                    );
                    m.block(Stone, vec3(2.18, 3.89, 0.), vec3(1.17, 0.16, 0.93), f.trim);
                    for dx in [-0.21, 0.21] {
                        let p = vec3(2.18 + dx, 3.96, 0.);
                        m.tube(Brick, p, p + Vec3::Y * 0.53, 0.17, 0.15, 8, ink(0xbf7854));
                        if s.near() {
                            m.tube(
                                Brick,
                                p + Vec3::Y * 0.48,
                                p + Vec3::Y * 0.56,
                                0.18,
                                0.18,
                                8,
                                ink(0x98593b),
                            );
                            m.ground(Stone, p + Vec3::Y * 0.566, 0.226, 0.226, ink(0x252321));
                        }
                    }
                    if (key & 1) == 0 {
                        let slope = ridge - eave;
                        let dx = Vec3::X * 1.08 * sz;
                        let p = eave.lerp(ridge, 0.54) - Vec3::X * 1.68 + Vec3::Y * 0.078;
                        let dy = slope.normalize() * 1.34;
                        let glass = ink(0x455e65).lerp(ink(0x494942), b.damp * 0.6);
                        m.gradient(
                            Glass,
                            points(p, dx * 2., dy * 2.),
                            [glass * 0.6, glass * 0.65, glass * 1.63, glass * 1.24],
                        );
                        for j in -2..=2 {
                            let c = p + dx * (j as f32 * 0.5);
                            m.rod(Metal, c - dy, c + dy, 0.052, f.iron);
                        }
                        for j in [-1., 0., 1.] {
                            let c = p + dy * j;
                            m.rod(Metal, c - dx, c + dx, 0.058, f.iron);
                        }
                    }
                }
            } else if key.is_multiple_of(6) && l.floors > 3 {
                for x in [-1.12, 1.12] {
                    for z in [-1.12, 1.12] {
                        m.rod(Metal, vec3(x, 0., z), vec3(x, 2.4, z), 0.106, f.iron);
                        if !s.far() {
                            m.rod(Metal, vec3(x, 0., z), vec3(-x, 2.4, z), 0.053, f.iron);
                        }
                    }
                }
                m.tube(
                    Stone,
                    Vec3::Y * 2.,
                    Vec3::Y * 5.6,
                    1.81,
                    1.85,
                    16,
                    ink(0x936448),
                );
                for dy in [2.22, 3.91, 5.32] {
                    m.tube(
                        Metal,
                        Vec3::Y * dy,
                        Vec3::Y * (dy + 0.105),
                        1.89,
                        1.89,
                        16,
                        f.iron,
                    );
                }
                m.tube(
                    Metal,
                    Vec3::Y * 5.6,
                    Vec3::Y * 6.84,
                    2.03,
                    0.13,
                    16,
                    ink(0x446460),
                );
            } else {
                rooftops::terrace(m, s, l, k, b, f, key);
            }
        }
        let roof = s.state.cells[l.roof[k]];
        if roof.grass > 0.08 && !s.far() && b.levels < l.floors {
            for _ in 0..(roof.grass * 38.) as usize {
                let p = vec3(
                    rng.range(-0.48, 0.48) * l.w,
                    0.,
                    rng.range(-0.48, 0.48) * l.d,
                );
                super::botany::tuft(m, p, rng.range(0.44, 1.46), &mut rng, 1);
            }
        }
    });
}

fn tower(m: &mut Canvas, f: &Front, far: bool) {
    let patina = ink(0x47817b);
    let limestone = f.trim;
    m.block(Ashlar, Vec3::Y * 4.66, vec3(6.1, 9.32, 6.1), f.shell);
    for y in [0.58, 2.28, 8.77, 9.41] {
        m.block(Stone, Vec3::Y * y, vec3(6.65, 0.39, 6.65), limestone);
    }
    for n in 0..4 {
        m.local(
            Vec3::ZERO,
            Quat::from_rotation_y(n as f32 * FRAC_PI_2),
            |m| {
                let a = vec3(0., 5.57, 3.071);
                m.tube(Metal, a, a + Vec3::Z * 0.27, 2.43, 2.32, 28, f.iron);
                m.tube(
                    Stone,
                    a + Vec3::Z * 0.26,
                    a + Vec3::Z * 0.31,
                    2.16,
                    2.13,
                    28,
                    ink(0xf5e4bb),
                );
                for i in 0..12 {
                    let (sn, cs) = (TAU * i as f32 / 12.).sin_cos();
                    let q = vec3(cs, sn, 0.);
                    m.rect(
                        Metal,
                        a + q * 1.83 + Vec3::Z * 0.34,
                        q * 0.33,
                        Vec3::Z.cross(q) * 0.125,
                        f.iron,
                    );
                }
                if !far {
                    for i in 0..60 {
                        if i % 5 != 0 {
                            let (sn, cs) = (TAU * i as f32 / 60.).sin_cos();
                            let q = vec3(cs, sn, 0.);
                            m.rect(
                                Metal,
                                a + q * 1.95 + Vec3::Z * 0.34,
                                q * 0.113,
                                Vec3::Z.cross(q) * 0.042,
                                f.iron,
                            );
                        }
                    }
                    m.tube(
                        Metal,
                        a + Vec3::Z * 0.31,
                        a + Vec3::Z * 0.51,
                        0.206,
                        0.141,
                        12,
                        ink(0xbc8a49),
                    );
                }
                let center = a + Vec3::Z * 0.36;
                m.rod(Metal, center, center + vec3(0.91, -0.68, 0.), 0.102, f.iron);
                m.rod(Metal, center, center + vec3(-0.74, 1.48, 0.), 0.078, f.iron);
                m.block(
                    Stone,
                    vec3(2.87, 4.57, 3.13),
                    vec3(0.41, 8.74, 0.46),
                    limestone,
                );
                m.block(
                    Stone,
                    vec3(-2.87, 4.57, 3.13),
                    vec3(0.41, 8.74, 0.46),
                    limestone,
                );
                if !far {
                    for j in -4..=4 {
                        m.ledge(
                            Stone,
                            vec3(j as f32 * 0.64, 1.43, 3.09),
                            vec3(0.24, 1.33, 0.38),
                            f.trim,
                        );
                    }
                }
            },
        );
    }
    for (lo, hi, r0, r1) in [
        (9.6, 10.26, 4.48, 3.37),
        (10.26, 11.6, 3.37, 3.29),
        (11.6, 13.32, 3.35, 2.67),
        (13.32, 14.43, 2.67, 1.54),
        (14.43, 14.87, 1.54, 0.84),
        (14.87, 16.14, 0.84, 0.83),
        (16.14, 17.78, 1.03, 0.09),
        (17.78, 20.46, 0.11, 0.05),
    ] {
        m.tube(Metal, Vec3::Y * lo, Vec3::Y * hi, r0, r1, 16, patina);
        if !far && lo < 14.87 {
            for i in 0..16 {
                let (sn, cs) = (TAU * i as f32 / 16.).sin_cos();
                let out = vec3(cs, 0., sn);
                let start = out * r0 + Vec3::Y * lo;
                let end = out * r1 + Vec3::Y * hi;
                m.rod(Metal, start, end, 0.048, patina * 0.57);
            }
        }
    }
    m.rod(
        Metal,
        vec3(-1.42, 19.4, 0.),
        vec3(1.42, 19.4, 0.),
        0.065,
        ink(0xca9846),
    );
    m.tri(
        Metal,
        vec3(0., 20.4, 0.),
        vec3(0., 19.63, 0.),
        vec3(1.6, 20.01, 0.),
        ink(0xb95935),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Detail;
    use bevy::mesh::VertexAttributeValues;
    use district::{DEFAULT_SEED, District, Snapshot};

    #[test]
    fn weathered_bays_leave_only_low_mineral_traces_at_every_detail() {
        let map = District::new(DEFAULT_SEED);
        let mut state = Snapshot::fresh(&map);
        for bay in state.buildings.iter_mut().flatten() {
            bay.levels = 0;
        }
        let render = |state: &Snapshot, detail| {
            let mut canvas = Canvas::default();
            build(
                &mut canvas,
                Scene {
                    map: &map,
                    state,
                    block: 9,
                    detail,
                },
            );
            canvas.bake()
        };
        assert!(
            render(&state, Detail::Near)
                .iter()
                .any(|(finish, _)| *finish == Brick)
        );
        for ruin in state.ruins.iter_mut().flatten() {
            ruin.disintegration = 0.97;
            ruin.burial_mm = 170.;
        }
        for detail in [Detail::Near, Detail::Middle, Detail::Far] {
            for (finish, mesh) in render(&state, detail) {
                assert_eq!(finish, Stone);
                let Some(VertexAttributeValues::Float32x3(points)) =
                    mesh.attribute(Mesh::ATTRIBUTE_POSITION)
                else {
                    panic!("missing position data");
                };
                assert!(
                    points
                        .iter()
                        .all(|p| p[1] - state.land.elevation(p[0], p[2]) <= CURB_M + 0.14)
                );
            }
        }
    }
}
