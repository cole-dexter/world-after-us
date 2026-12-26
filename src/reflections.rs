//! A low-resolution, district-wide reflection probe. The panorama uses the
//! actual roof heights and tree cover around the tram line. It is deliberately
//! approximate at the water's edge and does not require screen-space tracing.
use crate::clock::Session;
use bevy::{
    asset::RenderAssetUsages,
    math::vec3,
    prelude::*,
    render::render_resource::{
        Extent3d, TextureDataOrder, TextureDimension, TextureFormat, TextureViewDescriptor,
        TextureViewDimension,
    },
};
use district::{FLOOR_M, YEAR, index};
use std::f32::consts::TAU;

const RES: usize = 64;
const BINS: usize = 256;
#[derive(Clone, Copy, Default)]
struct Profile {
    slope: f32,
    distance: f32,
    greenery: bool,
}

fn silhouette(session: &Session) -> [Profile; BINS] {
    std::array::from_fn(|i| {
        let (x, z) = (TAU * (i as f32 + 0.5) / BINS as f32).sin_cos();
        let mut high = Profile::default();
        for step in 3..108 {
            let d = step as f32;
            let (a, b) = (x * d, z * d + 15.);
            let j = index(a, b);
            let site = &session.map.sites[j];
            let lot = site
                .lot
                .map(|id| session.snapshot.buildings[id][session.map.lots[id].bay(a, b)]);
            let top = lot.map_or(0., |b| b.levels as f32 * FLOOR_M);
            let leaf = session.snapshot.cells[j].tree * 14.;
            let slope = (top.max(leaf) - 1.65) / d;
            if slope > high.slope {
                high = Profile {
                    slope,
                    distance: d,
                    greenery: leaf > top,
                };
            }
        }
        high
    })
}

fn direction(side: usize, x: f32, y: f32) -> Vec3 {
    match side {
        0 => vec3(1., -y, -x),
        1 => vec3(-1., -y, x),
        2 => vec3(x, 1., y),
        3 => vec3(x, -1., -y),
        4 => vec3(x, -y, 1.),
        _ => vec3(-x, -y, -1.),
    }
    .normalize()
}

fn radiance(profile: &[Profile; BINS], d: Vec3) -> Vec3 {
    if d.y < 0. {
        return vec3(0.14, 0.15, 0.14) * (1. + d.y * 0.69);
    }
    let slope = d.y / d.xz().length().max(0.001);
    let angle = d.x.atan2(d.z).rem_euclid(TAU);
    let i = (angle * BINS as f32 / TAU) as usize % BINS;
    let col = profile[i];
    if slope > col.slope {
        return vec3(1., 0.89, 0.76).lerp(vec3(0.43, 0.68, 0.94), d.y.sqrt());
    }
    if col.greenery {
        return vec3(0.19, 0.28, 0.135) * (1. + 0.78 * d.y);
    }
    let level = (slope * col.distance + 1.65) / FLOOR_M;
    let window = (level.fract() - 0.5).abs() < 0.32
        && ((angle * col.distance / 2.8).fract() - 0.5).abs() < 0.25;
    if window {
        vec3(0.084, 0.118, 0.159)
    } else {
        vec3(0.36, 0.32, 0.261) * (0.6 + d.y * 0.68)
    }
}

fn cube(session: &Session) -> Image {
    let profile = silhouette(session);
    let mut bytes = Vec::with_capacity(6 * RES * RES * 6);
    for face in 0..6 {
        let mut pixels = Vec::with_capacity(RES * RES * 4);
        for j in 0..RES {
            for i in 0..RES {
                let position = |x: usize| (2. * x as f32 + 1.) / RES as f32 - 1.;
                let c = radiance(&profile, direction(face, position(i), position(j)));
                pixels.push(c);
            }
        }
        // Each step progressively blurs the silhouette for rough surfaces.
        let mut side = RES;
        loop {
            for rgb in &pixels {
                bytes.extend(rgb.to_array().map(|v| (255. * v) as u8));
                bytes.push(255);
            }
            if side == 1 {
                break;
            }
            for j in 0..side / 2 {
                for i in 0..side / 2 {
                    let n = 2 * (j * side + i);
                    pixels[j * (side / 2) + i] =
                        (pixels[n] + pixels[n + 1] + pixels[n + side] + pixels[n + side + 1])
                            * 0.25;
                }
            }
            side /= 2;
            pixels.truncate(side * side);
        }
    }
    let mut image = Image::new_uninit(
        Extent3d {
            width: RES as u32,
            height: RES as u32,
            depth_or_array_layers: 6,
        },
        TextureDimension::D2,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.data = Some(bytes);
    image.texture_descriptor.mip_level_count = RES.ilog2() + 1;
    image.texture_view_descriptor = Some(TextureViewDescriptor {
        dimension: Some(TextureViewDimension::Cube),
        ..default()
    });
    image.data_order = TextureDataOrder::LayerMajor;
    image
}

pub fn probe(images: &mut Assets<Image>, session: &Session) -> EnvironmentMapLight {
    let mut light = EnvironmentMapLight::hemispherical_gradient(
        images,
        Color::linear_rgb(0.036, 0.046, 0.059),
        Color::linear_rgb(0.013, 0.014, 0.016),
        Color::linear_rgb(0.004, 0.004, 0.003),
    );
    light.specular_map = images.add(cube(session));
    light
}

pub fn refresh(
    mut last: Local<Option<(u64, u64, usize)>>,
    session: Res<Session>,
    mut images: ResMut<Assets<Image>>,
    mut light: Single<&mut EnvironmentMapLight>,
    mut timer: Local<f32>,
    time: Res<Time<Real>>,
) {
    let exact = session.dial.paused && !session.seeking;
    let key = (
        session.generation,
        if exact {
            session.shown / district::MONTH
        } else {
            session.shown / (5 * YEAR) * 60
        },
        session.snapshot.failures.len(),
    );
    *timer += time.delta_secs();
    if last.is_none() {
        *last = Some(key);
    } else if *last != Some(key) && (exact || *timer > 1.) {
        light.specular_map = images.add(cube(&session));
        *timer = 0.;
        *last = Some(key);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cubemap_covers_all_faces_and_roughness_levels() {
        let view = Session::new(district::Timeline::new(1979));
        let im = cube(&view);
        assert_eq!(im.texture_descriptor.mip_level_count, 7);
        let expected = (0..7).map(|i| (RES >> i).pow(2)).sum::<usize>() * 4 * 6;
        assert_eq!(im.data.unwrap().len(), expected);
    }
}
