//! One static, camera-relative particle mesh. The shader advances drops and
//! flakes in world space and checks the live roof elevation below each one.
use crate::{
    archive::{Quality, Settings},
    clock::Session,
    controls::{Interface, Page},
};
use bevy::{
    asset::{AssetPath, RenderAssetUsages, embedded_asset, embedded_path},
    camera::visibility::NoFrustumCulling,
    light::NotShadowCaster,
    mesh::Indices,
    prelude::*,
    reflect::TypePath,
    render::render_resource::{
        AsBindGroup, Extent3d, PrimitiveTopology, ShaderType, TextureDimension, TextureFormat,
    },
    shader::ShaderRef,
};
use district::{CELL_M, CURB_M, FLOOR_M, H, HALF_X, HALF_Z, W, center, sample};

const DROPS: usize = 4800;

#[derive(Debug, Clone, ShaderType, Default)]
struct Conditions {
    // Seconds of visual motion, m/s wind, fraction of drops, snow fraction.
    fall: Vec4,
    // Offset of first sample, cell spacing, roof encoding range.
    map: Vec4,
    // Radiance and opacity.
    light: Vec4,
}

#[derive(Debug, Clone, TypePath, Asset, AsBindGroup)]
struct Drizzle {
    #[uniform(0)]
    data: Conditions,
    #[texture(1)]
    roof: Handle<Image>,
}

impl Material for Drizzle {
    fn vertex_shader() -> ShaderRef {
        ShaderRef::Path(
            AssetPath::from_path_buf(embedded_path!("air.wesl")).with_source("embedded"),
        )
    }
    fn fragment_shader() -> ShaderRef {
        Self::vertex_shader()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
}

pub struct Air;
impl Plugin for Air {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "air.wesl");
        app.add_plugins(MaterialPlugin::<Drizzle>::default())
            .add_systems(Startup, start)
            .add_systems(
                Update,
                update
                    .after(crate::exposure::adapt)
                    .before(crate::sequence::photograph),
            );
    }
}

fn particles() -> Mesh {
    let mut coords = Vec::with_capacity(DROPS * 4);
    let mut uv = Vec::with_capacity(DROPS * 4);
    let mut indices = Vec::with_capacity(DROPS * 6);
    for d in 0..DROPS {
        let k = d as u64 * 5;
        let v = d as u32 * 4;
        let p = [sample(k), sample(k + 1), sample(k + 2)];
        coords.extend([p; 4]);
        uv.extend([[-1f32, -1.], [1., -1.], [1., 1.], [-1., 1.]]);
        indices.extend([v, v + 1, v + 2, v, v + 2, v + 3]);
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, coords)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
    .with_inserted_indices(Indices::U32(indices))
}

// Project the same crown storage that wets the ground. The mobile part
// above the capillary reserve can keep dripping when open air is dry.
fn crown(tree: f32, leaves: f32, storage: f32) -> [u8; 3] {
    let cover = tree * (0.12 + 0.88 * leaves);
    let mobile = (storage - 0.54 * cover).max(0.);
    [
        (tree * 112.) as u8,
        (cover * 255.) as u8,
        (mobile * 440.) as u8,
    ]
}

fn heights(session: &Session) -> Vec<u8> {
    let leaves = district::phenology(
        session.map.seed,
        session.snapshot.climate,
        session.water_time(),
    );
    session
        .map
        .sites
        .iter()
        .enumerate()
        .flat_map(|(i, site)| {
            let [x, z] = center(i);
            let height = site
                .lot
                .map(|id| {
                    let k = session.map.lots[id].bay(x, z);
                    CURB_M + session.snapshot.buildings[id][k].levels as f32 * FLOOR_M
                })
                .unwrap_or_else(|| site.surface.height());
            let c = session.water()[i];
            let [h, cover, drip] = if session.snapshot.version >= 6 && c.tree > 0.1 {
                crown(
                    c.tree,
                    leaves[c.species(site) as usize].leaves,
                    c.cycle.canopy_mm,
                )
            } else {
                [0; 3]
            };
            [(height * 8.).round() as u8, h, cover, drip]
        })
        .collect()
}

fn start(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Drizzle>>,
    mut images: ResMut<Assets<Image>>,
    session: Res<Session>,
) {
    let roof = images.add(Image::new(
        Extent3d {
            width: W as u32,
            height: H as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        heights(&session),
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::default(),
    ));
    commands.spawn((
        Mesh3d(meshes.add(particles())),
        MeshMaterial3d(materials.add(Drizzle {
            data: default(),
            roof,
        })),
        Visibility::Hidden,
        NoFrustumCulling,
        NotShadowCaster,
    ));
}

#[derive(Default)]
struct AirState {
    roof: Option<(u64, usize, u64)>,
    dripping: bool,
    phase: f32,
}
fn update(
    particles: Single<(&MeshMaterial3d<Drizzle>, &mut Visibility)>,
    mut state: Local<AirState>,
    mut materials: ResMut<Assets<Drizzle>>,
    mut images: ResMut<Assets<Image>>,
    session: Res<Session>,
    settings: Res<Settings>,
    ui: Res<Interface>,
    clock: Res<Time<Real>>,
    presentation: Res<crate::exposure::Exposure>,
    track: Res<crate::sequence::Sequence>,
) {
    let w = presentation.air;
    let (handle, mut visible) = particles.into_inner();
    let key = (
        session.generation,
        session.snapshot.failures.len(),
        session.water_time(),
    );
    if state.roof == Some(key) && w.rain_mm_h < 0.004 && !state.dripping {
        visible.set_if_neq(Visibility::Hidden);
        return;
    }
    let Some(mut drops) = materials.get_mut(&handle.0) else {
        return;
    };
    if state.roof != Some(key) {
        if let Some(mut roof) = images.get_mut(&drops.roof) {
            let map = heights(&session);
            state.dripping = map.as_chunks::<4>().0.iter().any(|v| v[3] > 0);
            roof.data = Some(map);
        }
        state.roof = Some(key);
    }
    if w.rain_mm_h < 0.004 && !state.dripping {
        if *visible != Visibility::Hidden {
            *visible = Visibility::Hidden;
        }
        return;
    }
    if *visible != Visibility::Visible {
        *visible = Visibility::Visible;
    }
    if let Some(t) = track.time() {
        state.phase = t;
    } else if settings.motion && !session.dial.paused && ui.page == Page::World {
        state.phase = (state.phase + clock.delta_secs().min(0.25)) % 4096.;
    }
    let amount = match settings.quality {
        Quality::Low => 0.57,
        Quality::Medium => 0.85,
        Quality::High | Quality::Ultra | Quality::Extreme => 1.,
    };
    let density = (0.21 + 0.41 * w.rain_mm_h).min(1.) * amount * (w.rain_mm_h * 8.).min(1.);
    let snow = district::snow_fraction(w.temp_c);
    let light = Vec3::new(0.63, 0.76, 0.88).lerp(Vec3::ONE, snow) * (0.15 + 0.87 * w.daylight);
    drops.data = Conditions {
        fall: Vec4::new(state.phase, w.wind_ms, density, snow),
        map: Vec4::new(HALF_X, HALF_Z, CELL_M, 255. / 8.),
        light: light.extend(0.29 + 0.38 * snow),
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn droplets_start_only_above_the_capillary_reserve() {
        assert_eq!(crown(1., 1., 0.54), [112, 255, 0]);
        assert_eq!(crown(1., 1., 1.85)[2], 255);
        assert!(crown(1., 0., 0.2)[2] > 0);
        assert!(crown(1., 0., 0.)[1] < crown(1., 1., 0.)[1]);
    }
}
