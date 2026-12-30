//! Local +Z points toward the grille. Body sections share a belt line at
//! y = .79 m and an upper sill at .96 m. The door skin stops at the wheel
//! wells, so the wheels actually sit under the wings.
mod fascia;
use super::*;

const AXLES: [f32; 2] = [-1.29, 1.32];
const ARCH: f32 = 0.422;
const DARK: u32 = 0x191d20;

// Longitudinal offsets, half-width and shoulder height of the two
// pressings. The last 30 cm curl round the grille and rear apron. The
// witness points at the cabin, wheel openings and end plates are shared
// by both levels of detail. The long span from -1.59 to 1.19 is the car's
// passenger compartment, intentionally open above the belt line.
type Station = (f32, f32, f32);
const PROFILE: [Station; 17] = [
    (-2.106, 0.805, 0.846),
    (-2.099, 0.832, 0.872),
    (-2.073, 0.860, 0.897),
    (-2.030, 0.882, 0.917),
    (-1.972, 0.896, 0.932),
    (-1.896, 0.903, 0.942),
    (-1.810, 0.905, 0.949),
    (-1.590, 0.905, 0.960),
    (1.190, 0.905, 0.960),
    (1.465, 0.905, 0.942),
    (1.810, 0.905, 0.908),
    (1.896, 0.903, 0.896),
    (1.972, 0.896, 0.883),
    (2.030, 0.882, 0.869),
    (2.073, 0.860, 0.853),
    (2.099, 0.832, 0.836),
    (2.106, 0.805, 0.817),
];
const DISTANT: [Station; 8] = [
    PROFILE[0],
    PROFILE[3],
    PROFILE[6],
    PROFILE[7],
    PROFILE[8],
    PROFILE[10],
    PROFILE[13],
    PROFILE[16],
];

// Shared derivatives keep specular highlights intact across the stations,
// even as the spacing tightens at either end of the panel.
fn slope(stations: &[Station], i: usize) -> Vec2 {
    let a = stations[i.saturating_sub(1)];
    let b = stations[(i + 1).min(stations.len() - 1)];
    vec2(a.1 - b.1, a.2 - b.2) / (b.0 - a.0)
}

// Coordinates on the pressed steel are metres. The paint and corrosion
// scans tile at the same scale, independently of the panel tessellation.
#[derive(Copy, Clone)]
struct Coat {
    finish: Finish,
    tint: Tone,
    origin: Vec2,
}

impl Coat {
    fn sheet(
        self,
        m: &mut Canvas,
        p: [Vec3; 4],
        normals: [Vec3; 4],
        st: [Vec2; 4],
        shade: [f32; 4],
    ) {
        m.square(
            self.finish,
            p,
            normals,
            st.map(|v| v + self.origin),
            shade.map(|v| self.tint * v),
        );
    }
}

struct Car {
    age: f32,
    growth: f32,
    rubber: f32,
    glazing: f32,
    near: bool,
    key: u64,
    paint: Tone,
    chrome: Tone,
    glass: Tone,
}

pub(super) fn build(
    m: &mut Canvas,
    age: f32,
    growth: f32,
    near: bool,
    key: u64,
    rubber: f32,
    glazing: f32,
) {
    let color = rgb(
        &[0x9a4333, 0x355965, 0xd9c9a2, 0xaa8151, 0x527666, 0x4f5f69],
        key,
    );
    let car = Car {
        age,
        growth,
        rubber,
        glazing,
        near,
        key,
        paint: color.lerp(ink(0x713c26), age * 0.76),
        chrome: ink(0xc1c2b9).lerp(ink(0x70432a), age),
        glass: ink(0x46616b).lerp(ink(0x292e2c), glazing),
    };
    m.shade(Vec3::Y * 0.047, 3.69, 6.47, 0.98);
    if near {
        for z in AXLES {
            for side in [-1., 1.] {
                m.shade(vec3(side * 0.8, 0.049, z), 0.88, 1.18, 0.86);
                m.shade(
                    vec3(side * 0.79, 0.014, z),
                    0.49,
                    0.46 + rubber * 0.42,
                    0.96,
                );
            }
        }
    }
    m.local(
        -Vec3::Y * fixtures::tyre_drop(car.rubber),
        Quat::IDENTITY,
        |m| {
            m.block(Stone, vec3(0., 0.49, 0.), vec3(1.25, 0.58, 3.89), ink(DARK));
            if near {
                car.chassis(m);
            }
            car.body(m);
            car.cabin(m);
            for d in [-1., 1.] {
                m.facing(Vec3::Z * 2.106 * d, Vec3::Z * d, |m| car.lamps(m, d > 0.));
                m.facing(Vec3::ZERO, Vec3::X * d, |m| {
                    for z in AXLES {
                        car.wheel(m, -d * z);
                    }
                    if near {
                        car.doors(m, d);
                    }
                });
            }
            if near && growth > 0.08 {
                let mut rng = Rng(key);
                for _ in 0..(growth * 43.) as usize {
                    let p = vec3(rng.range(-0.49, 0.49), 1.526, rng.range(-0.53, 0.17));
                    m.patch(Stone, p, vec2(0.22, 0.15), 10, rng.0, ink(0x575e30));
                    if rng.f() < 0.28 {
                        tuft(m, p, rng.range(0.11, 0.34), &mut rng, 1);
                    }
                }
                for _ in 0..(growth * 13.) as usize {
                    let p = vec3(rng.range(-0.68, 0.68), 0.974, 1.23);
                    tuft(m, p, rng.range(0.14, 0.37), &mut rng, 1);
                }
            }
        },
    );
}

/// A thin strip of seal or brightwork laid on the surface between two edges.
fn strip(m: &mut Canvas, a: Vec3, b: Vec3, width: Vec3, c: Tone) {
    m.rect(Metal, (a + b) * 0.5, b - a, width, c);
}

