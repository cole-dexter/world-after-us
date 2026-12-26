use crate::{
    archive::{Quality, Settings},
    clock::Session,
    world::{Finish, Palette},
};
use bevy::{
    anti_alias::{
        contrast_adaptive_sharpening::ContrastAdaptiveSharpening, fxaa::Fxaa,
        taa::TemporalAntiAliasing,
    },
    asset::{AssetPath, embedded_asset, embedded_path},
    camera::Hdr,
    core_pipeline::{
        prepass::{DeferredPrepass, DepthPrepass, MotionVectorPrepass, NormalPrepass},
        tonemapping::Tonemapping,
    },
    image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor},
    light::{
        CascadeShadowConfigBuilder, DirectionalLightShadowMap, FogVolume, NotShadowCaster,
        ShadowFilteringMethod, VolumetricFog, VolumetricLight,
    },
    material::OpaqueRendererMethod,
    math::vec3,
    pbr::{
        ContactShadows, ScreenSpaceAmbientOcclusion, ScreenSpaceAmbientOcclusionQualityLevel,
        ScreenSpaceReflections,
    },
    post_process::bloom::Bloom,
    prelude::*,
    reflect::TypePath,
    render::camera::{MipBias, TemporalJitter},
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
    #[texture(1)]
    #[sampler(2)]
    clouds: Handle<Image>,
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
                (
                    quality,
                    daylight,
                    invalidate_history,
                    crate::reflections::refresh,
                )
                    .chain()
                    .after(crate::exposure::adapt),
            );
    }
}
fn sky_texture() -> Image {
    let pixels =
        crate::world::surfaces::jpeg(include_bytes!("../assets/scans/kloofendal.jpg"), 4096, 1024);
    let mut sky = Image::from_dynamic(
        image::DynamicImage::ImageRgb8(image::RgbImage::from_raw(4096, 1024, pixels).unwrap()),
        true,
        bevy::asset::RenderAssetUsages::RENDER_WORLD,
    );
    sky.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        ..ImageSamplerDescriptor::linear()
    });
    sky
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
        Tonemapping::AcesFitted,
        ColorGrading {
            global: ColorGradingGlobal {
                post_saturation: 0.967,
                exposure: 0.51,
                ..default()
            },
            midtones: ColorGradingSection {
                contrast: 1.052,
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
        MeshMaterial3d(skies.add(Sky {
            data: default(),
            clouds: images.add(sky_texture()),
        })),
        NotShadowCaster,
    ));
    commands.spawn((
        FogVolume {
            density_factor: 0.0036,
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
    palette: Res<Palette>,
    mut materials: ResMut<Assets<crate::irradiance::Surface>>,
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
        Quality::Medium => (2048, 3, 106.),
        Quality::High => (4096, 4, 180.),
    };
    light.shadow_maps_enabled = true;
    light.shadow_normal_bias = if q == Quality::Low { 0.85 } else { 0.54 };
    light.contact_shadows_enabled = q == Quality::High;
    light.soft_shadow_size = (q == Quality::High).then_some(13.0);
    resolution.size = size;
    commands.entity(light_id).insert(
        CascadeShadowConfigBuilder {
            num_cascades: n,
            first_cascade_far_bound: 13.,
            maximum_distance: distance,
            ..default()
        }
        .build(),
    );
    let mut camera = commands.entity(*camera);
    // Keep alpha-blended panes and other meshes on the forward path.
    // Only reflective opaque surfaces write the G-buffer on High.
    for kind in [Finish::Water, Finish::Glass, Finish::Road, Finish::Metal] {
        if let Some(mut mat) = materials.get_mut(&palette.handle(kind)) {
            mat.base.opaque_render_method = if q == Quality::High {
                OpaqueRendererMethod::Deferred
            } else {
                OpaqueRendererMethod::Forward
            };
        }
    }
    if q == Quality::High {
        camera.insert(ContactShadows {
            linear_steps: 14,
            length: 0.32,
            thickness: 0.072,
        });
        camera.insert(ScreenSpaceReflections {
            linear_steps: 18,
            max_perceptual_roughness: 0.25..0.38,
            ..default()
        });
        camera.insert(VolumetricFog {
            step_count: 36,
            ambient_intensity: 0.,
            ..default()
        });
    } else {
        camera.remove::<(
            VolumetricFog,
            ScreenSpaceReflections,
            DeferredPrepass,
            ContactShadows,
        )>();
    }
    if q != Quality::Low {
        camera.remove::<Fxaa>();
        camera.insert((
            TemporalAntiAliasing::default(),
            MipBias(-0.83),
            ShadowFilteringMethod::Temporal,
            ContrastAdaptiveSharpening {
                sharpening_strength: 0.66,
                ..default()
            },
        ));
        camera.insert(ScreenSpaceAmbientOcclusion {
            quality_level: if q == Quality::High {
                ScreenSpaceAmbientOcclusionQualityLevel::High
            } else {
                ScreenSpaceAmbientOcclusionQualityLevel::Medium
            },
            radius: 1.18,
            constant_object_thickness: 0.38,
        });
        camera.insert(Bloom {
            intensity: 0.064,
            ..Bloom::NATURAL
        });
    } else {
        camera.insert((Fxaa::default(), ShadowFilteringMethod::Gaussian));
        camera.remove::<(
            TemporalAntiAliasing,
            MipBias,
            TemporalJitter,
            MotionVectorPrepass,
            ContrastAdaptiveSharpening,
            Bloom,
            ScreenSpaceAmbientOcclusion,
            DepthPrepass,
            NormalPrepass,
        )>();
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
    mut materials: ResMut<Assets<crate::irradiance::Surface>>,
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
    let [x, _, z] = district::solar_direction(w.hour, w.declination);
    // A dim night key below civil twilight stands in for moonlight.
    let dir = vec3(x, w.sun_height.abs().max(0.028), z).normalize();
    let (sun, transform) = &mut *sunlight;
    transform.look_to(-dir, Vec3::Y);
    sun.color = paint(
        vec3(0.39, 0.61, 1.).lerp(vec3(1., 0.852, 0.658).lerp(vec3(1., 0.45, 0.2), dusk), day),
    );
    sun.illuminance = (10380. * day + 160. * night) * (1. - 0.99 * cloud.powi(2));
    probe.intensity = 55. + day * (1100. - 247. * cloud);
    ambient.brightness = 115. + day * (817. + 520. * cloud);
    ambient.color = paint(vec3(0.37, 0.54, 0.81).lerp(vec3(0.75, 0.875, 1.), day));
    let horizon = vec3(0.043, 0.067, 0.117)
        .lerp(
            vec3(1.15, 1.18, 1.20).lerp(vec3(1.33, 0.72, 0.398), dusk),
            day,
        )
        .lerp(vec3(0.57, 0.69, 0.712), cloud * day * 0.64);
    let zenith = vec3(0.003, 0.008, 0.021)
        .lerp(vec3(0.037, 0.154, 0.398), day)
        .lerp(vec3(0.21, 0.34, 0.46), cloud * day);
    fog.color = paint(horizon * 0.61);
    fog.directional_light_color = Color::linear_rgba(1., 0.87, 0.66, 0.086 * day);
    fog.directional_light_exponent = 10.;
    let high = ((altitude as f32 - 7.) / 60.).clamp(0., 1.);
    let visibility = match settings.quality {
        Quality::Low => 184. + high * 82.,
        Quality::Medium => 397. + high * 215.,
        Quality::High => 438. + high * 265.,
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
            mat.base.base_color = color;
            mat.base.perceptual_roughness = rough;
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
        paint(Vec3::splat(
            1. - presentation.pavement
                * if settings.quality == Quality::Low {
                    0.47
                } else {
                    0.21
                },
        )),
        if settings.quality == Quality::Low {
            1. - presentation.pavement * 0.67
        } else {
            1.
        },
    );
}

// A jump changes both the camera and the visible geometry. Never carry
// temporal history from the last viewpoint into a newly loaded scene.
fn invalidate_history(
    session: Res<Session>,
    observer: Res<crate::camera::Observer>,
    mut taa: Query<&mut TemporalAntiAliasing>,
    mut last: Local<Option<(u64, u64, Vec3, Quat)>>,
) {
    let pose = observer.transform();
    let now = (
        session.generation,
        session.shown,
        pose.translation,
        pose.rotation,
    );
    if let Some((generation, t, p, r)) = last.replace(now)
        && (generation != now.0
            || t.abs_diff(now.1) >= district::MONTH
            || p.distance_squared(now.2) > 9.
            || r.dot(now.3).abs() < 0.965)
        && let Ok(mut history) = taa.single_mut()
    {
        history.reset = true;
    }
}
