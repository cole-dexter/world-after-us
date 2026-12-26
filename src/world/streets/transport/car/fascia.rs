//! The brightwork wraps around the radiused end of each wing. Depths are
//! measured from the face of the surviving steel apron, positive outward.
use super::*;

impl Car {
    pub(super) fn apron(&self, m: &mut Canvas, coat: Coat, h: f32) {
        let profile = [
            (0.235, 0.744, 0.24),
            (0.34, 0.805, 0.49),
            (0.79, 0.805, 0.93),
            (0.79 + (h - 0.79) * 0.3, 0.809, 0.97),
            (0.79 + (h - 0.79) * 0.66, 0.793, 1.09),
            (h, 0.742, 1.16),
        ];
        for ends in profile.windows(2) {
            let [(x, y, a), (u, v, b)] = ends else {
                unreachable!()
            };
            let p = [
                vec3(-y, *x, 0.),
                vec3(*y, *x, 0.),
                vec3(*v, *u, 0.),
                vec3(-v, *u, 0.),
            ];
            let normal = |v: Vec3| {
                let bias = if v.y > 0.79 {
                    (v.y - 0.79) / (h - 0.79)
                } else {
                    (v.y - 0.51).min(0.)
                };
                vec3(v.x * 0.078, bias, 1.).normalize()
            };
            coat.sheet(
                m,
                p,
                p.map(normal),
                p.map(|v| vec2(v.x, -v.y)),
                [*a, *a, *b, *b],
            );
        }
    }

    pub(super) fn grille(&self, m: &mut Canvas) {
        let chrome = self.chrome;
        let dark = ink(DARK);
        let grille = vec3(0., 0.65, 0.016);
        // Embossed frame and inclined louvres over the dark radiator.
        for dir in [-1., 1.] {
            m.ledge(
                Metal,
                grille + Vec3::Y * (dir * 0.126),
                vec3(1.586, 0.017, 0.024),
                chrome,
            );
            m.ledge(
                Metal,
                grille + Vec3::X * (dir * 0.412),
                vec3(0.016, 0.242, 0.019),
                chrome * 0.69,
            );
            m.ledge(
                Metal,
                grille + Vec3::X * (dir * 0.791),
                vec3(0.018, 0.253, 0.018),
                chrome * 0.94,
            );
        }
        for i in -11..=11 {
            m.front(
                Metal,
                grille + vec3(i as f32 * 0.034, 0., -0.005),
                0.013,
                0.23,
                chrome * 0.061,
            );
        }
        for i in 0..7 {
            let p = grille + vec3(0., 0.032 * i as f32 - 0.096, 0.005);
            let up = vec3(0., 0.009, -0.014);
            m.rect(Metal, p, Vec3::X * 0.804, up, chrome * 0.67);
            m.front(Metal, p - 0.5 * up, 0.804, 0.006, chrome * 0.38);
        }
        // Inlaid lozenge in the centre of the grille.
        if self.age < 0.71 + 0.21 * sample(self.key ^ 453) {
            let pivot = grille + Vec3::Z * 0.018;
            m.ledge(Metal, pivot, vec3(0.037, 0.238, 0.017), chrome);
            m.local(
                pivot + Vec3::Z * 0.009,
                Quat::from_rotation_z(PI / 4.),
                |m| {
                    m.ledge(Metal, Vec3::ZERO, vec3(0.089, 0.089, 0.014), chrome);
                    m.front(Glass, Vec3::Z * 0.009, 0.069, 0.069, ink(0x2a526a));
                    m.front(Metal, Vec3::Z * 0.011, 0.029, 0.029, chrome);
                },
            );
        }
        // Recessed intake below the impact strip.
        let foot = vec3(0., 0.296, 0.006);
        m.front(Metal, foot, 0.889, 0.061, dark * 0.37);
        for i in -6..=6 {
            m.front(
                Metal,
                foot + vec3(i as f32 * 0.067, 0., 0.002),
                0.011,
                0.061,
                dark * 1.61,
            );
        }
    }

    pub(super) fn headlight(&self, m: &mut Canvas, p: Vec3, side: f32) {
        let trim = self.chrome;
        let glass = ink(0xe8e6cd).lerp(ink(0xaf905c), self.glazing * 0.73);
        let broken =
            self.glazing > 0.29 + sample(self.key ^ if side > 0. { 76 } else { 284 }) * 0.56;
        let black = ink(DARK);
        lathe(
            m,
            p,
            20,
            (0.136, -0.005),
            &[
                (0.135, 0.015, Metal, black),
                (0.132, 0.033, Metal, trim * 0.44),
                (0.126, 0.041, Metal, trim * 1.4),
                (0.116, 0.041, Metal, trim),
                (0.113, 0.033, Metal, black),
                (0.108, 0.032, Metal, trim * 0.64),
                (0.081, 0.013, Metal, trim * 0.28),
                (0.066, 0.009, Metal, trim * 0.61),
                (0., 0.004, Metal, black),
            ],
        );
        m.tube(
            Glass,
            p + Vec3::Z * 0.008,
            p + Vec3::Z * 0.028,
            0.017,
            0.023,
            10,
            glass,
        );
        // A convex fluted lens over the reflector. Chords keep each
        // ridge continuous. The lower slivers remain held by the gasket.
        let point = |i: i32, sign: f32| {
            let t = (i as f32 / 10.).clamp(-0.999, 0.999);
            p + vec3(
                t * 0.109,
                sign * 0.109 * (1. - t * t).sqrt(),
                0.034 + 0.018 * (1. - t * t),
            )
        };
        for j in -10..10 {
            let a = point(j, -1.);
            let b = point(j + 1, -1.);
            let c = point(j + 1, 1.);
            let d = point(j, 1.);
            let n = |t: f32, y| vec3(0.042 * t, y, 1.).normalize();
            let t = j as f32;
            if broken {
                let length = sample(self.key ^ (j + 557) as u64) * 0.51;
                m.tri(Glass, a, b, b.lerp(c, length), glass * 0.69);
            } else {
                let bend = if j % 2 == 0 { 1. } else { -1. };
                let m1 = t + bend;
                let m2 = t + 1. - bend;
                m.square(
                    Pane,
                    [a, b, c, d],
                    [n(m1, -0.16), n(m2, -0.16), n(m2, 0.31), n(m1, 0.31)],
                    stamp(0, 1),
                    [0.53, 1.04, 1.34, 0.76].map(|v| glass * v),
                );
            }
        }
    }
}