impl Car {
    fn chassis(&self, m: &mut Canvas) {
        let iron = ink(0x282624).lerp(ink(0x793b1e), self.age);
        for z in AXLES {
            m.rod(
                Metal,
                vec3(-0.711, 0.34, z),
                vec3(0.711, 0.34, z),
                0.064,
                iron,
            );
            for d in [-1., 1.] {
                m.rod(
                    Metal,
                    vec3(0.697 * d, 0.34, z),
                    vec3(0.543 * d, 0.683, z),
                    0.036,
                    iron,
                );
                for offset in [-1., 1.] {
                    m.rod(
                        Metal,
                        vec3(0.709 * d, 0.28, z),
                        vec3(0.502 * d, 0.194, z + offset * 0.229),
                        0.027,
                        iron,
                    );
                }
            }
        }
        for side in [-1., 1.] {
            m.block(
                Metal,
                vec3(0.507 * side, 0.202, 0.),
                vec3(0.111, 0.081, 3.84),
                iron,
            );
            // Inner skin provides a dark return through perforations.
            m.block(
                Metal,
                vec3(0.734 * side, 0.292, 0.),
                vec3(0.184, 0.111, 1.761),
                ink(DARK) * 0.57,
            );
        }
        if self.age < 0.73 + 0.15 * sample(self.key ^ 5911) {
            let outlet = vec3(-0.461, 0.236, -2.158);
            m.tube(
                Metal,
                outlet,
                outlet + Vec3::Z * 0.382,
                0.048,
                0.038,
                9,
                iron * 1.57,
            );
            m.tube(
                Metal,
                outlet - Vec3::Z * 0.002,
                outlet,
                0.039,
                0.039,
                9,
                ink(0x0b0d0a),
            );
        }
    }

    // Salt collects on lower seams. Every panel uses the same underlying
    // metal exposure, but each has a stable coating threshold.
    fn coat(&self, panel: u64, threshold: f32) -> Coat {
        let bare = self.age > threshold + 0.17 * sample(hash(self.key ^ panel));
        let (finish, tint) = if bare {
            (Oxide, Vec3::splat(0.92 - self.age * 0.24))
        } else {
            (Enamel, self.paint)
        };
        Coat {
            finish,
            tint,
            origin: vec2(sample(self.key ^ 174), sample(self.key ^ 951)),
        }
    }

    fn body(&self, m: &mut Canvas) {
        let paint = self.paint;
        let sections = if self.near {
            PROFILE.as_slice()
        } else {
            DISTANT.as_slice()
        };
        // A shallow crown on the hood and trunk rolls the highlight
        // between the two shut lines. One continuous scan across the car.
        for (index, ends) in sections.windows(2).enumerate() {
            if ends[0].0 < 0. && ends[1].0 > 0. {
                continue;
            }
            let lid = self.coat(if ends[0].0 < 0. { 121 } else { 122 }, 0.57);
            let spans: &[f32] = if self.near {
                &[
                    -1., -0.85, -0.73, -0.69, -0.57, 0., 0.57, 0.69, 0.73, 0.85, 1.,
                ]
            } else {
                &[-1., 0., 1.]
            };
            let point = |i: usize, t: f32| {
                let (z, width, h) = ends[i];
                let edge = width - 0.19;
                let falloff = (2.106_f32 - z.abs()).min(0.25) * 4.;
                let rib = if t.abs() == 0.69 { 0.008 } else { 0. };
                let sag = (self.age - 0.62).max(0.) * 0.077 * (1. - t * t);
                let crown = (0.028 - sag) * (1. - t * t) + rib;
                vec3(edge * t, h + falloff * crown, z)
            };
            let normal = |i: usize, t: f32| {
                let crease = if t.abs() == 0.73 {
                    0.132 * t.signum()
                } else {
                    0.
                };
                vec3(0.09 * t + crease, 1., slope(sections, index + i).y).normalize()
            };
            for span in spans.windows(2) {
                let (a, b) = (span[0], span[1]);
                let p = [point(1, a), point(1, b), point(0, b), point(0, a)];
                lid.sheet(
                    m,
                    p,
                    [normal(1, a), normal(1, b), normal(0, b), normal(0, a)],
                    p.map(|v| v.xz()),
                    [1.; 4],
                );
            }
        }
        for side in [-1., 1.] {
            let panel = if side > 0. { 10 } else { 20 };
            let shoulder = self.coat(panel, 0.64);
            let section = |(z, w, h): (f32, f32, f32)| {
                let p = |x, y| vec3(side * x, y, z);
                let rise = h - 0.79;
                [
                    p(w - 0.061, 0.235),
                    p(w, 0.34),
                    p(w, 0.79),
                    p(w + 0.004, 0.79 + rise * 0.3),
                    p(w - 0.012, 0.79 + rise * 0.66),
                    p(w - 0.063, h),
                    p(w - 0.19, h),
                ]
            };
            let tint = [0.33, 0.61, 1.03, 1.17, 1.23, 1.11, 1.];
            let normal = |i: usize| {
                let angle = [-0.48_f32, -0.10, 0.09, 0.137, 0.62, 1.31, FRAC_PI_2][i];
                vec3(side * angle.cos(), angle.sin(), 0.)
            };
            for (index, ends) in sections.windows(2).enumerate() {
                let a_id = usize::from(side > 0.);
                let b_id = 1 - a_id;
                let a = section(ends[a_id]);
                let b = section(ends[b_id]);
                let cabin = ends[0].0 < 0. && ends[1].0 > 0.;
                let gradient = [slope(sections, index), slope(sections, index + 1)];
                for i in 0..6 {
                    if (i < 2 && ends[0].0 >= -1.81 && ends[1].0 <= 1.81) || (cabin && i >= 5) {
                        continue;
                    }
                    let p = [a[i], b[i], b[i + 1], a[i + 1]];
                    let smooth = |id: usize, j| {
                        let n = normal(j);
                        let offset = vec2(n.x.abs(), n.y.max(0.)).dot(gradient[id]);
                        n.with_z(offset).normalize()
                    };
                    let uv = p.map(|v| vec2(-side * v.z, -v.y + (v.x.abs() - 0.905).min(0.)));
                    shoulder.sheet(
                        m,
                        p,
                        [
                            smooth(a_id, i),
                            smooth(b_id, i),
                            smooth(b_id, i + 1),
                            smooth(a_id, i + 1),
                        ],
                        uv,
                        [tint[i], tint[i], tint[i + 1], tint[i + 1]],
                    );
                }
                if self.near && !cabin {
                    let lift = Vec3::Y * 0.003;
                    strip(
                        m,
                        b[6] + lift,
                        a[6] + lift,
                        Vec3::X * (0.009 * side),
                        paint * 0.22,
                    );
                }
            }
            // Side panels meet at the B-pillar. The gentle roll of the door
            // skins is carried by the normals on either side of the crease.
            for (left, right, id) in [
                (-1.81, AXLES[0] - ARCH, 1),
                (AXLES[0] + ARCH, -0.261, 2),
                (-0.261, AXLES[1] - ARCH, 3),
                (AXLES[1] + ARCH, 1.81, 4),
            ] {
                let p = |z, y, x| vec3(x * side, y, z);
                let (a, b) = if side > 0. {
                    (right, left)
                } else {
                    (left, right)
                };
                let low = self.coat(panel + 5, 0.20);
                let door = self.coat(panel + id, 0.49);
                let n = |slope| vec3(side, slope, 0.).normalize();
                for (coat, y, h, x, lo, hi, lower, upper_slope) in [
                    (low, 0.235, 0.34, 0.844, 0.33, 0.61, -0.56, -0.32),
                    (door, 0.34, 0.689, 0.905, 0.61, 0.93, -0.13, 0.08),
                    (door, 0.689, 0.79, 0.905, 0.93, 1.03, -0.05, 0.09),
                ] {
                    let q = [p(a, y, x), p(b, y, x), p(b, h, 0.905), p(a, h, 0.905)];
                    if self.near && y == 0.235 && self.age > 0.3 && (id == 2 || id == 3) {
                        // Salt and trapped moisture eat upward from the sill
                        // seam. Erode the lip, preserving the inner channel.
                        let mut previous = q[0];
                        let mut top = q[3];
                        let key = hash(self.key ^ (panel + id));
                        for r in 1..=12 {
                            let t = r as f32 / 12.;
                            let cut = (self.age - 0.3 - sample(key ^ r) * 0.42).max(0.);
                            let upper = q[3].lerp(q[2], t);
                            let next = q[0].lerp(q[1], t).lerp(upper, cut * 1.29);
                            let strip = [previous, next, upper, top];
                            coat.sheet(
                                m,
                                strip,
                                [n(lower), n(lower), n(upper_slope), n(upper_slope)],
                                strip.map(|v| vec2(-side * v.z, -v.y)),
                                [lo, lo, hi, hi],
                            );
                            previous = next;
                            top = upper;
                        }
                        continue;
                    }
                    coat.sheet(
                        m,
                        q,
                        [n(lower), n(lower), n(upper_slope), n(upper_slope)],
                        q.map(|v| vec2(-side * v.z, -v.y)),
                        [lo, lo, hi, hi],
                    );
                }
            }
        }
    }

