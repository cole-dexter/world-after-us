//! Sky visibility at four heights, interpolated in the material shader.
//! Derived alongside the meshes, without touching a save or the simulation.
mod transfer;
mod volume;
use crate::{
    archive::{Quality, Settings},
    clock::Session,
    controls::{Interface, Page},
    exposure::Exposure,
    world::{Finish, Palette},
};
use bevy::{
    asset::{AssetPath, embedded_asset, embedded_path},
    image::{ImageSampler, ImageSamplerDescriptor},
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::{AsBindGroup, Extent3d, TextureDimension, TextureFormat},
    shader::ShaderRef,
};
use district::{CELL_M, FLOOR_M, H, W, center};
pub(crate) use volume::Field;

const BANDS: usize = 12;
pub type Surface = ExtendedMaterial<StandardMaterial, SiteLight>;

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct SiteLight {
    #[uniform(100)]
    // Material family, wet film, liquid precipitation, motion phase.
    optics: Vec4,
    #[texture(101)]
    #[sampler(102)]
    sky: Handle<Image>,
    // Diffuse sky colour, then the share left to the local reflection
    // estimate after accounting for the High preset's screen-space pass.
    #[uniform(103)]
    incident: Vec4,
    #[uniform(104)]
    sun: Vec4,
    #[uniform(105)]
    winds: Vec4,
    #[texture(106)]
    #[sampler(107)]
    clouds: Option<Handle<Image>>,
    #[texture(108, dimension = "3d")]
    #[sampler(109)]
    local: Option<Handle<Image>>,
    #[uniform(110)]
    origin: Vec4,
    #[uniform(111)]
    waves: [Vec4; crate::swell::COUNT],
    #[uniform(112)]
    berths: [Vec4; 4],
    #[uniform(113)]
    tide: Vec4,
}
impl MaterialExtension for SiteLight {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(
            AssetPath::from_path_buf(embedded_path!("surface.wesl")).with_source("embedded"),
        )
    }
    fn deferred_fragment_shader() -> ShaderRef {
        Self::fragment_shader()
    }
}
impl SiteLight {
    pub fn new(kind: Finish, sky: Handle<Image>) -> Self {
        use Finish::*;
        let family = match kind {
            Stone | Brick | Render | Ashlar | Spall | Scree => 1.,
            Road => 2.,
            Glass | Pane => 3.,
            Water => 4.,
            Pond => 5.,
            Herb | Leaf | Evergreen => 6.,
            Metal => 7.,
            Enamel => 8.,
            Oxide | Rubber | Deadwood => 9.,
            Silt | Loam => 10.,
            Powder => 11.,
            _ => 0.,
        };
        Self {
            optics: Vec4::new(family, 0., 0., 0.),
            sky,
            incident: Vec4::ZERO,
            sun: Vec4::ZERO,
            winds: Vec4::ZERO,
            clouds: None,
            local: None,
            origin: Vec4::ZERO,
            waves: [Vec4::ZERO; crate::swell::COUNT],
            berths: [Vec4::ZERO; 4],
            tide: Vec4::ZERO,
        }
    }
}

pub struct LocalLight;
impl Plugin for LocalLight {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "surface.wesl");
        app.add_plugins(MaterialPlugin::<Surface>::default())
            .init_resource::<Field>()
            .add_systems(
                Update,
                (volume::gather, update)
                    .chain()
                    .after(crate::world::stream)
                    .before(crate::diagnostics::record),
            );
    }
}

#[derive(Default, Copy, Clone)]
struct Column {
    roof: f32,
    crown: f32,
    foliage: f32,
    leaf_colour: Vec3,
    paint: Vec3,
}

