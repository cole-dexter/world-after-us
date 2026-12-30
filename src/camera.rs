use crate::{archive::Pose, clock::Session, world::blocked};
use bevy::{math::vec3, prelude::*};
use district::{HALF_X, HALF_Z, index};
use std::f32::consts::TAU;

pub const VIEWS: [(&str, [f32; 3], [f32; 3]); 7] = [
    ("Tideway", [-1.78, 1.69, 18.48], [0.2, 5.6, -15.]),
    ("Oriel roofline", [-16.1, 34.5, 32.5], [3., 17.2, -9.]),
    ("The exchange", [-6.6, 9.7, -20.5], [12., 19., -43.]),
    ("The high crossing", [32., 68., 63.], [-6., 0., -17.]),
    ("East breakwater", [115.7, 5.1, 17.9], [155., 3.95, -32.]),
    (
        "The morning bakery",
        [-5.48, 1.69, 4.64],
        [-10.2, 1.86, 12.93],
    ),
    (
        "Inside tram 216",
        [0.18, 2.18, -5.81],
        [-0.49, 1.73, -11.47],
    ),
];

#[derive(Resource, Clone)]
pub struct Observer {
    pub pose: Pose,
    pub view: usize,
    pub departed: bool,
    pub captured: bool,
    pub velocity: Vec3,
}
impl Observer {
    pub fn at(i: usize) -> Self {
        let (_, xyz, focus) = VIEWS[i];
        Self::looking_at(i, xyz, focus)
    }
    pub fn looking_at(i: usize, xyz: [f32; 3], focus: [f32; 3]) -> Self {
        let d = (Vec3::from_array(focus) - Vec3::from_array(xyz)).normalize();
        let yaw = (-d.x).atan2(-d.z);
        let pitch = d.y.asin();
        Self {
            pose: Pose {
                xyz,
                yaw,
                pitch,
                fly: i != 0 && i != 5,
            },
            view: i,
            departed: false,
            captured: false,
            velocity: Vec3::ZERO,
        }
    }
    pub fn rotation(&self) -> Quat {
        Quat::from_rotation_y(self.pose.yaw) * Quat::from_rotation_x(self.pose.pitch)
    }
    pub fn transform(&self) -> Transform {
        Transform::from_translation(Vec3::from_array(self.pose.xyz)).with_rotation(self.rotation())
    }
    pub fn relocate(&mut self, i: usize) {
        let captured = self.captured;
        *self = Self::at(i);
        self.captured = captured;
    }
    pub fn toggle(&mut self, session: &Session) {
        self.pose.fly = !self.pose.fly;
        self.velocity = Vec3::ZERO;
        if self.pose.fly {
            return;
        }
        let p = self.transform().translation;
        // Landing from free flight on a roof, in a trunk, or in a tram:
        // find the nearest usable patch instead of trapping the visitor.
        for ring in 0..=46 {
            let radius = ring as f32 * 0.5;
            let count = (ring * 7).max(1);
            for n in 0..count {
                let (sn, cs) = (n as f32 * TAU / count as f32).sin_cos();
                let x = p.x + radius * cs;
                let z = p.z + radius * sn;
                if !blocked(&session.map, &session.snapshot, x, z) {
                    self.pose.xyz = [x, eye_height(session, x, z), z];
                    self.pose.pitch = self.pose.pitch.clamp(-0.64, 0.96);
                    return;
                }
            }
        }
        self.pose.fly = true;
    }
    pub fn advance(
        &mut self,
        session: &Session,
        look: Vec2,
        travel: Vec3,
        speed: f32,
        dt: f32,
        smooth: bool,
    ) {
        self.pose.yaw = (self.pose.yaw - look.x).rem_euclid(TAU);
        self.pose.pitch = (self.pose.pitch - look.y).clamp(-1.52, 1.52);
        let fly = self.pose.fly;
        let horizontal = if fly {
            self.rotation()
        } else {
            Quat::from_rotation_y(self.pose.yaw)
        };
        let mut v = horizontal * vec3(travel.x, 0., travel.z);
        if fly {
            v.y += travel.y;
        }
        let target = v.clamp_length_max(1.) * speed * if fly { 8.2 } else { 2.85 };
        let ease = if smooth { 1. - (-dt * 15.).exp() } else { 1. };
        self.velocity = self.velocity.lerp(target, ease);
        if self.velocity.length_squared() < 0.0001 {
            self.velocity = Vec3::ZERO;
        }
        let delta = self.velocity * dt;
        let mut p = Vec3::from_array(self.pose.xyz);
        if delta.length_squared() > 0. {
            self.departed = true;
        }
        if fly {
            p += delta;
            p = p.clamp(
                vec3(
                    -HALF_X + 1.,
                    0.52 + session.snapshot.land.elevation(p.x, p.z),
                    -HALF_Z + 1.,
                ),
                vec3(HALF_X - 1., 134., HALF_Z - 1.),
            );
        } else {
            let steps = (delta.length() / 0.17).ceil() as usize;
            for _ in 0..steps {
                let d = delta / steps as f32;
                if !blocked(&session.map, &session.snapshot, p.x + d.x, p.z) {
                    p.x += d.x;
                }
                if !blocked(&session.map, &session.snapshot, p.x, p.z + d.z) {
                    p.z += d.z;
                }
            }
            p.y = p.y.lerp(eye_height(session, p.x, p.z), ease);
        }
        self.pose.xyz = p.to_array();
    }
}
pub fn eye_height(session: &Session, x: f32, z: f32) -> f32 {
    let i = index(x, z);
    let cover = if session.snapshot.version >= district::STRATA {
        (session.water()[i].snow_depth_mm() * 0.001).min(0.65)
    } else {
        0.
    };
    let datum = crate::world::footing(
        &session.map,
        &session.snapshot,
        x,
        z,
        session.map.sites[i].surface.height(),
    );
    1.69 + datum + session.snapshot.land.elevation(x, z) + cover
}
pub fn sync(observer: Res<Observer>, mut camera: Single<&mut Transform, With<Camera3d>>) {
    let t = observer.transform();
    if **camera != t {
        **camera = t;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use district::{DEFAULT_SEED, Timeline};
    #[test]
    fn walk_cannot_tunnel_through_tram_but_flight_can() {
        let s = Session::new(Timeline::new(DEFAULT_SEED));
        let mut eye = Observer::at(0);
        eye.pose.xyz = [0., 1.69, 4.];
        eye.pose.yaw = 0.;
        eye.pose.pitch = 0.;
        eye.advance(&s, Vec2::ZERO, Vec3::NEG_Z, 6., 1., false);
        assert!(eye.pose.xyz[2] > -4.);
        eye.toggle(&s);
        eye.advance(&s, Vec2::ZERO, Vec3::NEG_Z, 1., 1., false);
        assert!(eye.pose.xyz[2] < -4.);
        eye.toggle(&s);
        let [x, _, z] = eye.pose.xyz;
        assert!(!blocked(&s.map, &s.snapshot, x, z));
    }
}
