//! Bounded, purely visual leaf flight. The same species and storm that
//! determine canopy release set the local supply. No litter is counted twice.
use super::{botany, mesh::*, *};
use crate::{
    archive::Settings,
    camera::Observer,
    clock::Session,
    controls::{Interface, Page},
    exposure::Exposure,
};
use bevy::{light::NotShadowCaster, math::vec3};
use district::{H, Species, W, hash, index, sample};
use std::f32::consts::TAU;

const LIMIT: usize = 64;

#[derive(Component)]
pub struct AirborneLeaf(usize);

#[derive(Resource)]
pub struct Blades([Handle<Mesh>; 5]);

pub(super) fn init(commands: &mut Commands, meshes: &mut Assets<Mesh>, palette: &Palette) {
    let blades = Blades(std::array::from_fn(|i| {
        let mut canvas = Canvas::default();
        let (colour, width) = [
            (0xc97d37, 0.58),
            (0xe05c23, 0.82),
            (0xaa692d, 0.35),
            (0xe3ac34, 0.71),
            (0xb9a045, 0.24),
        ][i];
        let a = Vec3::X * 0.085;
        let v = Vec3::Z * width * 0.085;
        let crown = Vec3::Y * 0.014;
        for corners in [[crown, -a, v, a], [crown, a, -v, -a]] {
            // Folded blade with slightly paler underside.
            canvas.quad(Finish::Sign, corners, ink(colour));
            canvas.quad(
                Finish::Sign,
                [corners[0], corners[3], corners[2], corners[1]],
                ink(colour) * 0.77,
            );
        }
        meshes.add(canvas.bake().pop().unwrap().1)
    }));
    for slot in 0..LIMIT {
        commands.spawn((
            AirborneLeaf(slot),
            Mesh3d(blades.0[0].clone()),
            MeshMaterial3d(palette.handle(Finish::Sign)),
            Visibility::Hidden,
            NotShadowCaster,
        ));
    }
    commands.insert_resource(blades);
}

// The linear term approximates terminal descent. Flutter adds a small
// bounded, non-ballistic motion whose amplitude vanishes at release and rest.
fn flight(key: u64, from: Vec3, wind: f32, seconds: f32) -> Transform {
    let speed = 0.73 + sample(key ^ 48) * 0.77;
    let duration = from.y.max(0.35) / speed;
    let u = (seconds / duration + sample(key ^ 53)).fract();
    let t = u * duration;
    let a = sample(key ^ 58) * TAU;
    let phase = a + t * (3.4 + sample(key ^ 57) * 1.7);
    let envelope = (u * TAU * 0.5).sin();
    let drift = vec3(0.19 + 0.17 * sample(key ^ 112), 0., 0.09 * a.sin()) * wind * t;
    let flutter = vec3(
        0.28 * phase.sin(),
        0.07 * (phase * 1.7).cos(),
        0.49 * (phase * 0.67).sin(),
    );
    let p = from - Vec3::Y * (u * from.y) + drift + flutter * envelope;
    Transform {
        translation: p,
        rotation: Quat::from_euler(
            EulerRot::YXZ,
            a + 1.13 * t,
            phase.sin() * 1.19,
            (phase * 0.71).cos() * 0.83,
        ),
        scale: Vec3::splat((envelope * 6.).min(1.) * (0.69 + 0.53 * sample(key ^ 72))),
    }
}

fn supply(stage: district::Phenology) -> f32 {
    // Litter remains on the pavement after the last leaves detach.
    (stage.fall.min(stage.leaves) * 5.).clamp(0., 1.)
}

pub fn flutter(
    mut particles: Query<(&AirborneLeaf, &mut Transform, &mut Mesh3d, &mut Visibility)>,
    blades: Res<Blades>,
    session: Res<Session>,
    eye: Res<Observer>,
    weather: Res<Exposure>,
    settings: Res<Settings>,
    ui: Res<Interface>,
    clock: Res<Time<Real>>,
    track: Res<crate::sequence::Sequence>,
    mut phase: Local<f32>,
    mut candidates: Local<Vec<(f32, usize, Transform)>>,
) {
    if let Some(t) = track.time() {
        *phase = t
    } else if settings.motion && !session.dial.paused && ui.page == Page::World {
        *phase = (*phase + clock.delta_secs().min(0.25)) % 4096.;
    }
    let release = weather.canopy.map(supply);
    let pos = Vec3::from_array(eye.pose.xyz);
    candidates.clear();
    if settings.motion && pos.y < 42. && release.iter().any(|v| *v > 0.) {
        let i = index(pos.x, pos.z);
        let (x, z) = (i % W, i / W);
        for iz in z.saturating_sub(6)..=(z + 6).min(H - 1) {
            for ix in x.saturating_sub(6)..=(x + 6).min(W - 1) {
                let k = iz * W + ix;
                let c = &session.snapshot.cells[k];
                if c.tree < 0.22 {
                    continue;
                }
                let site = session.map.sites[k];
                let species = c.species(&site);
                if species == Species::Pine || release[species as usize] == 0. {
                    continue;
                }
                let root = botany::root(k, site);
                let tree = botany::growth(c);
                let velocity = weather.air.wind_ms;
                let density =
                    (0.21 + velocity * 0.085).min(1.) * release[species as usize] * tree.min(1.);
                for n in 0..5 {
                    let key = hash(site.key ^ (n * 1817 + 510));
                    if sample(key) > density {
                        continue;
                    }
                    let (s, b) = (TAU * sample(key ^ 11)).sin_cos();
                    let from = root + tree * vec3(s * 1.77, 4.2 + sample(key ^ 21) * 3.8, b * 1.77);
                    let tr = flight(key, from, velocity, *phase);
                    let p = tr.translation;
                    let dst = &session.map.sites[index(p.x, p.z)];
                    if p.distance_squared(pos) > 24. * 24.
                        || p.y < dst.surface.height() + 0.12
                        || dst.lot.is_some_and(|l| {
                            session.snapshot.buildings[l][session.map.lots[l].bay(p.x, p.z)].levels
                                > 0
                        })
                    {
                        continue;
                    }
                    candidates.push((p.distance_squared(pos), species as usize, tr));
                }
            }
        }
        if candidates.len() > LIMIT {
            candidates.select_nth_unstable_by(LIMIT, |a, b| a.0.total_cmp(&b.0));
        }
    }
    for (leaf, mut transform, mut mesh, mut visible) in &mut particles {
        if let Some((_, species, pose)) = candidates.get(leaf.0) {
            mesh.set_if_neq(Mesh3d(blades.0[*species].clone()));
            transform.set_if_neq(*pose);
            visible.set_if_neq(Visibility::Inherited);
        } else {
            visible.set_if_neq(Visibility::Hidden);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn release_requires_attached_and_recently_fallen_leaves() {
        let at = |day| {
            district::phenology(1979, district::Climate::Bellwater, day * district::DAY).map(supply)
        };
        assert_eq!(at(0), [0.; 5]);
        assert!(at(155)[1] > 0.);
        assert_eq!(at(155)[2], 0.);
        assert_eq!(at(180), [0.; 5]);
    }
    #[test]
    fn finite_flight_tracks_prevailing_wind() {
        let a = vec3(1., 6., 4.);
        for tick in 0..200 {
            let t = tick as f32 * 0.09;
            let tr = flight(54, a, 7., t);
            assert!(tr.compute_affine().is_finite());
            assert!((0. ..=6.).contains(&tr.translation.y));
            assert!(tr.translation.x >= flight(54, a, 0., t).translation.x);
        }
    }
}
