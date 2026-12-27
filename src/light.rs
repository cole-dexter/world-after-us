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
        ScreenSpaceReflections, ScreenSpaceTransmission,
    },
    post_process::{bloom::Bloom, dof::DepthOfField},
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
pub const FIELD_OF_VIEW: f32 = 62.;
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
                    lens,
                    invalidate_history,
                    crate::reflections::refresh,
                )
                    .chain()
                    .after(crate::exposure::adapt),
            );
    }
}
#[derive(Resource)]
pub(crate) struct CloudMap(pub Handle<Image>);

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
    eye: Res<crate::camera::Observer>,
    options: Res<crate::args::Options>,
    mut captures: ResMut<crate::diagnostics::Captures>,
) {
    let mut camera = commands.spawn((
        Camera3d::default(),
        crate::reflections::probe(&mut images, &session, &eye),
        Hdr,
        Msaa::Off,
        Fxaa::default(),
        Projection::Perspective(PerspectiveProjection {
            fov: FIELD_OF_VIEW.to_radians(),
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
    if options.offscreen {
        let (width, height) = options.size;
        let mut image = Image::new_target_texture(
            width,
            height,
            bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
            None,
        );
        image.texture_descriptor.usage |= bevy::render::render_resource::TextureUsages::COPY_SRC;
        let target = images.add(image);
        camera.insert((
            bevy::camera::RenderTarget::Image(target.clone().into()),
            IsDefaultUiCamera,
        ));
        captures.buffer = Some(target);
    }
    commands.spawn((
        DirectionalLight {
            shadow_maps_enabled: true,
            ..default()
        },
        VolumetricLight,
    ));
    let clouds = images.add(sky_texture());
    commands.insert_resource(CloudMap(clouds.clone()));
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
            clouds,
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
    let ultra = q.cinematic();
    if *previous == Some(q) {
        return;
    }
    *previous = Some(q);
    let (light_id, mut light) = sun.into_inner();
    let (size, n, distance) = match q {
        Quality::Low => (1024, 1, 46.),
        Quality::Medium => (2048, 3, 106.),
        Quality::High => (4096, 4, 180.),
        Quality::Ultra => (4096, 4, 224.),
        Quality::Extreme => (4096, 4, 240.),
    };
    light.shadow_maps_enabled = true;
    light.shadow_normal_bias = if q == Quality::Low { 0.85 } else { 0.54 };
    light.contact_shadows_enabled = q.advanced();
    light.soft_shadow_size = (q.advanced()).then_some(13.0);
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
            mat.base.opaque_render_method = if q.advanced() {
                OpaqueRendererMethod::Deferred
            } else {
                OpaqueRendererMethod::Forward
            };
        }
    }
    // Floodwater uses a forward pass over the already-lit opaque scene.
    if let Some(mut pond) = materials.get_mut(&palette.handle(Finish::Pond)) {
        pond.base.specular_transmission = if q.advanced() { 0.18 } else { 0. };
        pond.base.ior = 1.333;
        pond.base.thickness = 0.012;
        pond.base.metallic = 0.;
        pond.base.reflectance = 0.354;
    }
    if q.advanced() {
        camera.insert(ScreenSpaceTransmission::default());
        camera.insert(ContactShadows {
            linear_steps: if ultra { 26 } else { 14 },
            length: 0.32,
            thickness: 0.072,
        });
        camera.insert(ScreenSpaceReflections {
            linear_steps: if ultra { 44 } else { 18 },
            max_perceptual_roughness: 0.25..0.38,
            ..default()
        });
        camera.insert(VolumetricFog {
            step_count: if ultra { 64 } else { 36 },
            ambient_intensity: 0.,
            ..default()
        });
    } else {
        camera.remove::<(
            VolumetricFog,
            ScreenSpaceTransmission,
            ScreenSpaceReflections,
            DeferredPrepass,
            ContactShadows,
        )>();
    }
    if ultra {
        camera.insert(DepthOfField {
            aperture_f_stops: 3.5,
            sensor_height: 0.024,
            focal_distance: 6.,
            max_circle_of_confusion_diameter: 4.,
            max_depth: 250.,
            ..default()
        });
    } else {
        camera.remove::<DepthOfField>();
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
            quality_level: if ultra {
                ScreenSpaceAmbientOcclusionQualityLevel::Ultra
            } else if q.advanced() {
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

// Relative optical air mass (Kasten & Young, 1989), then Beer–Lambert
// attenuation using representative red, green and blue optical depths.
pub(crate) fn extinction(height: f32) -> Vec3 {
    let mu = height.clamp(0., 1.);
    let alt = mu.asin().to_degrees();
    let mass = 1. / (mu + 0.50572 * (6.07995 + alt).powf(-1.6364));
    (vec3(-0.118, -0.183, -0.317) * mass).exp()
}

// Meter a small footprint around the viewer. Use the same deterministic
// reading for camera cuts, saved worlds and slow walks through deep shade.
fn lens(
    session: Res<Session>,
    eye: Res<crate::camera::Observer>,
    exposure: Res<crate::exposure::Exposure>,
    mut camera: Single<(&mut ColorGrading, Option<&mut DepthOfField>), With<Camera3d>>,
) {
    let transform = eye.transform();
    let p = transform.translation;
    let dir = *transform.forward();
    let obstruction = |p: Vec3| {
        let id = district::index(p.x, p.z);
        let roof = session.map.sites[id].lot.map_or(0., |lot| {
            let bay = session.map.lots[lot].bay(p.x, p.z);
            session.snapshot.buildings[lot][bay].levels as f32 * district::FLOOR_M
        });
        let c = &session.snapshot.cells[id];
        let foliage = exposure.canopy[c.species(&session.map.sites[id]) as usize].leaves;
        let leaves = c.tree * 14. * (0.18 + 0.82 * foliage);
        (roof, leaves)
    };
    let (grade, focus) = &mut *camera;
    let mut cover = 0.;
    for offset in [Vec3::ZERO, Vec3::X, -Vec3::X, Vec3::Z, -Vec3::Z] {
        let (roof, leaves) = obstruction(p + offset * 4.);
        cover += ((roof.max(leaves * 0.83) - p.y) / 8.).clamp(0., 1.);
    }
    let air = exposure.air;
    let ev = 0.43 + 0.091 * cover + 0.19 * air.cloud + 0.14 * (1. - air.daylight) - 0.21 * dir.y;
    if (grade.global.exposure - ev).abs() > 0.001 {
        grade.global.exposure = ev;
    }
    if let Some(lens) = focus {
        let mut distance = 17.;
        for i in 2..68 {
            let sample = p + dir * (i as f32 * 0.25);
            if sample.y < obstruction(sample).0.max(0.12) {
                distance = (i as f32 * 0.25).max(2.8);
                break;
            }
        }
        if lens.focal_distance != distance {
            lens.focal_distance = distance;
        }
    }
}

fn paint(t: Vec3) -> Color {
    Color::linear_rgb(t.x, t.y, t.z)
}
// Multipliers over the linear green pigment already supplied by each
// prototype. Late senescence favours copper, vermilion, gold and straw.
pub(crate) fn crown_tint(species: usize, state: district::Phenology) -> Vec3 {
    let ripe = [
        vec3(2.63, 0.63, 0.30),
        vec3(3.75, 0.25, 0.28),
        Vec3::ONE,
        vec3(2.56, 1.29, 0.17),
        vec3(3.05, 1.37, 0.42),
    ][species];
    Vec3::ONE
        .lerp(vec3(1.42, 1.36, 0.74), state.flush)
        .lerp(ripe, state.colour)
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
    let transmittance = extinction(w.sun_height);
    let direct = vec3(1., 0.952, 0.915) * transmittance;
    sun.color = paint(vec3(0.39, 0.61, 1.).lerp(direct / direct.x.max(0.001), day));
    sun.illuminance = (13200. * day * direct.x + 160. * night) * (1. - 0.992 * cloud.powi(2));
    probe.intensity = 55. + day * (1100. - 247. * cloud);
    ambient.brightness = 115. + day * (688. + 598. * cloud) * (1. - 0.28 * dusk);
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
        Quality::High | Quality::Ultra | Quality::Extreme => 438. + high * 265.,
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
            zenith: zenith.extend(direct.x),
        };
    }
    for (i, (id, state)) in palette.crowns.iter().zip(presentation.canopy).enumerate() {
        if let Some(mut mat) = materials.get_mut(id) {
            let tint = crown_tint(i, state);
            // The same standard mask is applied in colour and shadow passes.
            // Each atlas blade stores a different release rank in its alpha.
            let cutoff = 1. - 0.53 * state.leaves;
            mat.base.base_color = paint(tint).with_alpha(if state.leaves <= 0. {
                0.
            } else {
                0.47 / cutoff
            });
        }
    }
    let fall = presentation.canopy[1]
        .colour
        .max(presentation.canopy[1].fall);
    let season = vec3(0.74, 0.87, 0.7)
        .lerp(Vec3::ONE, w.summer)
        .lerp(vec3(1.8, 0.54, 0.23), fall);
    let mut tint = |kind, color: Color, rough: f32| {
        if let Some(mut mat) = materials.get_mut(&palette.handle(kind)) {
            mat.base.base_color = color;
            mat.base.perceptual_roughness = rough;
        }
    };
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn long_optical_path_filters_blue_first() {
        let low = extinction(0.12);
        let high = extinction(0.91);
        assert!(low.is_finite() && high.max_element() < 1.);
        assert!(low.x > low.y && low.y > low.z && low.z > 0.);
        assert!(low.x / low.z > high.x / high.z);
        assert!(high.cmpgt(low).all());
        assert_eq!(extinction(-0.001), extinction(0.));
    }
}
