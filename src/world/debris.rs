//! A moving fragment is omitted from the settled batch. Its world-space
//! mesh animates to the identity transform, then rejoins its block the next
//! time the block is built. No separate simulation or extra saved history.
mod deposit;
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
use district::{
    CURB_M as C, DEBRIS_HZ, FLOOR_M, Failure, Fragment, STEP, Snapshot, YEAR, index, sample,
};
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

/// Loss of coherent material since this particular floor fell. Exposure
/// starts with the event, even while the bay beneath it is still standing.
/// Quantize with the world mesh stamp and leave the first playback year
/// intact so the solver and the landing mesh have exactly the same endpoint.
pub(super) fn exposure(state: &Snapshot, event: &Failure, site: usize) -> f32 {
    let elapsed = state.seconds.saturating_sub(event.time);
    let years = (elapsed / STEP * STEP).saturating_sub(YEAR) as f32 / YEAR as f32;
    let breakup = state.remains[site].breakup;
    let retained = (1. + years * (0.003 + 0.002 * breakup)).recip();
    1. - retained * retained
}

/// Shared with walking collision. Failure records keep their original impact
/// position, radius and trajectory. Only the exposed core can obstruct a walker.
pub(super) fn settled_fragment(
    state: &Snapshot,
    event: &Failure,
    fragment: usize,
) -> Option<(Vec3, f32)> {
    let piece = &event.rubble[fragment];
    let mut p = Vec3::from_array(piece.p);
    let site = index(p.x, p.z);
    let local = state.remains[site];
    let ruin = state.ruins[event.lot][event.bay];
    let levels = state.buildings[event.lot][event.bay].levels;
    let recorded = event.fracture.origin != 0;
    let shelf = if recorded {
        event.fracture.impacts[fragment].trapped
    } else {
        p.y > C + piece.radius * 0.63 + 0.01
    };
    let wear = exposure(state, event, site);
    // Material thrown onto the street experiences local cover. Pieces left
    // on slabs descend with their support and eventually share its burial.
    let mut cover = local.cover_mm;
    let mut decay = wear;
    if shelf && recorded {
        // The original landing height includes the terrace of the
        // supporting building. Only subsequent loss of support lowers it.
        let lost = event
            .fracture
            .origin
            .saturating_sub(1)
            .saturating_sub(levels);
        let subsidence = (state.buildings[event.lot][event.bay].frame.settlement_m
            - event.fracture.settlement_m)
            .max(0.);
        p.y -= FLOOR_M * f32::from(lost) + subsidence;
    } else if shelf {
        p.y = p.y.min(levels as f32 * FLOOR_M + C + piece.radius * 0.6);
    } else if recorded && wear > 0. {
        // A fragment may be buried by later deposition. When its bed is
        // scoured instead, it cannot hang in mid-air over the cut.
        let ceiling = state.land.elevation(p.x, p.z) + C + piece.radius * 0.63;
        p.y = p.y.min(ceiling);
    }
    if levels == 0 && (shelf || event.level == 1) {
        cover = cover.max(ruin.burial_mm);
        decay = decay.max(ruin.disintegration * (wear * 5.).min(1.));
    }
    // Existing humus under a newly fallen fragment is not already on top
    // of it. Use exposure to phase in the local blanket of soil and litter.
    let radius = piece.radius * (1. - decay) - wear * cover * 0.001;
    if radius < 0.036 {
        return None;
    }
    p.y -= (piece.radius - radius) * if shelf && !recorded { 0.6 } else { 0.63 };
    Some((p, radius))
}