    // In side view the local +Z axis now points outward.
    fn wheel(&self, m: &mut Canvas, x: f32) {
        let dark = ink(DARK);
        let steps = if self.near { 18 } else { 6 };
        let panel = if x < 0. { 38 } else { 40 };
        let lip = self.coat(panel, 0.15);
        let wing = self.coat(panel + 1, 0.36);
        let arch = |i: usize, r, depth| {
            let (s, c) = (i as f32 * PI / steps as f32).sin_cos();
            vec3(x + c * r, 0.34 + s * r, depth)
        };
        for i in 0..steps {
            let a = arch(i + 1, ARCH, 0.905);
            let b = arch(i, ARCH, 0.905);
            let c = arch(i, 0.381, 0.926);
            let d = arch(i + 1, 0.381, 0.926);
            let shade = |p: Vec3| 0.61 + 0.42 * (p.y - 0.34) / 0.45;
            let uv = |p: Vec3| vec2(p.x, -p.y);
            let normal = |p: Vec3| vec3(0., 0.49 * (p.y - 0.606), 1.).normalize();
            let q = [a, b, b.with_y(0.79), a.with_y(0.79)];
            wing.sheet(m, q, q.map(normal), q.map(uv), q.map(shade));
            let rolled = |p: Vec3| vec3(p.x - x, p.y - 0.34, 0.83).normalize();
            let edge = [d, c, b, a];
            lip.sheet(
                m,
                edge,
                [rolled(d), rolled(c), normal(b), normal(a)],
                edge.map(uv),
                [shade(d) * 1.15, shade(c) * 1.15, shade(b), shade(a)],
            );
            if self.near {
                m.quad(Metal, [d.with_z(0.61), c.with_z(0.61), c, d], dark * 0.4);
            }
        }
        // Return the folded arch to the rocker instead of ending it in air.
        for side in [-1., 1.] {
            let inner = vec3(x + side * 0.381, 0.34, 0.926);
            let outer = vec3(x + side * ARCH, 0.34, 0.905);
            let (a, b) = if side > 0. {
                (inner, outer)
            } else {
                (outer, inner)
            };
            let q = [a - vec3(0., 0.105, 0.061), b - vec3(0., 0.105, 0.061), b, a];
            lip.sheet(
                m,
                q,
                [vec3(side * 0.4, -0.43, 0.81).normalize(); 4],
                q.map(|v| vec2(v.x, -v.y)),
                [0.3, 0.3, 0.61, 0.61],
            );
        }
        let axle = vec3(x, 0.34, 0.);
        if !self.near {
            m.tube(
                Metal,
                axle.with_z(0.67),
                axle.with_z(0.895),
                0.34,
                0.34,
                10,
                dark,
            );
            m.tube(
                Metal,
                axle.with_z(0.892),
                axle.with_z(0.906),
                0.19,
                0.17,
                8,
                self.chrome * 0.68,
            );
            return;
        }
        // The scanned tyre is 0.60 m across, with a 0.1653 m bead
        // radius. The rim overlaps this opening by 12 mm at our scale.
        m.tyre(
            axle.with_z(0.775),
            0.34,
            0.244,
            1. - 0.38 * self.rubber,
            fixtures::tyre_drop(self.rubber),
        );
        let rim = self.chrome;
        lathe(
            m,
            axle,
            24,
            (0.20, 0.657),
            &[
                (0.20, 0.884, Metal, rim * 0.27),
                (0.195, 0.901, Metal, rim * 1.22),
                (0.182, 0.899, Metal, rim * 0.86),
                (0.171, 0.873, Metal, rim * 0.37),
                (0.154, 0.874, Metal, rim * 0.57),
                (0.097, 0.877, Metal, rim * 0.69),
                (0.078, 0.899, Metal, rim * 0.81),
                (0.043, 0.902, Metal, rim * 0.81),
                (0.035, 0.914, Glass, rim),
                (0., 0.916, Metal, rim * 0.58),
            ],
        );
        for i in 0..12 {
            let (s, c) = (i as f32 * TAU / 12.).sin_cos();
            let dir = vec3(c, s, 0.);
            let across = vec3(-s, c, 0.);
            let vent = axle.with_z(0.879) + dir * 0.136;
            m.rect(Metal, vent, dir * 0.048, across * 0.037, rim * 0.36);
            m.rect(
                Metal,
                vent + Vec3::Z * 0.002,
                dir * 0.041,
                across * 0.031,
                dark * 0.48,
            );
            if i % 3 == 0 {
                let bolt = axle.with_z(0.903) + dir * 0.058;
                m.rect(Metal, bolt, dir * 0.026, across * 0.026, dark);
                m.tube(
                    Metal,
                    bolt,
                    bolt + Vec3::Z * 0.012,
                    0.012,
                    0.009,
                    6,
                    rim * 0.59,
                );
                m.rect(
                    Metal,
                    bolt + Vec3::Z * 0.012,
                    dir * 0.014,
                    across * 0.014,
                    rim,
                );
            }
        }
    }