fn columns(session: &Session) -> Vec<Column> {
    let season = district::phenology(
        session.map.seed,
        session.snapshot.climate,
        session.shown / 900 * 900,
    );
    session
        .map
        .sites
        .iter()
        .enumerate()
        .map(|(i, site)| {
            let [x, z] = center(i);
            let roof = site.lot.map_or(0., |id| {
                let bay = session.map.lots[id].bay(x, z);
                session.snapshot.buildings[id][bay].levels as f32 * FLOOR_M
            });
            let cell = &session.snapshot.cells[i];
            let tree = cell.tree;
            let species = cell.species(site) as usize;
            let phase = season[species];
            let stand = session.snapshot.land.bed.get(i).map(|b| b.stand);
            let height = stand.map_or(tree * 14., |t| t.height_m(cell.species(site)));
            let cover = stand.map_or(1., |s| {
                let [w, e, n, s] = s.crown;
                ((w + e) * (n + s) * std::f32::consts::FRAC_PI_4 / district::AREA_M2).min(1.)
            });
            let paint = site.lot.map_or(Vec3::ZERO, |id| {
                let l = &session.map.lots[id];
                crate::world::architecture::reflectance(
                    l,
                    session.snapshot.buildings[id][l.bay(x, z)],
                )
            });
            Column {
                roof,
                paint,
                foliage: phase.leaves * cover,
                leaf_colour: Vec3::new(0.11, 0.24, 0.055)
                    * crate::light::crown_tint(species, phase),
                crown: if tree > 0.18 && cover > 0.06 {
                    height
                } else {
                    0.
                },
            }
        })
        .collect()
}

// A horizon of elevation a excludes sin²(a) of the cosine-weighted
// hemisphere in that direction. Take the greatest obstruction along each
// spoke, not their sum. Porous crowns intercept only part of the light.
fn visible(grid: &[Column], i: usize) -> Vec4 {
    const HEIGHTS: Vec4 = Vec4::new(0.2, 4., 10., 18.);
    let mut sum = Vec4::ZERO;
    for (dx, dz) in [
        (1, 0),
        (1, 1),
        (0, 1),
        (-1, 1),
        (-1, 0),
        (-1, -1),
        (0, -1),
        (1, -1),
    ] {
        let mut blocked = Vec4::ZERO;
        let span = CELL_M * CELL_M * (dx * dx + dz * dz) as f32;
        for step in [1, 2, 3, 5, 8] {
            let x = (i % W) as i32 + step * dx;
            let z = (i / W) as i32 + step * dz;
            if !(0..W as i32).contains(&x) || !(0..H as i32).contains(&z) {
                break;
            }
            let s = grid[z as usize * W + x as usize];
            let d2 = span * (step * step) as f32;
            let occluder = |height| {
                let h = (Vec4::splat(height) - HEIGHTS).max(Vec4::ZERO);
                h * h / (h * h + Vec4::splat(d2))
            };
            if s.roof > 0. {
                blocked = blocked.max(occluder(s.roof));
            }
            if s.crown > 0. {
                blocked = blocked.max(occluder(s.crown) * (0.095 + 0.425 * s.foliage));
            }
        }
        sum += blocked;
    }
    Vec4::ONE - sum * 0.125
}

pub fn field(session: &Session) -> Image {
    let grid = columns(session);
    let mut pixels: Vec<u8> = (0..grid.len())
        .flat_map(|i| {
            visible(&grid, i)
                .to_array()
                .map(|v| (255. * v).round() as u8)
        })
        .collect();
    // Second band of the light atlas. Eight steps per metre,
    // normalized pond depth and a constant tint key for each building.
    for (i, col) in grid.iter().enumerate() {
        let site = &session.map.sites[i];
        let key = site.lot.map_or(site.key, |id| session.map.lots[id].key);
        pixels.extend([
            (col.roof * 8.).round() as u8,
            (col.crown * 8.).round() as u8,
            (session.water()[i].pool * 12.75).round() as u8,
            (district::sample(key) * 255.) as u8,
        ]);
    }
    transfer::bake(session, &grid, &mut pixels);
    // Last band stores moisture, foundation water, canopy water and snow.
    for (i, c) in session.water().iter().enumerate() {
        let cellar = session.map.sites[i].lot.map_or(0., |id| {
            let lot = &session.map.lots[id];
            let [x, z] = center(i);
            session.water()[lot.roof[lot.bay(x, z)]].cycle.basement_mm
        });
        pixels.extend([
            (c.wet * 255.) as u8,
            (cellar * 8.) as u8,
            (c.cycle.canopy_mm * 305.) as u8,
            (c.cycle.branch_snow_mm * 180.) as u8,
        ]);
    }
    let mut im = Image::new(
        Extent3d {
            width: W as u32,
            height: (BANDS * H) as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8Unorm,
        bevy::asset::RenderAssetUsages::RENDER_WORLD,
    );
    im.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor::linear());
    im
}