pub(super) fn build(m: &mut Canvas, s: Scene, animate_from: usize) -> Vec<Piece> {
    let mut moving = Vec::new();
    if s.state.version >= 5 {
        deposit::build(m, s);
    }
    for (n, f) in s
        .state
        .failures
        .iter()
        .filter(|f| s.map.lots[f.lot].block == s.block)
        .enumerate()
    {
        for (i, r) in f.rubble.iter().enumerate() {
            let Some((p, radius)) = settled_fragment(s.state, f, i) else {
                continue;
            };
            if (s.far() && radius < 0.48) || (!s.near() && radius < 0.26) {
                continue;
            }
            if n >= animate_from && !s.far() {
                let samples = f.trajectory(s.map, i);
                if samples.len() > 1 && samples.last() == Some(&r.p) {
                    let mut part = Canvas::default();
                    geometry(&mut part, s, p, r, radius, i);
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
            geometry(m, s, p, r, radius, i);
        }
    }
    moving
}

fn geometry(m: &mut Canvas, s: Scene, p: Vec3, r: &Fragment, size: f32, i: usize) {
    let wear = (1. - size / r.radius).clamp(0., 1.);
    let key = u64::from(r.tilt.to_bits()) ^ i as u64;
    let col = rgb(
        &[0x958777, 0x857461, 0x574f43, 0xb8977c, 0x8a5542],
        i as u64,
    )
    .lerp(ink(0x6a6554), wear);
    if wear > 0.28 + sample(key) * 0.2 {
        let base = p - Vec3::Y * (size * 0.63);
        mineral(m, base, size, key, col);
        if s.near() && size > 0.11 {
            let shift = vec3(r.tilt, 0., 1. - r.tilt.abs()) * (size * 1.5);
            mineral(m, base + shift, size * 0.36, key ^ 41, col * 0.79);
        }
        return;
    }
    let rot = Quat::from_rotation_y(r.tilt * PI) * Quat::from_rotation_z(r.tilt * 0.68);
    m.local(p, rot, |m| {
        if s.near() && size > 0.17 {
            if i.is_multiple_of(4) {
                deposit::brickwork(m, key, size, wear, col);
            } else {
                deposit::slab(m, key, size, col);
            }
        } else {
            m.block(
                if i.is_multiple_of(4) { Brick } else { Stone },
                Vec3::ZERO,
                vec3(2.16, 1.28, 1.64) * size,
                col,
            );
        }
        if s.near() && size > 0.39 {
            let steel = s.state.remains[index(p.x, p.z)].loss_mm;
            let radius = 0.027 * (1. - 2. * wear) - 0.001 * steel * wear;
            if radius > 0.004 {
                let bend = (0.12 + 0.32 * sample(key)) * size;
                for z in [-0.36, 0.32] {
                    let a = vec3(0.52, 0.05, z) * size;
                    let b = vec3(1.53 - wear, 0.06, z) * size;
                    let tip = b + vec3(0.16 * size, bend, z * 0.26 * size);
                    m.rod(Oxide, a, b, radius, ink(0x814c33));
                    m.rod(Oxide, b, tip, radius, ink(0x925936));
                }
            }
        }
    });
}

/// A chipped stone with its lower rim embedded in the terrain. Both wall
/// footings and the scattered remains of slabs use this small faceted mesh.
pub(super) fn mineral(m: &mut Canvas, base: Vec3, radius: f32, key: u64, color: Tone) {
    let mut rng = Rng(key);
    let turn = rng.range(0., PI);
    let mut rim = [Vec3::ZERO; 5];
    let mut cap = rim;
    for j in 0..5 {
        let (sin, cos) = (turn + j as f32 * (2. * PI / 5.)).sin_cos();
        let spoke = vec3(cos, 0., -sin) * radius * rng.range(0.72, 1.09);
        rim[j] = base + spoke - Vec3::Y * (radius * 0.23);
        cap[j] = base + spoke * rng.range(0.45, 0.88) + Vec3::Y * radius * rng.range(0.29, 0.67);
    }
    let crest = base + vec3(0.12, 0.83, -0.11) * radius;
    for j in 0..5 {
        let next = (j + 1) % 5;
        m.gradient(
            Stone,
            [rim[j], rim[next], cap[next], cap[j]],
            [color * 0.38, color * 0.38, color, color],
        );
        m.tri(
            Stone,
            cap[j],
            cap[next],
            crest,
            color * rng.range(0.89, 1.1),
        );
    }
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
    fn fallen(p: Vec3) -> Failure {
        Failure {
            time: district::MONTH,
            lot: 0,
            bay: 0,
            level: 2,
            fracture: Default::default(),
            rubble: [Fragment {
                p: p.to_array(),
                radius: 0.5,
                tilt: 0.12,
            }; district::PIECES],
        }
    }

    #[test]
    fn rubble_loses_collision_before_the_final_floor_falls() {
        let map = district::District::new(district::DEFAULT_SEED);
        let mut state = Snapshot::fresh(&map);
        state.buildings[0][0].levels = 1;
        let p = vec3(0., 0.315, 0.);
        let event = fallen(p);
        let original = event.clone();
        let site = index(p.x, p.z);
        state.seconds = event.time;
        assert_eq!(settled_fragment(&state, &event, 0), Some((p, 0.5)));
        state.seconds += 100 * YEAR;
        let (settled, radius) = settled_fragment(&state, &event, 0).unwrap();
        assert!(settled.y < p.y && radius < 0.37);
        state.remains[site].breakup = 1.;
        state.remains[site].cover_mm = 90.;
        assert!(settled_fragment(&state, &event, 0).unwrap().1 < radius);
        state.seconds += 800 * YEAR;
        assert!(settled_fragment(&state, &event, 0).is_none());
        state.seconds = event.time;
        assert_eq!(settled_fragment(&state, &event, 0), Some((p, 0.5)));
        assert_eq!(event, original);
    }

    #[test]
    fn shelf_fragments_lower_with_their_support_and_disappear_under_soil() {
        let map = district::District::new(district::DEFAULT_SEED);
        let mut state = Snapshot::fresh(&map);
        let [x, z] = map.lots[0].bay_center(0);
        let event = fallen(vec3(x, C + FLOOR_M + 0.3, z));
        state.seconds = event.time + 80 * YEAR;
        state.buildings[0][0].levels = 1;
        let (high, _) = settled_fragment(&state, &event, 0).unwrap();
        state.buildings[0][0].levels = 0;
        let (low, _) = settled_fragment(&state, &event, 0).unwrap();
        assert!((high.y - low.y - FLOOR_M).abs() < 0.0001);
        state.ruins[0][0].disintegration = 0.9;
        state.ruins[0][0].burial_mm = 230.;
        assert!(settled_fragment(&state, &event, 0).is_none());
    }

    #[test]
    fn raised_ground_is_not_a_shelf_and_storey_loss_keeps_the_terrace() {
        let mut state = Snapshot::fresh(&district::District::new(district::DEFAULT_SEED));
        let p = vec3(-120., 2.35 + C + 0.315, 0.);
        let mut event = fallen(p);
        event.fracture.origin = 2;
        event.rubble[1].p[1] += FLOOR_M;
        event.fracture.impacts[1].trapped = true;
        state.seconds = event.time;
        state.buildings[0][0].levels = 1;
        assert_eq!(settled_fragment(&state, &event, 0).unwrap().0, p);
        assert!((settled_fragment(&state, &event, 1).unwrap().0.y - p.y - FLOOR_M).abs() < 0.0001);
        state.buildings[0][0].levels = 0;
        for j in 0..2 {
            assert!(settled_fragment(&state, &event, j).unwrap().0.distance(p) < 0.0001);
        }
    }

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