    // Rounded, pressed housing, rolled black edge and recessed silvering.
    // The driver's side and passenger side reflect toward the rear (-Z of car).
    fn mirror(&self, m: &mut Canvas) {
        let shell = self.coat(33, 0.64);
        let rim = ink(DARK);
        const N: usize = 20;
        let outline = |i: usize, scale: f32, depth| {
            let (sn, cs) = (i as f32 * TAU / N as f32).sin_cos();
            let corner = |v: f32| v.signum() * v.abs().sqrt();
            vec3(
                0.108 * scale * corner(cs),
                0.063 * scale * corner(sn),
                depth,
            )
        };
        for i in 0..N {
            let pair = |w, z| [outline(i, w, z), outline((i + 1) % N, w, z)];
            let [mut a, mut b] = pair(0.39, -0.062);
            m.tri(shell.finish, Vec3::Z * -0.063, b, a, shell.tint);
            for (radius, z) in [(0.76, -0.051), (0.94, -0.032), (1., -0.012), (1., 0.015)] {
                let [c, d] = pair(radius, z);
                let p = [a, b, d, c];
                let normals = p.map(|v| {
                    let x = (v.x / 0.108).powi(3);
                    let y = 1.71 * (v.y / 0.063).powi(3);
                    vec3(x, y, (v.z + 0.002) / 0.048).normalize()
                });
                shell.sheet(m, p, normals, p.map(|v| vec2(v.x - v.z, -v.y)), [1.; 4]);
                (a, b) = (c, d);
            }
            for (radius, z, f, color) in [
                (1., 0.023, Metal, self.chrome),
                (0.98, 0.039, Metal, rim),
                (0.86, 0.04, Metal, rim),
                (0.85, 0.034, Metal, rim * 0.43),
            ] {
                let [c, d] = pair(radius, z);
                m.quad(f, [a, b, d, c], color);
                (a, b) = (c, d);
            }
            m.tri(Glass, Vec3::Z * 0.036, a, b, self.glass * 1.63);
        }
    }

