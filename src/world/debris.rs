//! A moving fragment is omitted from the settled batch. Its world-space
//! mesh animates to the identity transform, then rejoins its block the next
//! time the block is built. No separate simulation or extra saved history.
use super::{
    Scene,
    mesh::{Finish::*, *},
};
use crate::{
    archive::Settings,
    clock::Session,
    controls::{Interface, Page},
};
use bevy::{math::vec3, prelude::*};
use district::{CURB_M as C, DEBRIS_HZ, FLOOR_M, Fragment};
use std::{f32::consts::PI, sync::Arc};

#[derive(Component, Clone)]
pub struct Flight {
    samples: Arc<[[f32; 3]]>,
    frame: f32,
    rest: Vec3,
    rotation: f32,
}

impl Flight {
    fn transform(&self) -> Transform {
        let end = self.samples.len() - 1;
        let i = self.frame as usize;
        if i >= end {
            return Transform::IDENTITY;
        }
        let a = Vec3::from_array(self.samples[i]);
        let b = Vec3::from_array(self.samples[i + 1]);
        let position = a.lerp(b, self.frame.fract());
        let rotation = Quat::from_rotation_x(self.rotation * (1. - self.frame / end as f32));
        Transform {
            translation: position - rotation * self.rest,
            rotation,
            ..default()
        }
    }
}

pub(super) struct Piece {
    pub meshes: Vec<(Finish, Mesh)>,
    pub flight: Flight,
}

pub(super) fn build(m: &mut Canvas, s: Scene, animate_from: usize) -> Vec<Piece> {
    let mut moving = Vec::new();
    for (n, f) in s
        .state
        .failures
        .iter()
        .filter(|f| s.map.lots[f.lot].block == s.block)
        .enumerate()
    {
        for (i, r) in f.rubble.iter().enumerate() {
            if (s.far() && r.radius < 0.48) || (!s.near() && r.radius < 0.26) {
                continue;
            }
            let mut p = Vec3::from_array(r.p);
            let height = s.state.buildings[f.lot][f.bay].levels as f32 * FLOOR_M;
            // Existing pieces on a shelf follow later loss of that shelf.
            p.y = p.y.min(height + C + r.radius * 0.6);
            if n >= animate_from && !s.far() {
                let samples = f.trajectory(s.map, i);
                if samples.len() > 1 && samples.last() == Some(&r.p) {
                    let mut part = Canvas::default();
                    geometry(&mut part, s, p, r, i);
                    let flight = Flight {
                        samples: samples.into(),
                        frame: 0.,
                        rest: p,
                        rotation: r.tilt * 3.3,
                    };
                    moving.push(Piece {
                        meshes: part.bake(),
                        flight,
                    });
                    continue;
                }
            }
            geometry(m, s, p, r, i);
        }
    }
    moving
}

fn geometry(m: &mut Canvas, s: Scene, p: Vec3, r: &Fragment, i: usize) {
    let size = r.radius;
    let col = rgb(
        &[0x958777, 0x857461, 0x574f43, 0xb8977c, 0x8a5542],
        i as u64,
    );
    let rot = Quat::from_rotation_y(r.tilt * PI) * Quat::from_rotation_z(r.tilt * 0.68);
    m.local(p, rot, |m| {
        m.block(
            if i % 4 == 0 { Brick } else { Stone },
            Vec3::ZERO,
            vec3(2.16, 1.13, 1.64) * size,
            col,
        );
        if s.near() && size > 0.39 {
            m.rod(
                Metal,
                Vec3::X * size,
                vec3(1.78, 0.27, 0.27) * size,
                0.027,
                ink(0x814c33),
            );
        }
    });
}

pub fn play(
    mut commands: Commands,
    mut fragments: Query<(Entity, &mut Flight, &mut Transform)>,
    session: Res<Session>,
    settings: Res<Settings>,
    ui: Res<Interface>,
    clock: Res<Time<Real>>,
) {
    let speed = if session.dial.rate >= 5 { 7. } else { 1. };
    let delta = clock.delta_secs().min(0.25) * DEBRIS_HZ as f32 * speed;
    for (entity, mut piece, mut pose) in &mut fragments {
        if ui.page == Page::World {
            piece.frame += delta;
        }
        if session.dial.paused
            || !settings.motion
            || piece.frame >= (piece.samples.len() - 1) as f32
        {
            *pose = Transform::IDENTITY;
            commands.entity(entity).remove::<Flight>();
        } else {
            *pose = piece.transform();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn motion_ends_on_the_settled_world_mesh() {
        let rest = Vec3::new(17., 0.46, 19.);
        let mut f = Flight {
            samples: Arc::from([[16., 4., 19.], rest.to_array()]),
            frame: 0.,
            rest,
            rotation: 1.2,
        };
        for t in [0., 0.25, 0.5, 0.9, 1.] {
            f.frame = t;
            let expected = Vec3::new(16., 4., 19.).lerp(rest, t);
            assert!(f.transform().transform_point(rest).distance(expected) < 0.00001);
        }
        assert_eq!(f.transform(), Transform::IDENTITY);
    }
}
