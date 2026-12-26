//! Local +Z points toward the grille. Body sections share a belt line at
//! y = .79 m and an upper sill at .96 m. The door skin stops at the wheel
//! wells, so the wheels actually sit under the wings.
use super::*;

const AXLES: [f32; 2] = [-1.29, 1.32];
const ARCH: f32 = 0.422;
const DARK: u32 = 0x191d20;

struct Car {
    age: f32,
    growth: f32,
    near: bool,
    key: u64,
    paint: Tone,
    chrome: Tone,
    glass: Tone,
}

pub(super) fn build(m: &mut Canvas, age: f32, growth: f32, near: bool, key: u64) {
    let color = rgb(
        &[0x9a4333, 0x355965, 0xd9c9a2, 0xaa8151, 0x527666, 0x4f5f69],
        key,
    );
    let car = Car {
        age,
        growth,
        near,
        key,
        paint: color.lerp(ink(0x713c26), age * 0.76),
        chrome: ink(0xc1c2b9).lerp(ink(0x70432a), age),
        glass: ink(0x46616b).lerp(ink(0x292e2c), age),
    };
    m.shade(Vec3::Y * 0.047, 3.69, 6.47, 0.98);
    if near {
        for z in AXLES {
            for side in [-1., 1.] {
                m.shade(vec3(side * 0.8, 0.049, z), 0.88, 1.18, 0.86);
            }
        }
    }
    m.local(-Vec3::Y * age * 0.125, Quat::IDENTITY, |m| {
        m.block(Stone, vec3(0., 0.49, 0.), vec3(1.25, 0.58, 3.89), ink(DARK));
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
                let p = vec3(rng.range(-0.54, 0.54), 1.526, rng.range(-0.7, 0.29));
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
    });
}

/// A thin strip of seal or brightwork laid on the surface between two edges.
fn strip(m: &mut Canvas, a: Vec3, b: Vec3, width: Vec3, c: Tone) {
    m.rect(Metal, (a + b) * 0.5, b - a, width, c);
}

impl Car {
    fn body(&self, m: &mut Canvas) {
        let paint = self.paint;
        // Longitudinal stations of the pressed shoulders and folded ends.
        // The long middle span meets the base of the cabin.
        let sections = [
            (-2.106, 0.805, 0.846),
            (-2.03, 0.882, 0.917),
            (-1.81, 0.905, 0.949),
            (-1.59, 0.905, 0.96),
            (1.19, 0.905, 0.96),
            (1.81, 0.905, 0.908),
            (2.03, 0.882, 0.869),
            (2.106, 0.805, 0.817),
        ];
        for side in [-1., 1.] {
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
                    p(0., h),
                ]
            };
            let tint = [0.33, 0.61, 1.03, 1.17, 1.23, 1.11, 1., 1.];
            let normal = |i: usize| {
                let angle = [
                    -0.48_f32, -0.10, 0.09, 0.137, 0.62, 1.31, FRAC_PI_2, FRAC_PI_2,
                ][i];
                vec3(side * angle.cos(), angle.sin(), 0.)
            };
            for (index, ends) in sections.windows(2).enumerate() {
                let mut a = section(ends[0]);
                let mut b = section(ends[1]);
                if side > 0. {
                    std::mem::swap(&mut a, &mut b);
                }
                for i in 0..7 {
                    if (i < 2 && ends[0].0 >= -1.81 && ends[1].0 <= 1.81) || (index == 3 && i >= 5)
                    {
                        continue;
                    }
                    let p = [a[i], b[i], b[i + 1], a[i + 1]];
                    let n = (p[1] - p[0]).cross(p[3] - p[0]).normalize();
                    let smooth = |j| (normal(j) + Vec3::Z * n.z).normalize();
                    let uv = p.map(|v| vec2(-side * v.z, 0.6 - v.y + v.x.abs()) / 1.7);
                    m.square(
                        Metal,
                        p,
                        [smooth(i), smooth(i), smooth(i + 1), smooth(i + 1)],
                        uv,
                        [tint[i], tint[i], tint[i + 1], tint[i + 1]].map(|t| paint * t),
                    );
                }
                if self.near && index != 3 {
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
            // Flat lower panels between the wheel wells.
            for (left, right) in [
                (-1.81, AXLES[0] - ARCH),
                (AXLES[0] + ARCH, AXLES[1] - ARCH),
                (AXLES[1] + ARCH, 1.81),
            ] {
                let p = |z, y, x| vec3(x * side, y, z);
                let (a, b) = if side > 0. {
                    (right, left)
                } else {
                    (left, right)
                };
                for (y, h, x, lo, hi) in [
                    (0.235, 0.34, 0.844, 0.33, 0.61),
                    (0.34, 0.79, 0.905, 0.61, 1.03),
                ] {
                    m.gradient(
                        Metal,
                        [p(a, y, x), p(b, y, x), p(b, h, 0.905), p(a, h, 0.905)],
                        [lo, lo, hi, hi].map(|v| paint * v),
                    );
                }
            }
        }
    }