    fn cabin(&self, m: &mut Canvas) {
        // Some cars have a longer estate roof. The underlying chassis,
        // street placement and collision hull are identical.
        let rear = if self.key % 5 == 1 { -1.37 } else { -0.95 };
        let cap = self.coat(32, 0.73);
        let roof = [
            (-0.725, 1.45),
            (-0.684, 1.493),
            (-0.57, 1.52),
            (0., 1.525),
            (0.57, 1.52),
            (0.684, 1.493),
            (0.725, 1.45),
        ];
        let lining = ink(0x393633);
        let dark = ink(DARK);
        // The header and rear rail curve down to the windscreen seals.
        // Keep the same narrow contact strips at the A and C pillars on
        // both meshes. The cabin ceiling sits 12 mm below the outer skin.
        let ring = |point: (f32, f32), u: f32| {
            let t = (u - 0.5).abs() * 2.;
            let crown = 1. - 0.93 * t.powi(6);
            vec3(
                point.0,
                1.45 + (point.1 - 1.45) * crown,
                rear + (0.53 - rear) * u,
            )
        };
        let stations: &[f32] = if self.near {
            &[
                0., 0.016, 0.053, 0.122, 0.284, 0.5, 0.716, 0.878, 0.947, 0.984, 1.,
            ]
        } else {
            &[0., 0.122, 0.5, 0.878, 1.]
        };
        for p in roof.windows(2) {
            let normal = |v: Vec3| {
                let corner = (v.x.abs() - 0.57).max(0.) * 6.5;
                let t = 2. * (v.z - rear) / (0.53 - rear) - 1.;
                vec3(
                    v.x * 0.046 + v.x.signum() * corner * corner,
                    1.,
                    t.powi(5) * 0.53,
                )
                .normalize()
            };
            for step in stations.windows(2) {
                let q = [
                    ring(p[0], step[1]),
                    ring(p[1], step[1]),
                    ring(p[1], step[0]),
                    ring(p[0], step[0]),
                ];
                cap.sheet(m, q, q.map(normal), q.map(|v| v.xz()), [1.; 4]);
            }
            if self.near {
                let a = vec3(p[0].0, p[0].1 - 0.012, rear + 0.063);
                let b = vec3(p[1].0, p[1].1 - 0.012, rear + 0.063);
                m.quad(Stone, [a, b, b.with_z(0.467), a.with_z(0.467)], lining);
            }
            for (u, d) in [(1., 1.), (0., -1.)] {
                let a = ring(p[0], u);
                let b = ring(p[1], u);
                let (l, r) = if d > 0. { (a, b) } else { (b, a) };
                let bottom = l.with_y(1.45);
                m.tri(cap.finish, bottom, r.with_y(1.45), r, cap.tint);
                m.tri(cap.finish, bottom, r, l, cap.tint);
            }
        }
        for d in [-1., 1.] {
            m.facing(Vec3::ZERO, Vec3::Z * d, |m| {
                let (base, top) = if d > 0. { (1.19, 0.53) } else { (1.59, -rear) };
                let point = |u: f32, t: f32| {
                    vec3(
                        u * (0.842 - 0.117 * t),
                        0.96 + 0.49 * t,
                        base + t * (top - base),
                    )
                };
                let screen = |s, t| [point(-1., s), point(1., s), point(1., t), point(-1., t)];
                m.quad(Metal, screen(0., 0.055), dark);
                m.quad(cap.finish, screen(0.94, 1.), cap.tint);
                let fractured = self.glazing
                    > (if d > 0. { 0.81 } else { 0.57 })
                        + 0.19 * sample(self.key ^ if d > 0. { 7323 } else { 5192 });
                self.window(m, screen(0.055, 0.94), fractured);
                if self.near {
                    if d > 0. && self.age < 0.89 {
                        for x in [-0.04, 0.85] {
                            let offset = vec3(0., 0.011, 0.019);
                            let tip = point(x - 0.34, 0.208) + offset;
                            m.rod(Metal, point(x, 0.034) + offset, tip, 0.009, dark);
                            m.rod(
                                Metal,
                                point(x - 0.64, 0.233) + offset,
                                point(x - 0.063, 0.185) + offset,
                                0.013,
                                dark,
                            );
                        }
                    } else if d < 0. && !fractured {
                        for i in 0..7 {
                            let y = 0.12 + i as f32 * 0.103;
                            m.front(
                                Metal,
                                point(0., y) - Vec3::Z * 0.007,
                                1.44 - y * 0.22,
                                0.004,
                                ink(0x613721),
                            );
                        }
                    }
                }
            });
            m.facing(Vec3::ZERO, Vec3::X * d, |m| {
                // Paint the front, centre and rear pillars between the windows.
                let point = |(lower, upper): (f32, f32), t: f32| {
                    vec3(
                        -d * (lower + (upper - lower) * t),
                        0.96 + 0.49 * t,
                        0.842 - 0.117 * t,
                    )
                };
                let cuts = [
                    (-1.59, rear),
                    (-1.344, rear + 0.103),
                    (-0.322, -0.366),
                    (-0.229, -0.262),
                    (1.087, 0.458),
                    (1.19, 0.53),
                ];
                let broken = self.glazing
                    > 0.44 + 0.39 * sample(self.key ^ if d > 0. { 8281 } else { 7226 });
                for (i, p) in cuts.windows(2).enumerate() {
                    let (a, b) = if d > 0. { (p[1], p[0]) } else { (p[0], p[1]) };
                    let area = |s, t| [point(a, s), point(b, s), point(b, t), point(a, t)];
                    if i % 2 == 0 {
                        m.quad(
                            cap.finish,
                            area(0., 1.),
                            cap.tint * if i == 2 { 0.52 } else { 1. },
                        );
                    } else {
                        m.quad(cap.finish, area(0., 0.071), cap.tint);
                        m.quad(cap.finish, area(0.939, 1.), cap.tint);
                        let cracked = if i == 3 {
                            broken
                        } else {
                            self.glazing
                                > 0.54 + 0.4 * sample(self.key ^ if d > 0. { 1496 } else { 7033 })
                        };
                        self.window(m, area(0.071, 0.939), cracked);
                    }
                }
                if self.near {
                    let p = |z, y, x| vec3(-d * z, y, x);
                    m.rod(
                        Metal,
                        p(-1.53, 0.96, 0.849),
                        p(1.15, 0.96, 0.849),
                        0.013,
                        self.chrome,
                    );
                    m.rod(
                        Metal,
                        p(rear, 1.45, 0.73),
                        p(0.53, 1.45, 0.73),
                        0.012,
                        self.chrome * 0.8,
                    );
                    m.rod(
                        Metal,
                        p(0.86, 0.973, 0.831),
                        p(0.833, 1.047, 0.949),
                        0.023,
                        dark,
                    );
                    m.facing(p(0.833, 1.066, 0.976), Vec3::X * d, |m| self.mirror(m));
                }
            });
        }
        if self.near {
            m.block(
                Stone,
                vec3(0., 0.847, -0.2),
                vec3(1.68, 0.216, 2.8),
                dark * 0.6,
            );
            m.block(Stone, vec3(0., 0.96, 0.943), vec3(1.52, 0.092, 0.33), dark);
            let hub = vec3(-0.397, 1.008, 0.587);
            m.rod(Metal, hub, vec3(-0.397, 0.849, 0.85), 0.033, dark);
            m.local(hub, Quat::from_rotation_x(0.54), |m| {
                let rim = |i| {
                    let (s, c) = (i as f32 * TAU / 16.).sin_cos();
                    vec3(s, c, 0.) * 0.181
                };
                for i in 0..16 {
                    m.rod(Metal, rim(i), rim(i + 1), 0.014, dark);
                }
                for i in [4, 8, 12] {
                    m.rod(Metal, Vec3::ZERO, rim(i), 0.018, dark);
                }
                m.block(Metal, Vec3::ZERO, vec3(0.136, 0.086, 0.052), dark * 1.48);
            });
            m.block(
                Stone,
                vec3(0., 1.396, 0.527),
                vec3(0.245, 0.086, 0.04),
                dark,
            );
            m.block(
                Stone,
                vec3(0., 1.002, -1.037),
                vec3(1.383, 0.24, 0.23),
                lining,
            );
            for x in [-0.403, 0.403] {
                m.local(vec3(x, 1., -0.182), Quat::from_rotation_x(-0.186), |m| {
                    m.block(Stone, Vec3::ZERO, vec3(0.543, 0.34, 0.146), lining);
                    let cloth = lining.lerp(ink(0x9d7a51), self.glazing * 0.6);
                    for j in -3..=3 {
                        let mid = vec3(j as f32 * 0.051, 0.003, 0.075);
                        m.gradient(
                            Stone,
                            points(mid, Vec3::X * 0.047, Vec3::Y * 0.294),
                            [cloth * 0.79, cloth * 0.42, cloth, cloth * 1.34],
                        );
                    }
                    for side in [-1., 1.] {
                        m.tube(
                            Stone,
                            vec3(side * 0.245, -0.14, 0.052),
                            vec3(side * 0.224, 0.125, 0.042),
                            0.078,
                            0.061,
                            8,
                            lining * 1.28,
                        );
                        m.rod(
                            Metal,
                            vec3(side * 0.09, 0.157, 0.),
                            vec3(side * 0.09, 0.234, 0.),
                            0.009,
                            self.chrome,
                        );
                    }
                    m.block(Stone, Vec3::Y * 0.264, vec3(0.312, 0.132, 0.125), lining);
                });
            }
        }
    }

