use crate::{
    archive::{Quality, Settings},
    clock::Session,
    world::{Finish, Palette},
};
use bevy::{
    anti_alias::fxaa::Fxaa,
    asset::{AssetPath, embedded_asset, embedded_path},
    camera::Hdr,
    core_pipeline::tonemapping::Tonemapping,
    light::{
        CascadeShadowConfigBuilder, DirectionalLightShadowMap, FogVolume, NotShadowCaster,
        VolumetricFog, VolumetricLight,
    },
    math::vec3,
    post_process::bloom::Bloom,
    prelude::*,
    reflect::TypePath,
    render::render_resource::{AsBindGroup, ShaderType},
    render::view::{ColorGrading, ColorGradingGlobal, ColorGradingSection},
    shader::ShaderRef,
};

#[derive(Clone, Debug, Default, ShaderType)]
struct Skies {
    sun: Vec4,
    weather: Vec4,
    horizon: Vec4,
    zenith: Vec4,
}
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
struct Sky {
    #[uniform(0)]
    data: Skies,
}
impl Material for Sky {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(
            AssetPath::from_path_buf(embedded_path!("sky.wesl")).with_source("embedded"),
        )
    }
}
pub struct Atmospherics;
impl Plugin for Atmospherics {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "sky.wesl");
        app.add_plugins(MaterialPlugin::<Sky>::default())
            .add_systems(Startup, setup)
            .add_systems(
                Update,
                (quality, daylight, crate::reflections::refresh)
                    .chain()
                    .after(crate::exposure::adapt),
            );
    }
}
fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut skies: ResMut<Assets<Sky>>,
    mut images: ResMut<Assets<Image>>,
    session: Res<Session>,
) {
    commands.spawn((
        Camera3d::default(),
        crate::reflections::probe(&mut images, &session),
        Hdr,
        Msaa::Off,
        Fxaa::default(),
        Projection::Perspective(PerspectiveProjection {
            fov: 62_f32.to_radians(),
            near: 0.07,
            far: 1050.,
            ..default()
        }),
        Tonemapping::SomewhatBoringDisplayTransform,
        ColorGrading {
            global: ColorGradingGlobal {
                post_saturation: 1.19,
                exposure: 0.29,
                ..default()
            },
            midtones: ColorGradingSection {
                contrast: 1.08,
                ..default()
            },
            ..default()
        },
        DistanceFog::default(),
        Transform::from_xyz(-3.37, 1.69, 17.75).looking_at(vec3(0.2, 5.6, -15.), Vec3::Y),
    ));
    commands.spawn((
        DirectionalLight {
            shadow_maps_enabled: true,
            ..default()
        },
        VolumetricLight,
    ));
    commands.spawn((
        Mesh3d(
            meshes.add(
                Mesh::from(Cuboid::from_size(Vec3::splat(1190.)))
                    .with_inverted_winding()
                    .unwrap(),
            ),
        ),
        MeshMaterial3d(skies.add(Sky { data: default() })),
        NotShadowCaster,
    ));
    commands.spawn((
        FogVolume {
            density_factor: 0.006,
            light_intensity: 0.13,
            ..default()
        },
        Transform::from_xyz(0., 8., 0.).with_scale(vec3(251., 24., 312.)),
    ));
}

fn quality(
    mut commands: Commands,
    settings: Res<Settings>,
    camera: Single<Entity, With<Camera3d>>,
    sun: Single<(Entity, &mut DirectionalLight)>,
    mut resolution: ResMut<DirectionalLightShadowMap>,
    mut previous: Local<Option<Quality>>,
) {
    let q = settings.quality;
    if *previous == Some(q) {
        return;
    }
    *previous = Some(q);
    let (light_id, mut light) = sun.into_inner();
    let (size, n, distance) = match q {
        Quality::Low => (1024, 1, 46.),
        Quality::Medium => (2048, 2, 98.),
        Quality::High => (4096, 3, 161.),
    };
    light.shadow_maps_enabled = true;
    light.shadow_normal_bias = 1.05;
    resolution.size = size;
    commands.entity(light_id).insert(
        CascadeShadowConfigBuilder {
            num_cascades: n,
            first_cascade_far_bound: 24.,
            maximum_distance: distance,
            ..default()
        }
        .build(),
    );
    let mut camera = commands.entity(*camera);
    if q == Quality::High {
        camera.insert(VolumetricFog {
            step_count: 36,
            ambient_intensity: 0.,
            ..default()
        });
    } else {
        camera.remove::<VolumetricFog>();
    }
    if q != Quality::Low {
        camera.insert(Bloom {
            intensity: 0.15,
            ..Bloom::NATURAL
        });
    } else {
        camera.remove::<Bloom>();
    }
}