    // In side view the local +Z axis now points outward.
    fn wheel(&self, m: &mut Canvas, x: f32) {
        let dark = ink(DARK);
        let steps = if self.near { 14 } else { 6 };
        let arch = |i: usize, r, depth| {
            let (s, c) = (i as f32 * PI / steps as f32).sin_cos();
            vec3(x + c * r, 0.34 + s * r, depth)
        };
        for i in 0..steps {
            let a = arch(i + 1, ARCH, 0.905);
            let b = arch(i, ARCH, 0.905);
            let c = arch(i, 0.381, 0.926);
            let d = arch(i + 1, 0.381, 0.926);
            let tint = |p: Vec3| self.paint * (0.61 + 0.42 * (p.y - 0.34) / 0.45);
            m.gradient(
                Metal,
                [a, b, b.with_y(0.79), a.with_y(0.79)],
                [tint(a), tint(b), self.paint * 1.03, self.paint * 1.03],
            );
            m.gradient(
                Metal,
                [d, c, b, a],
                [tint(d) * 1.15, tint(c) * 1.15, tint(b), tint(a)],
            );
            if self.near {
                m.quad(Stone, [d.with_z(0.61), c.with_z(0.61), c, d], dark * 0.4);
            }
        }
        let axle = vec3(x, 0.34, 0.);
        if !self.near {
            m.tube(
                Stone,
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
        // Cross-section from the inboard tread to the hub. The rim is
        // recessed inside the tyre; slots reveal the darker brake drum.
        let rubber = ink(0x262528).lerp(ink(0x514339), self.age * 0.64);
        let rim = self.chrome;
        lathe(
            m,
            axle,
            24,
            (0.34, 0.655),
            &[
                (0.34, 0.846, Stone, rubber * 0.57),
                (0.31, 0.889, Stone, rubber),
                (0.27, 0.902, Stone, rubber * 0.84),
                (0.204, 0.894, Stone, rubber * 0.69),
                (0.192, 0.906, Metal, rim),
                (0.169, 0.878, Metal, rim * 0.59),
                (0.097, 0.877, Metal, rim * 0.44),
                (0.078, 0.912, Metal, rim * 0.81),
                (0.04, 0.919, Glass, rim),
                (0., 0.919, Metal, rim * 0.58),
            ],
        );
        for i in 0..12 {
            let (s, c) = (i as f32 * TAU / 12.).sin_cos();
            let dir = vec3(c, s, 0.);
            let across = vec3(-s, c, 0.);
            m.rect(
                Stone,
                axle.with_z(0.88) + dir * 0.137,
                dir * 0.044,
                across * 0.033,
                dark * 0.48,
            );
            if i % 3 == 0 {
                m.rect(
                    Metal,
                    axle.with_z(0.92) + dir * 0.058,
                    dir * 0.016,
                    across * 0.016,
                    dark,
                );
            }
        }
    }

    fn cabin(&self, m: &mut Canvas) {
        // Some cars have a longer estate roof. The underlying chassis,
        // street placement and collision hull are identical.
        let rear = if self.key % 5 == 1 { -1.37 } else { -0.95 };
        let roof = [
            (-0.725, 1.45),
            (-0.684, 1.493),
            (-0.57, 1.52),
            (0.57, 1.52),
            (0.684, 1.493),
            (0.725, 1.45),
        ];
        let lining = ink(0x393633);
        let dark = ink(DARK);
        for p in roof.windows(2) {
            let a = vec3(p[0].0, p[0].1, rear);
            let b = vec3(p[1].0, p[1].1, rear);
            let q = [a.with_z(0.53), b.with_z(0.53), b, a];
            m.quad(Metal, q, self.paint);
            if self.near {
                m.quad(Stone, [a, b, q[1], q[0]], lining);
            }
            for (z, d) in [(0.53, 1.), (rear, -1.)] {
                let edge = |p: Vec3| p.with_z(z);
                let (u, v) = if d > 0. { (a, b) } else { (b, a) };
                let bottom = edge(u).with_y(1.45);
                m.tri(Metal, bottom, edge(v).with_y(1.45), edge(v), self.paint);
                m.tri(Metal, bottom, edge(v), edge(u), self.paint);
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
                m.quad(Metal, screen(0.94, 1.), self.paint);
                self.window(m, screen(0.055, 0.94), false);
                if self.near {
                    if d > 0. {
                        for x in [-0.04, 0.85] {
                            let offset = Vec3::Z * 0.014;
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
                    } else {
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
                let broken =
                    self.age > 0.66 + 0.32 * sample(self.key ^ if d > 0. { 8281 } else { 7226 });
                for (i, p) in cuts.windows(2).enumerate() {
                    let (a, b) = if d > 0. { (p[1], p[0]) } else { (p[0], p[1]) };
                    let area = |s, t| [point(a, s), point(b, s), point(b, t), point(a, t)];
                    if i % 2 == 0 {
                        m.quad(
                            Metal,
                            area(0., 1.),
                            self.paint * if i == 2 { 0.52 } else { 1. },
                        );
                    } else {
                        m.quad(Metal, area(0., 0.071), self.paint);
                        m.quad(Metal, area(0.939, 1.), self.paint);
                        self.window(m, area(0.071, 0.939), broken && i == 3);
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
                    m.block(
                        Metal,
                        p(0.833, 1.066, 0.973),
                        vec3(0.086, 0.123, 0.2),
                        self.paint,
                    );
                    m.block(
                        Metal,
                        p(0.787, 1.066, 0.973),
                        vec3(0.019, 0.111, 0.192),
                        dark,
                    );
                    m.block(
                        Glass,
                        p(0.776, 1.066, 0.973),
                        vec3(0.006, 0.091, 0.17),
                        self.glass * 2.,
                    );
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
                    m.block(Stone, Vec3::ZERO, vec3(0.583, 0.34, 0.146), lining);
                    m.block(Stone, Vec3::Y * 0.242, vec3(0.326, 0.148, 0.141), lining);
                });
            }
        }
    }

    fn window(&self, m: &mut Canvas, p: [Vec3; 4], broken: bool) {
        let glass = self.glass;
        if !self.near {
            m.gradient(Glass, p, [0.24, 0.32, 1.2, 1.6].map(|v| glass * v));
            return;
        }
        let center = p.into_iter().sum::<Vec3>() * 0.25;
        let q = p.map(|v| v.lerp(center, 0.064));
        for i in 0..4 {
            let j = (i + 1) % 4;
            m.quad(Metal, [p[i], p[j], q[j], q[i]], ink(DARK));
        }
        if !broken {
            m.gradient(Pane, q, [0.41, 0.63, 2.08, 2.73].map(|v| glass * v));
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
            m.front(Stone, p(z, 0.816, 0.912), 0.211, 0.058, dark);
            m.ledge(
                Metal,
                p(z, 0.83, 0.923),
                vec3(0.184, 0.027, 0.029),
                self.chrome,
            );
        }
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
        m.ledge(
            Glass,
            p(1.765, 0.804, 0.918),
            vec3(0.106, 0.055, 0.017),
            ink(0xe98931),
        );
        if self.age > 0.12 {
            let mut rng = Rng(self.key ^ if side > 0. { 312 } else { 974 });
            for _ in 0..(self.age * 42.) as usize {
                let y = 0.412 + 0.32 * rng.f().powi(2);
                let center = vec3(rng.range(-0.79, 0.79), y, 0.909);
                corrosion(m, center, self.age, &mut rng);
            }
        }
    }

    fn lamps(&self, m: &mut Canvas, front: bool) {
        let dark = ink(DARK);
        let chrome = self.chrome;
        let paint = self.paint;
        let y = if front { 0.817 } else { 0.846 };
        m.front(
            Metal,
            vec3(0., (y + 0.277) * 0.5, 0.),
            1.61,
            y - 0.277,
            paint,
        );
        m.block(
            Metal,
            vec3(0., 0.434, -0.032),
            vec3(1.794, 0.119, 0.222),
            chrome * 0.81,
        );
        m.front(Stone, vec3(0., 0.429, 0.082), 1.793, 0.046, dark);
        m.front(Stone, vec3(0., 0.648, 0.008), 1.595, 0.246, dark);
        for side in [-1., 1.] {
            let p = vec3(side * 0.566, 0.65, 0.011);
            if self.near && front {
                lamp(m, p, 0.135, chrome);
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
                m.block(
                    Metal,
                    vec3(side * 0.887, 0.433, -0.131),
                    vec3(0.081, 0.121, 0.26),
                    chrome * 0.72,
                );
                m.block(
                    Stone,
                    vec3(side * 0.897, 0.43, -0.117),
                    vec3(0.077, 0.048, 0.306),
                    dark,
                );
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
                for i in 0..6 {
                    m.front(
                        Metal,
                        vec3(0., 0.556 + 0.038 * i as f32, 0.019),
                        0.803,
                        0.011,
                        chrome * 0.69,
                    );
                }
                m.front(Metal, vec3(0., 0.652, 0.026), 0.046, 0.221, chrome);
            }
            let p = if front {
                vec3(0., 0.426, 0.088)
            } else {
                vec3(0., 0.656, 0.019)
            };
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