    fn window(&self, m: &mut Canvas, p: [Vec3; 4], broken: bool) {
        let glass = self.glass;
        if !self.near {
            if broken {
                m.quad(Stone, p, ink(0x1b1a19));
            } else {
                m.gradient(Glass, p, [0.24, 0.32, 1.2, 1.6].map(|v| glass * v));
            }
            return;
        }
        let center = p.into_iter().sum::<Vec3>() * 0.25;
        let n = (p[1] - p[0]).cross(p[3] - p[0]).normalize();
        let q = p.map(|v| v.lerp(center, 0.064) - n * 0.011);
        for i in 0..4 {
            let j = (i + 1) % 4;
            m.quad(Metal, [p[i], p[j], q[j], q[i]], ink(DARK));
        }
        if !broken {
            // Subtle curvature gives the side and windscreen reflections a
            // continuous sweep. Leave all four edges seated in the seal.
            let depth = if n.y > 0.4 { 0.029 } else { 0.013 };
            let at = |u: f32, v: f32| {
                let a = q[0].lerp(q[1], u);
                let b = q[3].lerp(q[2], u);
                let arch = (16. * depth) * u * v * (1. - u) * (1. - v);
                a.lerp(b, v) + n * arch
            };
            let normal = |u, v| {
                let horizontal = at(u + 0.01, v) - at(u - 0.01, v);
                let vertical = at(u, v + 0.01) - at(u, v - 0.01);
                horizontal.cross(vertical).normalize()
            };
            let tint = |u, v| glass * (0.49 + v * 1.61 + u * v * 0.29);
            let across = if n.y > 0.4 { 6 } else { 3 };
            for j in 0..across {
                let l = j as f32 / across as f32;
                let r = (j + 1) as f32 / across as f32;
                for k in 0..3 {
                    let low = k as f32 / 3.;
                    let high = (k + 1) as f32 / 3.;
                    let uv = [vec2(l, low), vec2(r, low), vec2(r, high), vec2(l, high)];
                    m.square(
                        Pane,
                        uv.map(|p| at(p.x, p.y)),
                        uv.map(|p| normal(p.x, p.y)),
                        uv.map(|p| p.with_y(1. - p.y)),
                        uv.map(|p| tint(p.x, p.y)),
                    );
                }
            }
            // Spider cracks radiate from the edge of the bead. The
            // impact location stays put as the branches lengthen.
            let cut = (self.glazing - 0.22).max(0.);
            if cut > 0. {
                let origin = vec2(0.175 + 0.65 * sample(self.key ^ 688), 0.045);
                for j in 0..6 {
                    let mut rng = Rng(self.key ^ (j + 421));
                    let mut previous = at(origin.x, origin.y) + n * 0.003;
                    let drift = rng.range(-0.37, 0.37);
                    for k in 1..=5 {
                        let t = cut * k as f32 / 5.;
                        let u = origin.x + drift * t + rng.range(-0.016, 0.016);
                        if !(0. ..=1.).contains(&u) {
                            break;
                        }
                        let v = origin.y + t * rng.range(0.54, 0.81);
                        let tip = at(u, v) + n * 0.003;
                        let across = n.cross(tip - previous).normalize_or_zero();
                        strip(m, previous, tip, across * 0.004, ink(0xb3b9b4));
                        previous = tip;
                    }
                }
            }
            return;
        }
        let mut rng = Rng(self.key ^ 4142);
        for j in 0..11 {
            let t = j as f32 / 11.;
            let a = q[0].lerp(q[1], t);
            let b = q[0].lerp(q[1], t + 1. / 11.);
            let tip = a.lerp(q[3].lerp(q[2], t), rng.range(0.04, 0.49));
            m.tri(Glass, a, b, tip, glass * 1.37);
            if rng.f() < self.growth {
                tuft(m, a, rng.range(0.16, 0.39), &mut rng, 1);
            }
        }
    }