#[derive(Default)]
struct State {
    key: Option<(u64, u64, u64, usize)>,
    elapsed: f32,
    phase: f32,
    origin: Option<(u64, u64)>,
}

fn update(
    session: Res<Session>,
    presentation: Res<Exposure>,
    settings: Res<Settings>,
    palette: Res<Palette>,
    deck: Res<crate::light::CloudMap>,
    mut images: ResMut<Assets<Image>>,
    mut mats: ResMut<Assets<Surface>>,
    local: Res<Field>,
    mut state: Local<State>,
    time: Res<Time<Real>>,
    track: Res<crate::sequence::Sequence>,
    ui: Res<Interface>,
    basin: Query<&mut bevy::mesh::morph::MeshMorphWeights, With<crate::swell::Roadstead>>,
) {
    let key = (
        session.generation,
        session.shown / 900,
        session.water_time(),
        session.snapshot.failures.len(),
    );
    state.elapsed += time.delta_secs();
    let exact = session.dial.paused && !session.seeking;
    let mut changed = None;
    if state.key.is_none() {
        state.key = Some(key);
    } else if state.key != Some(key) && (exact || state.elapsed > 0.5) {
        changed = Some(images.add(field(&session)));
        state.elapsed = 0.;
        state.key = Some(key);
    }
    let anchor = (session.generation, session.shown);
    if state
        .origin
        .is_none_or(|s| s.0 != session.generation || (exact && s != anchor))
    {
        state.phase = (session.shown % 10_800) as f32;
    }
    state.origin = Some(anchor);
    if let Some(t) = track.time() {
        state.phase = t;
    } else if settings.motion && !session.dial.paused && ui.page == Page::World {
        state.phase = (state.phase + time.delta_secs().min(0.25)) % 10800.;
    }
    let rain = (presentation.air.rain_mm_h * 0.65).min(1.) * (1. - presentation.air.solid_fraction);
    let air = presentation.air;
    let sunset = (1. - 2.25 * air.sun_height.abs()).max(0.);
    let incident = Vec3::new(0.025, 0.041, 0.075).lerp(
        Vec3::new(0.66, 0.84, 1.)
            .lerp(Vec3::new(1., 0.63, 0.39), sunset)
            .lerp(Vec3::new(0.54, 0.61, 0.68), air.cloud.powi(2)),
        air.daylight,
    );
    let reflect = if settings.quality.advanced() {
        0.38
    } else {
        1.
    };
    let sun =
        Vec3::from_array(district::solar_direction(air.hour, air.declination)).extend(air.cloud);
    let winds = Vec4::new(
        presentation.cloud_x,
        session.map.seed as u32 as f32 % 47.
            + ((air.hour - 12.) * std::f32::consts::PI / 12.).sin() * 1.2,
        match settings.quality {
            Quality::Low => 0.,
            Quality::Medium => 1.,
            Quality::High => 2.,
            Quality::Ultra => 3.,
            Quality::Extreme => 4.,
        },
        air.daylight,
    );
    crate::swell::animate(
        basin,
        crate::swell::weights(
            session.snapshot.climate,
            session.shown,
            air.wind_ms,
            state.phase,
        ),
    );
    let berths = crate::swell::decks(&session.snapshot);
    let tide = crate::swell::aeration(session.snapshot.climate, session.shown, air.wind_ms);
    let waves = crate::swell::train(
        session.snapshot.climate,
        session.shown,
        air.wind_ms,
        state.phase,
    );
    for id in
        palette
            .surfaces
            .iter()
            .chain([&palette.crowns[1], &palette.crowns[3], &palette.crowns[4]])
    {
        let Some(mat) = mats.get(id) else {
            continue;
        };
        let old = mat.extension.optics;
        let mut optics = old;
        // Low keeps sky occlusion, skips the extra fine surface response.
        optics.x = if settings.quality == Quality::Low {
            -old.x.abs()
        } else {
            old.x.abs()
        };
        if optics.x != 0. {
            optics.y = presentation.pavement;
            optics.z = rain;
            if matches!(optics.x, 4. | 5.) || ((2. ..=3.).contains(&optics.x) && rain > 0.) {
                optics.w = state.phase;
            }
        }
        let light = if optics.x == 5. {
            incident.extend(1.)
        } else if (2. ..=5.).contains(&optics.x) || optics.x == 8. {
            incident.extend(reflect)
        } else {
            Vec4::ZERO
        };
        let layers = if mat.base.depth_map.is_some() && settings.quality.advanced() {
            if settings.quality.cinematic() {
                32.
            } else {
                14.
            }
        } else {
            0.
        };
        if (optics != old
            || (optics.x == 4.
                && (mat.extension.waves != waves
                    || mat.extension.tide != tide
                    || mat.extension.berths != berths))
            || mat.extension.local != local.image
            || mat.extension.origin != local.bounds
            || mat.extension.clouds.is_none()
            || mat.extension.sun != sun
            || mat.extension.winds != winds
            || mat.extension.incident != light
            || changed.is_some()
            || mat.base.max_parallax_layer_count != layers)
            && let Some(mut mat) = mats.get_mut(id)
        {
            mat.base.max_parallax_layer_count = layers;
            mat.extension.optics = optics;
            mat.extension.sun = sun;
            mat.extension.local = local.image.clone();
            mat.extension.origin = local.bounds;
            mat.extension.winds = winds;
            if optics.x == 4. {
                mat.extension.waves = waves;
                mat.extension.tide = tide;
                mat.extension.berths = berths;
            }
            mat.extension.clouds = Some(deck.0.clone());
            mat.extension.incident = light;
            if let Some(im) = &changed {
                mat.extension.sky = im.clone();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cloud_projection_matches_sky_and_receivers() {
        let layers = |shader: &'static str| {
            shader
                .split_once("fn jitter")
                .unwrap()
                .1
                .split_once("return vec2<f32>(1.0-(1.0-high)")
                .unwrap()
                .0
        };
        assert_eq!(
            layers(include_str!("surface.wesl")),
            layers(include_str!("sky.wesl"))
        );
    }

    #[test]
    fn field_matches_live_roofs_and_retained_water() {
        use district::{CELLS, DEFAULT_SEED, Timeline};
        let mut view = Session::new(Timeline::new(DEFAULT_SEED));
        let i = view.map.sites.iter().position(|s| s.lot.is_some()).unwrap();
        let before = field(&view).data.unwrap();
        let offset = 4 * (CELLS + i);
        assert_eq!(before.len(), 4 * BANDS * CELLS);
        assert!(before[offset] > 0);
        let id = view.map.sites[i].lot.unwrap();
        let [x, z] = center(i);
        let k = view.map.lots[id].bay(x, z);
        let snapshot = std::sync::Arc::make_mut(&mut view.snapshot);
        snapshot.buildings[id][k].levels = 0;
        snapshot.cells[i].pool = 10.;
        snapshot.cells[i].cycle.canopy_mm = 0.5;
        snapshot.cells[i].cycle.branch_snow_mm = 1.;
        snapshot.cells[view.map.lots[id].roof[k]].cycle.basement_mm = 21.;
        let after = field(&view).data.unwrap();
        assert_eq!(after[offset], 0);
        assert_eq!(after[offset + 2], 128);
        assert_eq!(after[offset + 3], before[offset + 3]);
        let water = 4 * (11 * CELLS + i);
        assert_eq!(&after[water + 1..water + 4], &[168, 152, 180]);
    }

    #[test]
    fn roofs_and_porous_canopies_mask_the_lower_sky() {
        let mut grid = vec![Column::default(); W * H];
        let i = (H / 2) * W + W / 2;
        assert_eq!(visible(&grid, i), Vec4::ONE);
        grid[i - 1].crown = 12.;
        let tree = visible(&grid, i);
        grid[i - 1].foliage = 1.;
        assert!(visible(&grid, i).x < tree.x);
        grid[i - 1].roof = 12.;
        let roof = visible(&grid, i);
        assert!(roof.x < tree.x && tree.x < 1.);
        assert!(roof.x < roof.y && roof.y < roof.z && roof.z < roof.w && roof.w == 1.);
        grid[i - 2].roof = 12.;
        assert_eq!(visible(&grid, i), roof);
        grid.fill(Column {
            roof: 32.,
            ..Default::default()
        });
        for j in [0, i, W * H - 1] {
            let v = visible(&grid, j);
            assert!(v.min_element() > 0. && v.max_element() <= 1.);
        }
    }
}
