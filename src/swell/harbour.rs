//! East harbour surface shared between the path tracer and the desktop.
//! A small set of long, dispersive fetch waves displaces the actual mesh.
//! sin(k·p − ωt) is a linear combination of two fixed spatial fields, so
//! Bevy's native morph vertex pass only needs eight coefficients per frame.
//! The small wind ripples and filtered capillary waves stay in the material.
use super::bearing;
use bevy::{
    asset::RenderAssetUsages,
    math::{vec2, vec3},
    mesh::{
        Indices,
        morph::{MeshMorphWeights, MorphAttributes},
    },
    prelude::*,
    render::render_resource::PrimitiveTopology,
};
use district::{Climate, HALF_X, MEAN_SEA_M};
use std::f32::consts::TAU;

// Wavelength, travel azimuth in grid axes, amplitude in a strong wind,
// initial phase. Fixed fetch axes avoid rotating a sea with every weather
// report. The projected wind drives the energy in each wave.
const ROLL: [(f32, f32, f32, f32); 4] = [
    (13.8, 2.85, 0.083, 1.34),
    (8.65, -2.16, 0.057, 5.61),
    (6.19, 1.77, 0.052, 2.93),
    (4.07, -0.59, 0.043, 0.47),
];
const TARGETS: usize = ROLL.len() * 2;
const NX: usize = 147;
const NZ: usize = 419;
const N: usize = NX * NZ;
const EXTENT: f32 = 625.;
const Z0: f32 = -96.;
const Z1: f32 = Z0 + 0.5 * (NZ - 3) as f32;
const X1: f32 = HALF_X + 0.5 * (NX - 2) as f32;
type Weights = [f32; TARGETS];

#[derive(Component)]
pub(crate) struct Roadstead;

pub(crate) fn weights(climate: Climate, when: u64, speed: f32, phase: f32) -> Weights {
    let wind = bearing(climate, when);
    let strength = 0.085 + 1.07 * (speed / 14.).clamp(0., 1.35).powf(1.42);
    let mut out = [0.; TARGETS];
    for (i, (lambda, angle, a, start)) in ROLL.into_iter().enumerate() {
        let k = TAU / lambda;
        // Finite-depth gravity dispersion for a representative 4.5 m basin.
        let omega = (9.81 * k * (4.5 * k).tanh()).sqrt();
        let (s, c) = (start - phase * omega).sin_cos();
        let amp = a * strength * (0.77 + 0.23 * (wind - angle).cos());
        out[2 * i] = amp * c;
        out[2 * i + 1] = amp * s;
    }
    out
}

fn point(i: usize) -> Vec2 {
    let (x, z) = (i % NX, i / NX);
    vec2(
        if x == NX - 1 {
            EXTENT
        } else {
            HALF_X + x as f32 * 0.5
        },
        match z {
            0 => -EXTENT,
            z if z == NZ - 1 => EXTENT,
            _ => Z0 + (z - 1) as f32 * 0.5,
        },
    )
}

// The envelope goes to zero with zero derivative on the boundary with
// the flood surface, and blends into distant, optically rough water.
fn fade(x: f32) -> Vec2 {
    let a = x.clamp(0., 1.);
    vec2(a * a * (3. - 2. * a), 6. * a * (1. - a))
}

fn window(p: Vec2) -> Vec3 {
    let west = fade((p.x - HALF_X) / 4.5);
    let east = fade((X1 - p.x) / 17.);
    let north = fade((p.y - Z0) / 16.);
    let south = fade((Z1 - p.y) / 16.);
    let along = north.x * south.x;
    let across = west.x * east.x;
    vec3(
        across * along,
        (west.y * east.x / 4.5 - east.y * west.x / 17.) * along,
        (north.y * south.x / 16. - south.y * north.x / 16.) * across,
    )
}

// A slow variation of phase across the crest line breaks up ruler-straight
// fronts. Return height and the exact two partial derivatives for each
// basis function, including the derivatives of the boundary envelope.
fn basis(p: Vec2, band: usize) -> [Vec3; 2] {
    let (wavelength, direction, _, _) = ROLL[band];
    let k = Vec2::from_angle(direction) * (TAU / wavelength);
    let peak = k.perp() * 0.31;
    let rib = (peak.dot(p) + band as f32 * 3.23).sin_cos();
    let phase = k.dot(p) + 0.77 * rib.0;
    let gradient = k + peak * (0.77 * rib.1);
    let (s, c) = phase.sin_cos();
    // Cross-sea interference. A weaker component at the same frequency
    // arrives 26–40 degrees off the main direction. Its phase relative
    // to the main train creates irregular reinforcing and quiet patches,
    // without another morph target pair or a change to the tide datum.
    let side = Vec2::from_angle(direction + [0.65, -0.51, 0.46, -0.69][band]) * (TAU / wavelength);
    let (s2, c2) = (side.dot(p) + band as f32 * 1.91).sin_cos();
    let envelope = window(p);
    let crossing = vec3(0., side.x, side.y) * envelope.x;
    let tangential = vec3(0., gradient.x, gradient.y) * envelope.x;
    [
        (envelope * s + tangential * c) * 0.92 + (envelope * s2 + crossing * c2) * 0.37,
        (envelope * c - tangential * s) * 0.92 + (envelope * c2 - crossing * s2) * 0.37,
    ]
}