    fn doors(&self, m: &mut Canvas, side: f32) {
        let p = |z, y, x| vec3(-side * z, y, x);
        let dark = ink(0x232122).lerp(ink(0x513123), self.age);
        for (bottom, mid, top) in [
            (-0.814, -0.937, -1.18),
            (-0.261, -0.258, -0.264),
            (0.86, 0.849, 0.974),
        ] {
            let seam = [
                p(bottom, 0.343, 0.908),
                p(mid, 0.628, 0.908),
                p(top, 0.79, 0.908),
                p(top, 0.842, 0.913),
                p(top, 0.902, 0.898),
                p(top, 0.956, 0.852),
            ];
            for pair in seam.windows(2) {
                strip(m, pair[0], pair[1], Vec3::NEG_X * 0.009, dark);
            }
        }
        for z in [-0.968, -0.094] {
            m.front(Metal, p(z, 0.816, 0.912), 0.191, 0.053, dark);
            for sign in [-1., 1.] {
                m.rod(
                    Metal,
                    p(z + 0.081 * sign, 0.827, 0.908),
                    p(z + 0.065 * sign, 0.83, 0.946),
                    0.015,
                    self.chrome * 0.72,
                );
            }
            m.rod(
                Metal,
                p(z - 0.073, 0.83, 0.946),
                p(z + 0.073, 0.83, 0.946),
                0.015,
                self.chrome,
            );
        }
        let lock = p(0.045, 0.811, 0.91);
        m.tube(
            Metal,
            lock,
            lock + Vec3::Z * 0.008,
            0.018,
            0.016,
            8,
            self.chrome,
        );
        m.front(Metal, lock + Vec3::Z * 0.01, 0.005, 0.019, dark);
        m.ledge(Metal, p(0.02, 0.34, 0.903), vec3(1.767, 0.058, 0.037), dark);
        m.front(
            Metal,
            p(0.02, 0.362, 0.924),
            1.77,
            0.012,
            self.chrome * 0.85,
        );
        for (left, right) in [(-1.774, -1.53), (-1.045, 1.079), (1.57, 1.77)] {
            let at = p((left + right) * 0.5, 0.705, 0.912);
            m.front(Metal, at, right - left, 0.041, dark);
            m.front(
                Metal,
                at + vec3(0., 0.009, 0.003),
                right - left,
                0.012,
                self.chrome,
            );
        }
        let indicator = p(1.765, 0.804, 0.918);
        m.ledge(
            Metal,
            indicator - Vec3::Z * 0.01,
            vec3(0.124, 0.067, 0.026),
            dark,
        );
        m.ledge(Glass, indicator, vec3(0.106, 0.055, 0.017), ink(0xe98931));
        for i in -3..=3 {
            m.front(
                Glass,
                indicator + vec3(i as f32 * 0.014, 0., 0.010),
                0.005,
                0.049,
                ink(0xffba53),
            );
        }
        if self.age > 0.12 {
            let mut rng = Rng(self.key ^ if side > 0. { 312 } else { 974 });
            for _ in 0..(self.age * 42.) as usize {
                let y = 0.412 + 0.32 * rng.f().powi(2);
                let center = vec3(rng.range(-0.79, 0.79), y, 0.909);
                corrosion(m, center, self.age, &mut rng);
            }
        }
    }

    // Sweep the chrome and the inset impact strip around the same corners.
    // The end fades into the steel wing behind the front edge of the lamp.
    fn bumper(&self, m: &mut Canvas) {
        let dark = ink(DARK);
        let trim = self.chrome;
        let profile = [
            (0.361, 0.047, trim * 0.25),
            (0.378, 0.101, trim * 0.43),
            (0.404, 0.111, trim),
            (0.407, 0.118, dark),
            (0.449, 0.118, dark),
            (0.453, 0.111, dark),
            (0.481, 0.106, trim),
            (0.495, 0.086, trim * 1.16),
            (0.495, 0.013, trim * 0.78),
        ];
        const STEPS: i32 = 8;
        let station = |i: i32| {
            let side = if i <= STEPS + 1 { -1. } else { 1. };
            let turn = if side < 0. {
                STEPS + 1 - i
            } else {
                i - STEPS - 2
            };
            let end = turn > STEPS;
            let angle = side * turn.min(STEPS) as f32 * FRAC_PI_2 / STEPS as f32;
            let (s, c) = angle.sin_cos();
            let center = vec3(side * 0.805, 0., if end { -0.259 } else { -0.038 });
            let normal = vec3(s, 0., c);
            (
                normal,
                profile.map(|(y, r, _)| {
                    center + normal * (r - if end { 0.022 } else { 0. }) + Vec3::Y * y
                }),
            )
        };
        let (mut na, mut a) = station(0);
        for j in 1..=STEPS * 2 + 3 {
            let (nb, b) = station(j);
            for i in 1..profile.len() {
                let dy = profile[i].0 - profile[i - 1].0;
                let dr = profile[i].1 - profile[i - 1].1;
                let normal = |n: Vec3| (n * dy - Vec3::Y * dr).normalize();
                let p = [a[i - 1], b[i - 1], b[i], a[i]];
                m.square(
                    Metal,
                    p,
                    [normal(na), normal(nb), normal(nb), normal(na)],
                    p.map(|v| vec2((v.x - v.z) * 0.57, -v.y * 0.57)),
                    [profile[i].2; 4],
                );
            }
            (na, a) = (nb, b);
        }
    }