fn paint(t: Vec3) -> Color {
    Color::linear_rgb(t.x, t.y, t.z)
}
fn daylight(
    session: Res<Session>,
    presentation: Res<crate::exposure::Exposure>,
    settings: Res<Settings>,
    mut ambient: ResMut<GlobalAmbientLight>,
    mut probe: Single<&mut EnvironmentMapLight>,
    mut sunlight: Single<(&mut DirectionalLight, &mut Transform)>,
    mut fog: Single<&mut DistanceFog>,
    sky: Single<&MeshMaterial3d<Sky>>,
    mut skies: ResMut<Assets<Sky>>,
    palette: Res<Palette>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    observer: Res<crate::camera::Observer>,
    mut last: Local<Option<(u64, u64, Quality, u8)>>,
) {
    let t = session.shown;
    let seed = session.map.seed;
    // The marine layer sits low in the street. Thin it gradually when
    // looking down from the rooftops so a block remains legible in plan.
    let altitude = observer.pose.xyz[1].clamp(0., 99.) as u8;
    if !presentation.is_changed() && *last == Some((t, seed, settings.quality, altitude)) {
        return;
    }
    *last = Some((t, seed, settings.quality, altitude));
    let w = presentation.air;
    let day = w.daylight;
    let night = 1. - day;
    let dusk = 1. - (w.sun_height.abs() * 2.25).min(1.);
    let cloud = w.cloud;
    let rain = (w.rain_mm_h * 0.57).min(1.);
    let a = (w.hour - 12.) * std::f32::consts::PI / 12.;
    let dir = vec3(
        0.38 * a.cos() - 0.354 * a.sin(),
        w.sun_height.abs().max(0.04),
        -0.89 * a.cos() - 0.72 * a.sin(),
    )
    .normalize();
    let (sun, transform) = &mut *sunlight;
    transform.look_to(-dir, Vec3::Y);
    sun.color = paint(
        vec3(0.39, 0.61, 1.).lerp(vec3(1., 0.763, 0.466).lerp(vec3(1., 0.45, 0.2), dusk), day),
    );
    sun.illuminance = (8020. * day + 160. * night) * (1. - 0.92 * cloud.powi(2));
    probe.intensity = 55. + day * (1060. - 290. * cloud);
    ambient.brightness = 92. + day * (431. + 339. * cloud);
    ambient.color = paint(vec3(0.37, 0.54, 0.81).lerp(vec3(0.61, 0.804, 1.), day));
    let horizon = vec3(0.043, 0.067, 0.117)
        .lerp(
            vec3(1.42, 1.21, 0.88).lerp(vec3(1.33, 0.72, 0.398), dusk),
            day,
        )
        .lerp(vec3(0.57, 0.69, 0.712), cloud * day * 0.64);
    let zenith = vec3(0.003, 0.008, 0.021)
        .lerp(vec3(0.043, 0.27, 0.58), day)
        .lerp(vec3(0.18, 0.44, 0.62), cloud * day);
    fog.color = paint(horizon * 0.88);
    fog.directional_light_color = Color::linear_rgba(1., 0.86, 0.57, 0.18 * day);
    fog.directional_light_exponent = 10.;
    let high = ((altitude as f32 - 7.) / 60.).clamp(0., 1.);
    let visibility = match settings.quality {
        Quality::Low => 184. + high * 82.,
        Quality::Medium => 298. + high * 220.,
        Quality::High => 328. + high * 274.,
    } * (1. - rain * 0.38 - cloud * 0.14);
    fog.falloff = FogFalloff::from_visibility_squared(visibility);
    if let Some(mut s) = skies.get_mut(&sky.0) {
        s.data = Skies {
            sun: dir.extend(day),
            weather: Vec4::new(
                cloud,
                presentation.cloud_x,
                seed as u32 as f32 % 47. + a.sin() * 1.2,
                dusk,
            ),
            horizon: horizon.extend(1.),
            zenith: zenith.extend(1.),
        };
    }
    let fall = presentation.fall;
    let season = vec3(0.74, 0.87, 0.7)
        .lerp(Vec3::ONE, w.summer)
        .lerp(vec3(1.8, 0.54, 0.23), fall);
    let mut tint = |kind, color: Color, rough: f32| {
        if let Some(mut mat) = materials.get_mut(&palette.handle(kind)) {
            mat.base_color = color;
            mat.perceptual_roughness = rough;
        }
    };
    tint(
        Finish::Leaf,
        paint(season).with_alpha(0.26 + 0.74 * (w.summer * 2.4).min(1.)),
        0.85,
    );
    tint(Finish::Herb, paint(season), 0.89);
    tint(
        Finish::Road,
        paint(Vec3::splat(1. - rain * 0.43)),
        0.88 - rain * 0.56,
    );
}