fn packet(p: Vec2, coefficients: Weights) -> Vec3 {
    let mut d = Vec3::ZERO;
    for i in 0..ROLL.len() {
        let [a, b] = basis(p, i);
        d += a * coefficients[2 * i] + b * coefficients[2 * i + 1];
    }
    d
}

fn target(v: Vec3) -> MorphAttributes {
    MorphAttributes::new(vec3(0., v.x, 0.), vec3(-v.y, 0., -v.z), vec3(0., v.y, 0.))
}

fn mesh(when: Option<Weights>) -> Mesh {
    let mut positions = Vec::with_capacity(N);
    let mut normals = Vec::with_capacity(N);
    let mut tangents = Vec::with_capacity(N);
    let mut uv = Vec::with_capacity(N);
    let mut colors = Vec::with_capacity(N);
    let mut indices = Vec::with_capacity((NX - 1) * (NZ - 1) * 6);
    let shallow = crate::world::ink(0x496259);
    let deep = crate::world::ink(0x30535a);
    for i in 0..N {
        let p = point(i);
        let v = when.map_or(Vec3::ZERO, |c| packet(p, c));
        positions.push([p.x, MEAN_SEA_M + v.x, p.y]);
        normals.push(vec3(-v.y, 1., -v.z).normalize().to_array());
        tangents.push(vec3(1., v.y, 0.).normalize().extend(-1.).to_array());
        uv.push((p / 11.).to_array());
        colors.push(
            shallow
                .lerp(deep, fade((p.x - HALF_X) / 11.).x)
                .extend(1.)
                .to_array(),
        );
        if i % NX == 0 || i < NX {
            continue;
        }
        let a = i as u32;
        let b = (i - NX) as u32;
        indices.extend_from_slice(&[a - 1, a, b, b, b - 1, a - 1]);
    }
    let mut m = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, tangents)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_indices(Indices::U32(indices));
    if when.is_none() {
        let mut data = vec![MorphAttributes::default(); N * TARGETS];
        for j in 0..ROLL.len() {
            for i in 0..N {
                let [a, b] = basis(point(i), j);
                data[2 * j * N + i] = target(a);
                data[(2 * j + 1) * N + i] = target(b);
            }
        }
        m.set_morph_targets(data);
    }
    m
}

pub(crate) fn animate(mut surfaces: Query<&mut MeshMorphWeights, With<Roadstead>>, new: Weights) {
    for mut surface in &mut surfaces {
        if let MeshMorphWeights::Value { weights } = surface.as_mut()
            && weights != &new
        {
            weights.copy_from_slice(&new);
        }
    }
}

pub(crate) fn moving() -> Mesh {
    mesh(None)
}
pub(crate) fn start() -> MeshMorphWeights {
    MeshMorphWeights::Value {
        weights: vec![0.; TARGETS],
    }
}
pub(crate) fn frozen(climate: Climate, seed: u64, when: u64) -> Mesh {
    let air = climate.weather(seed, when);
    mesh(Some(weights(
        climate,
        when,
        air.wind_ms,
        (when % 10_800) as f32,
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::mesh::VertexAttributeValues;

    #[test]
    fn outer_rollers_meet_the_level_gauge_and_have_the_expected_slopes() {
        let w = weights(Climate::Hourly, 494_443_080, 18., 175.2);
        for i in 0..N {
            let p = point(i);
            if p.x == HALF_X || p.x >= X1 || p.y <= Z0 || p.y >= Z1 {
                assert_eq!(packet(p, w), Vec3::ZERO);
            }
        }
        let mut mean = 0.;
        let mut rms = 0.;
        for i in (0..N).step_by(7) {
            let v = packet(point(i), w);
            mean += v.x;
            rms += v.x * v.x;
            assert!(v.x.abs() < 0.45 && v.yz().length() < 0.66);
            for (axis, slope) in [(Vec2::X, v.y), (Vec2::Y, v.z)] {
                let p = point(i);
                let ds = axis * 0.0125;
                let g = (packet(p + ds, w).x - packet(p - ds, w).x) / 0.025;
                assert!((g - slope).abs() < 0.0017, "{p} {g} {slope}");
            }
        }
        let n = N.div_ceil(7) as f32;
        assert!((mean / n).abs() < 0.002);
        assert!((rms / n).sqrt() > 0.042);
        assert_ne!(w, weights(Climate::Hourly, 494_443_080, 18., 175.5));
    }

    fn positions(m: &Mesh) -> &[[f32; 3]] {
        let Some(VertexAttributeValues::Float32x3(v)) = m.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("expected XYZ");
        };
        v
    }

    #[test]
    fn still_triangles_match_the_native_vertex_weights_at_the_quay() {
        let when = 494_443_080;
        let c = Climate::Hourly;
        let t = (when % 10_800) as f32;
        let w = weights(c, when, c.weather(1979, when).wind_ms, t);
        let live = moving();
        let photo = frozen(c, 1979, when);
        let a = positions(&live);
        let b = positions(&photo);
        let data = live.get_morph_targets().unwrap();
        assert_eq!(data.len(), N * TARGETS);
        assert_eq!(b.len(), N);
        assert!(live.count_vertices() < 65_000);
        let mut varying = 0;
        for i in 0..N {
            let mut p = Vec3::from_array(a[i]);
            for (j, value) in w.iter().enumerate() {
                p += data[j * N + i].position * *value;
            }
            assert!((p - Vec3::from_array(b[i])).length() < 1e-6);
            varying += usize::from((p.y - MEAN_SEA_M).abs() > 0.005);
        }
        assert!(varying > N / 4);
    }
}