    fn lamps(&self, m: &mut Canvas, front: bool) {
        let dark = ink(DARK);
        let chrome = self.chrome;
        let apron = self.coat(if front { 60 } else { 61 }, 0.39);
        let y = if front { 0.817 } else { 0.846 };
        if self.near {
            self.apron(m, apron, y);
            self.bumper(m);
        } else {
            m.front(
                apron.finish,
                vec3(0., (y + 0.277) * 0.5, 0.),
                1.61,
                y - 0.277,
                apron.tint,
            );
            m.block(
                Metal,
                vec3(0., 0.434, -0.032),
                vec3(1.794, 0.119, 0.222),
                chrome * 0.81,
            );
            m.front(Metal, vec3(0., 0.429, 0.082), 1.793, 0.046, dark);
        }
        m.front(Stone, vec3(0., 0.648, 0.008), 1.595, 0.246, dark);
        for side in [-1., 1.] {
            let p = vec3(side * 0.566, 0.65, 0.011);
            if self.near && front {
                self.headlight(m, p, side);
            } else {
                let lens = if front { ink(0xf7deb2) } else { ink(0xab2115) };
                m.gradient(
                    Glass,
                    points(p, Vec3::X * 0.306, Vec3::Y * 0.165),
                    [0.7, 0.56, 1.26, 1.14].map(|v| lens * v),
                );
            }
            if self.near {
                m.front(
                    Glass,
                    vec3(side * 0.749, 0.65, 0.015),
                    0.079,
                    0.164,
                    ink(0xe0802c),
                );
                for i in -2..=2 {
                    m.front(
                        Glass,
                        vec3(side * 0.749 + i as f32 * 0.015, 0.65, 0.017),
                        0.004,
                        0.161,
                        ink(0xedb24d),
                    );
                }
                if !front {
                    m.front(
                        Glass,
                        vec3(side * 0.467, 0.649, 0.017),
                        0.082,
                        0.159,
                        ink(0xebe6d0),
                    );
                }
            }
        }
        if self.near {
            if front {
                self.grille(m);
            }
            let p = if front {
                vec3(0., 0.426, 0.088)
            } else {
                vec3(0., 0.656, 0.019)
            };
            m.ledge(Metal, p - Vec3::Z * 0.006, vec3(0.458, 0.164, 0.009), dark);
            for side in [-1., 1.] {
                m.front(
                    Metal,
                    p + vec3(0.201 * side, 0., 0.002),
                    0.012,
                    0.014,
                    chrome * 0.31,
                );
            }
            m.front(
                Sign,
                p,
                0.434,
                0.148,
                ink(0xe8d3a6).lerp(ink(0x826343), self.age),
            );
            lettering(
                m,
                p + Vec3::Z * 0.005,
                &format!("Q-{:03}", self.key % 1000),
                0.091,
                dark,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::mesh::VertexAttributeValues;

    fn meshes(age: f32, near: bool) -> Vec<(Finish, Mesh)> {
        let mut m = Canvas::default();
        build(&mut m, age, 0., near, 8031, age, age);
        m.bake()
    }

    #[test]
    fn fitted_tyres_meet_the_ground_and_clear_the_arch() {
        let geometry = meshes(0., true);
        let tyre = &geometry.iter().find(|(f, _)| *f == Rubber).unwrap().1;
        let Some(VertexAttributeValues::Float32x3(positions)) =
            tyre.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            unreachable!()
        };
        let mut contact = [[false; 2]; 2];
        for &[x, y, z] in positions {
            let side = usize::from(x > 0.);
            let axle = usize::from(z > 0.);
            assert!((0.65..0.90).contains(&x.abs()));
            let radius = vec2(y - 0.34, z - AXLES[axle]).length();
            assert!((0.18..0.342).contains(&radius));
            assert!(y >= -0.001);
            contact[side][axle] |= y < 0.001;
        }
        assert_eq!(contact, [[true; 2]; 2]);
        assert!(meshes(0., false).iter().all(|(f, _)| *f != Rubber));
    }

    fn make_car(rubber: f32, glazing: f32) -> Vec<(Finish, Mesh)> {
        let mut canvas = Canvas::default();
        build(&mut canvas, 0.17, 0., true, 8031, rubber, glazing);
        canvas.bake()
    }

    fn positions(meshes: &[(Finish, Mesh)], kind: Finish) -> &[[f32; 3]] {
        let (_, mesh) = meshes.iter().find(|(f, _)| *f == kind).unwrap();
        let Some(VertexAttributeValues::Float32x3(coords)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            unreachable!()
        };
        coords
    }

    #[test]
    fn ageing_rubber_flattens_tread_at_contact_without_crushing_the_rim() {
        let mut previous = 0;
        for damage in [0., 0.5, 1.] {
            let geometry = make_car(damage, 0.);
            let tyre = positions(&geometry, Rubber);
            assert!(tyre.iter().all(|p| p[1] >= -0.001));
            let flat = tyre.iter().filter(|p| p[1] < 0.001).count();
            assert!(flat > previous);
            previous = flat;
            let peak = tyre.iter().map(|v| v[1]).fold(f32::NEG_INFINITY, f32::max);
            assert!((peak - (0.68 - 0.123 * damage)).abs() < 0.002);
            let mut rim = positions(&geometry, Metal)
                .iter()
                .filter(|v| v[0].abs() > 0.87 && (v[2] - AXLES[0]).abs() < 0.12);
            assert!(rim.clone().any(|v| v[1] < 0.22));
            assert!(rim.all(|v| v[1] > 0.01));
        }
    }

    #[test]
    fn lost_glazing_is_independent_of_body_oxidation_and_settlement() {
        let intact = make_car(0.42, 0.);
        let broken = make_car(0.42, 1.);
        assert!(intact.iter().any(|(f, _)| *f == Pane));
        assert!(broken.iter().all(|(f, _)| *f != Pane));
        for finish in [Enamel, Rubber] {
            assert_eq!(positions(&intact, finish), positions(&broken, finish));
        }
    }

    #[test]
    fn pressings_wrap_continuously_to_the_apron_and_keep_lod_datums() {
        for profile in [PROFILE.as_slice(), DISTANT.as_slice()] {
            assert!(profile.windows(2).all(|p| p[0].0 < p[1].0));
            assert!(
                profile
                    .iter()
                    .enumerate()
                    .all(|(i, _)| slope(profile, i).is_finite())
            );
            assert!(profile.iter().all(|p| PROFILE.contains(p)));
            assert!(profile.contains(&(1.19, 0.905, 0.96)));
            assert!(profile.contains(&(-1.59, 0.905, 0.96)));
        }
        assert!(slope(&PROFILE, 0).x < -3.);
        assert!(slope(&PROFILE, PROFILE.len() - 1).x > 3.);
    }

    #[test]
    fn corrosion_replaces_panels_in_exposure_order() {
        for near in [true, false] {
            let counts = |age| {
                let geometry = meshes(age, near);
                let count = |kind| {
                    geometry
                        .iter()
                        .find(|(f, _)| *f == kind)
                        .map_or(0, |(_, mesh)| mesh.count_vertices())
                };
                (count(Enamel), count(Oxide))
            };
            let (fresh, pristine_rust) = counts(0.);
            let (worn, spots) = counts(0.4);
            let (paint, rust) = counts(1.);
            assert_eq!(pristine_rust, 0);
            assert!(fresh > worn && worn > 0);
            assert_eq!(paint, 0);
            assert!(rust > spots && spots > 0);
        }
    }
}
