//! Near-field incident light for Extreme. Voxelise opaque surfaces and
//! partial foliage coverage once per neighbourhood, then update sunlight
//! without rebuilding the scene. This cache is derived, never saved.
//!
//! The CPU prepares the local radiance and coverage pyramid. The fragment
//! shader traces cones through it, including when the contributing surfaces
//! lie behind the eye. A second, short-range diffuse transfer is computed
//! from the immutable first pass so patch order cannot redirect light.
use crate::{
    archive::{Quality, Settings},
    camera::Observer,
    clock::Session,
    light,
    world::{self, Finish},
};
use bevy::{
    asset::RenderAssetUsages,
    image::{ImageSampler, ImageSamplerDescriptor},
    math::{Affine3A, vec3},
    mesh::{Indices, VertexAttributeValues},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    tasks::{AsyncComputeTaskPool, Task, futures::check_ready},
};
use district::{District, Snapshot, Weather};
use std::{collections::BTreeMap, sync::Arc, time::Instant};

const GRID: UVec3 = UVec3::new(160, 96, 160);
const COUNT: usize = (GRID.x * GRID.y * GRID.z) as usize;
const SIZE: f32 = 0.375;
const LEVELS: u32 = 5;
const CENTRE_STEP: f32 = 12.;
const PAGE_BYTES: usize = 4 * COUNT;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Sector {
    generation: u64,
    step: u64,
    breaks: usize,
    x: i32,
    z: i32,
}
impl Sector {
    fn for_eye(session: &Session, eye: Vec3) -> Self {
        let cell = |x: f32| (x / CENTRE_STEP).round() as i32;
        Self {
            generation: session.generation,
            step: session.shown / district::STEP,
            breaks: session.snapshot.failures.len(),
            x: cell(eye.x),
            z: cell(eye.z),
        }
    }
    fn start(self) -> Vec3 {
        let radius = GRID.as_vec3() * (SIZE * 0.5);
        vec3(
            self.x as f32 * CENTRE_STEP - radius.x,
            -5.25,
            self.z as f32 * CENTRE_STEP - radius.z,
        )
    }
    fn compatible(self, n: Self) -> bool {
        self.generation == n.generation
            && self.step == n.step
            && self.breaks == n.breaks
            && self.x.abs_diff(n.x) <= 1
            && self.z.abs_diff(n.z) <= 1
    }
}

#[derive(Clone, Copy, Default)]
struct Sample {
    rgb: [u8; 3],
    coverage: u8,
    normal: [i8; 3],
    leaf: bool,
}
struct Grid {
    sector: Sector,
    start: Vec3,
    surface: Vec<Sample>,
    occupied: Vec<u32>,
}
fn index(p: UVec3) -> usize {
    ((p.z * GRID.y + p.y) * GRID.x + p.x) as usize
}
fn coords(i: u32) -> Vec3 {
    let z = i / (GRID.x * GRID.y);
    vec3(
        (i % GRID.x) as f32,
        ((i / GRID.x) % GRID.y) as f32,
        z as f32,
    ) + Vec3::splat(0.5)
}
impl Grid {
    fn new(sector: Sector) -> Self {
        Self {
            sector,
            start: sector.start(),
            surface: vec![Sample::default(); COUNT],
            occupied: Vec::new(),
        }
    }
    fn put(&mut self, p: Vec3, s: Sample) {
        if !p.cmpge(Vec3::ZERO).all() || !p.cmplt(GRID.as_vec3()).all() {
            return;
        }
        let i = index(p.as_uvec3());
        let old = &mut self.surface[i];
        if old.coverage == 0 {
            self.occupied.push(i as u32);
        }
        if s.coverage >= old.coverage {
            *old = s;
        }
    }

    /// Conservative projected triangle rasterisation along the dominant
    /// normal axis. Sub-voxel triangles contribute in proportion to area so
    /// a single twig cannot turn into an opaque 37.5 cm cube.
    fn project(&mut self, [a, b, c]: [Vec3; 3], colour: Vec3, alpha: f32, leaf: bool) {
        let low = a.min(b).min(c);
        let high = a.max(b).max(c);
        if high.cmplt(Vec3::ZERO).any() || low.cmpge(GRID.as_vec3()).any() {
            return;
        }
        let normal = (b - a).cross(c - a);
        let extent = normal.abs();
        let k = extent.max_position();
        let area = extent[k];
        if area < 0.002 {
            return;
        }
        let n = normal.normalize_or_zero();
        let s = Sample {
            rgb: (colour * 255.).to_array().map(|x| x as u8),
            normal: (n * 127.).to_array().map(|x| x.round() as i8),
            coverage: (alpha * 255. * area.min(1.)).ceil() as u8,
            leaf,
        };
        if area < 0.17 && (high - low).max_element() < 1.5 {
            self.put((a + b + c) * (1. / 3.), s);
            return;
        }
        let i = (k + 1) % 3;
        let j = (k + 2) % 3;
        let project = |p: Vec3| Vec2::new(p[i], p[j]);
        let origin = project(a);
        let e = project(b) - origin;
        let f = project(c) - origin;
        let m = e.perp_dot(f).recip();
        let padding = |v: Vec2| 0.36 * (v.x.abs() + v.y.abs()) * m.abs();
        let du = padding(f);
        let dv = padding(e);
        let dw = padding(e - f);
        let u0 = (low[i] as u32).min(GRID[i] - 1);
        let v0 = (low[j] as u32).min(GRID[j] - 1);
        let u1 = (high[i] as u32).min(GRID[i] - 1);
        let v1 = (high[j] as u32).min(GRID[j] - 1);
        for y in v0..=v1 {
            for x in u0..=u1 {
                let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                let u = (p - origin).perp_dot(f) * m;
                let v = e.perp_dot(p - origin) * m;
                if u < -du || v < -dv || u + v > 1. + dw {
                    continue;
                }
                let mut cell = Vec3::ZERO;
                cell[i] = p.x;
                cell[j] = p.y;
                cell[k] = (a[k] + (b[k] - a[k]) * u + (c[k] - a[k]) * v).clamp(low[k], high[k]);
                self.put(cell, s);
            }
        }
    }

    fn draw(
        &mut self,
        parts: &[(Finish, Mesh)],
        transform: Affine3A,
        species: usize,
        season: &[district::Phenology; 5],
    ) {
        use Finish::*;
        for (kind, mesh) in parts {
            let (factor, alpha, leaf) = match kind {
                Water | Pond | Shade | Pane | Herb => continue,
                Leaf | Evergreen => {
                    let s = if *kind == Evergreen { 2 } else { species };
                    let t = season[s];
                    if t.leaves < 0.02 {
                        continue;
                    }
                    (light::crown_tint(s, t) * 0.75, 0.34 * t.leaves, true)
                }
                Glass => (Vec3::splat(0.37), 0.43, false),
                Moss | Loam => (Vec3::splat(0.43), 0.21, false),
                Metal | Enamel => (Vec3::splat(0.34), 0.91, false),
                Snow | Powder => (Vec3::splat(0.86), 0.72, false),
                _ => (Vec3::splat(0.69), 1., false),
            };
            let Some(VertexAttributeValues::Float32x3(xyz)) =
                mesh.attribute(Mesh::ATTRIBUTE_POSITION)
            else {
                continue;
            };
            let Some(VertexAttributeValues::Float32x4(tint)) =
                mesh.attribute(Mesh::ATTRIBUTE_COLOR)
            else {
                continue;
            };
            let Some(Indices::U32(ids)) = mesh.indices() else {
                continue;
            };
            let start = self.start;
            let project = |i: u32| {
                (transform.transform_point3(Vec3::from_array(xyz[i as usize])) - start)
                    * (1. / SIZE)
            };
            let colour = |i: u32| Vec4::from_array(tint[i as usize]).truncate();
            for tri in ids.as_chunks::<3>().0 {
                let points = tri.map(project);
                let [a, b, c] = points;
                if a.max(b).max(c).cmplt(Vec3::ZERO).any()
                    || a.min(b).min(c).cmpge(GRID.as_vec3()).any()
                {
                    continue;
                }
                let [r, s, t] = tri.map(colour);
                self.project(points, (r + s + t) * (factor * (1. / 3.)), alpha, leaf);
            }
        }
    }

    fn build(sector: Sector, map: &District, state: &Snapshot) -> Self {
        let mut grid = Self::new(sector);
        let season = crate::exposure::mesh_canopy(state);
        let centre = grid.start + GRID.as_vec3() * SIZE * 0.5;
        let mut crowns = BTreeMap::new();
        for block in 0..district::BLOCKS {
            let b = Vec2::from_array(district::block_center(block));
            if (centre.xz() - b).abs().max_element() > 74. {
                continue;
            }
            let chunk = world::probe_block(map, state, block);
            grid.draw(&chunk.parts, Affine3A::IDENTITY, 0, &season);
            for (key, pose) in chunk.instances {
                if (pose.translation.xz() - centre.xz()).abs().max_element() > 45. {
                    continue;
                }
                let (species, parts) = crowns.entry(key).or_insert_with(|| world::still_crown(key));
                grid.draw(parts, pose.compute_affine(), *species, &season);
            }
        }
        grid
    }

    /// Fraction of a beam reaching a patch. One sample per dominant-axis
    /// interval. A thin canopy transmits part of it to objects behind it.
    fn light_path(&self, start: Vec3, direction: Vec3, steps: usize) -> f32 {
        let delta = direction / direction.abs().max_element().max(0.0001);
        let mut p = start;
        let mut t = 1.;
        for _ in 0..steps {
            p += delta;
            if p.cmplt(Vec3::ZERO).any() || p.cmpge(GRID.as_vec3()).any() {
                break;
            }
            let a = self.surface[index(p.as_uvec3())].coverage;
            t *= 1. - (a as f32) * (1. / 255.);
            if t < 0.008 {
                return 0.;
            }
        }
        t
    }
    /// Gather only the light leaving the visible side of the first surface.
    /// Premultiplied opacity lets light cross a porous canopy or dirty glass.
    fn gather(&self, first: &[u8], start: Vec3, direction: Vec3) -> Vec3 {
        let delta = direction / direction.abs().max_element().max(0.001);
        let mut p = start;
        let mut trans = 1.;
        let mut sum = Vec3::ZERO;
        for _ in 0..19 {
            p += delta;
            if p.cmplt(Vec3::ZERO).any() || p.cmpge(GRID.as_vec3()).any() {
                break;
            }
            let id = index(p.as_uvec3());
            let s = self.surface[id];
            if s.coverage == 0 {
                continue;
            }
            let side = Vec3::from_array(s.normal.map(f32::from)).dot(direction);
            // Foliage also returns some light through the back of the leaf.
            let weight = if side < 0. {
                1.
            } else if s.leaf {
                0.38
            } else {
                0.
            };
            let k = id * 4;
            sum +=
                vec3(first[k] as f32, first[k + 1] as f32, first[k + 2] as f32) * (weight * trans);
            trans *= 1. - s.coverage as f32 / 255.;
            if trans < 0.02 {
                break;
            }
        }
        sum
    }

    fn interreflect(&self, first: &[u8], id: u32) -> [u8; 3] {
        let s = self.surface[id as usize];
        let n = Vec3::from_array(s.normal.map(f32::from)).normalize_or(Vec3::Y);
        let (u, v) = n.any_orthonormal_pair();
        let start = coords(id) + n * 0.76;
        // Four equal sectors at the median polar angle of a cosine lobe.
        let sum = [u, -u, v, -v]
            .into_iter()
            .map(|d| self.gather(first, start, n + d))
            .sum::<Vec3>();
        let rho = Vec3::from_array(s.rgb.map(f32::from)) * (1. / 255.);
        let added = sum * rho * (0.25 * (s.coverage as f32 / 255.));
        let at = id as usize * 4;
        std::array::from_fn(|j| (f32::from(first[at + j]) + added[j]).round() as u8)
    }

    fn light(&self, w: Weather) -> Image {
        let [x, _, z] = district::solar_direction(w.hour, w.declination);
        let l = vec3(x, w.sun_height.abs().max(0.028), z).normalize();
        let day = w.daylight;
        let beam = light::extinction(w.sun_height)
            * vec3(1., 0.952, 0.915)
            * (1.56 * day * (1. - 0.992 * w.cloud * w.cloud));
        let sky = vec3(0.004, 0.007, 0.014).lerp(
            vec3(0.117, 0.164, 0.21).lerp(vec3(0.185, 0.196, 0.225), w.cloud),
            day,
        );
        let mut data = vec![0; PAGE_BYTES];
        for &id in &self.occupied {
            let s = self.surface[id as usize];
            let n = Vec3::from_array(s.normal.map(f32::from)).normalize_or(Vec3::Y);
            let drape = if s.leaf {
                0.36 + 0.46 * n.dot(l).abs()
            } else {
                n.dot(l).max(0.)
            };
            let start = coords(id) + n * if s.leaf { 0.34 } else { 0.74 };
            let sun = if drape > 0.001 && day > 0.01 {
                drape * self.light_path(start, l, 112)
            } else {
                0.
            };
            let up = (n + Vec3::Y * 1.42).normalize_or(Vec3::Y);
            let openness =
                0.56 * self.light_path(start, up, 38) + 0.44 * self.light_path(start, n, 26);
            let ambient = sky * ((0.17 + 0.83 * openness) * (0.71 + 0.29 * n.y));
            let albedo = Vec3::from_array(s.rgb.map(f32::from));
            let value = albedo * (beam * sun + ambient) * (s.coverage as f32 / 255.);
            let p = id as usize * 4;
            data[p..p + 3].copy_from_slice(&value.to_array().map(|v| v.round() as u8));
            data[p + 3] = s.coverage;
        }
        // Scratch only for occupied patches, usually a small fraction of
        // the grid. No extra 3D texture or per-frame GPU allocation.
        let second: Vec<_> = self
            .occupied
            .iter()
            .map(|&id| self.interreflect(&data, id))
            .collect();
        for (&id, rgb) in self.occupied.iter().zip(second) {
            let at = id as usize * 4;
            data[at..at + 3].copy_from_slice(&rgb);
        }
        pyramid(data)
    }
}

/// Premultiplied colour and opacity. Combine two layers of mean coverage at
/// each reduction so a distant wall retains thickness along the cone.
fn reduce(data: &mut Vec<u8>, start: usize, size: UVec3) {
    let w = size.x as usize;
    let h = size.y as usize;
    let d = size.z as usize;
    let row = 4 * w;
    let slab = row * h;
    for z in (0..d).step_by(2) {
        for y in (0..h).step_by(2) {
            for x in (0..w).step_by(2) {
                let p = start + z * slab + y * row + 4 * x;
                let mut sum = [0_u32; 4];
                for i in [p, p + row, p + slab, p + row + slab] {
                    for c in 0..4 {
                        sum[c] += u32::from(data[i + c]) + u32::from(data[i + 4 + c]);
                    }
                }
                // (1 - (1-a)^2) / a = 2 - a, also defined for a = 0.
                let f = (2. - sum[3] as f32 * (1. / 2040.)) * 0.125;
                data.extend(sum.map(|v| (v as f32 * f).round() as u8));
            }
        }
    }
}
fn pyramid(data: Vec<u8>) -> Image {
    let mut image = Image::new(
        Extent3d {
            width: GRID.x,
            height: GRID.y,
            depth_or_array_layers: GRID.z,
        },
        TextureDimension::D3,
        data,
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    let pixels = image.data.as_mut().unwrap();
    pixels.reserve(PAGE_BYTES / 7 + 4);
    let mut offset = 0;
    for j in 1..LEVELS {
        let size = GRID >> (j - 1);
        let start = pixels.len();
        reduce(pixels, offset, size);
        offset = start;
    }
    image.texture_descriptor.mip_level_count = LEVELS;
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor::linear());
    image
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Key {
    geometry: Sector,
    seconds: u64,
}
struct ResultPage {
    key: Key,
    grid: Arc<Grid>,
    image: Image,
    cost_ms: f64,
}
#[derive(Default, Resource)]
pub(crate) struct Field {
    job: Option<Task<ResultPage>>,
    grid: Option<Arc<Grid>>,
    key: Option<Key>,
    pub(super) image: Option<Handle<Image>>,
    pub(super) bounds: Vec4,
    pub pending: bool,
    pub occupied: usize,
    pub cost_ms: f64,
    pub uploads: u64,
}

pub(super) fn gather(
    session: Res<Session>,
    eye: Res<Observer>,
    settings: Res<Settings>,
    mut local: ResMut<Field>,
    mut images: ResMut<Assets<Image>>,
) {
    let p = eye.transform().translation;
    let active = settings.quality == Quality::Extreme
        && (session.dial.paused || session.dial.rate <= 2)
        && p.y < 69.
        && p.x.abs() < district::HALF_X + 27.
        && p.z.abs() < district::HALF_Z + 27.;
    let completed = local.job.as_mut().and_then(check_ready);
    if completed.is_some() {
        local.job = None;
    }
    if !active {
        local.bounds = Vec4::ZERO;
        local.pending = false;
        local.key = None;
        local.image = None;
        local.grid = None;
        local.occupied = 0;
        return;
    }
    let geometry = Sector::for_eye(&session, p);
    let exact = session.dial.paused && !session.seeking;
    let seconds = if exact {
        session.shown
    } else {
        session.shown / 900 * 900
    };
    let requested = Key { geometry, seconds };
    if let Some(page) = completed
        && page.key.geometry.compatible(geometry)
        && (page.key == requested || !exact && page.key.seconds.abs_diff(seconds) < 3600)
    {
        local.occupied = page.grid.occupied.len();
        local.cost_ms = page.cost_ms;
        local.image = Some(images.add(page.image));
        local.uploads += 1;
        local.grid = Some(page.grid);
        local.key = Some(page.key);
    }
    // Never reuse a loaded world's light in another generation. At walking
    // speed the previous field remains valid during an overlapping rebuild.
    local.bounds = local
        .key
        .filter(|k| k.geometry.compatible(geometry) && k.seconds.abs_diff(seconds) < 3600)
        .map_or(Vec4::ZERO, |k| k.geometry.start().extend(1.));
    local.pending = local.key != Some(requested);
    if session.seeking || local.job.is_some() || !local.pending {
        return;
    }
    let map = session.map.clone();
    let state = session.snapshot.clone();
    let cached = local.grid.clone().filter(|g| g.sector == geometry);
    local.job = Some(AsyncComputeTaskPool::get().spawn(async move {
        let now = Instant::now();
        let grid = cached.unwrap_or_else(|| Arc::new(Grid::build(geometry, &map, &state)));
        let image = grid.light(state.climate.weather(map.seed, seconds));
        ResultPage {
            key: requested,
            grid,
            image,
            cost_ms: now.elapsed().as_secs_f64() * 1000.,
        }
    }));
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sector() -> Sector {
        Sector {
            generation: 0,
            step: 0,
            breaks: 0,
            x: 0,
            z: 0,
        }
    }
    #[test]
    fn a_wall_stops_sunlight_but_a_leaf_only_attenuates_it() {
        let mut grid = Grid::new(sector());
        let a = vec3(4., 3., 3.);
        let b = vec3(4., 3., 9.);
        let c = vec3(4., 9., 3.);
        let p = vec3(0., 4., 4.);
        assert_eq!(grid.light_path(p, Vec3::X, 10), 1.);
        grid.project([a, b, c], Vec3::ONE, 0.36, true);
        assert!((grid.light_path(p, Vec3::X, 10) - 0.64).abs() < 0.01);
        grid.project([a, b, c], Vec3::ONE, 1., false);
        assert_eq!(grid.light_path(p, Vec3::X, 10), 0.);
        assert_eq!(grid.light_path(p, Vec3::NEG_X, 10), 1.);
        for &i in &grid.occupied {
            assert_eq!(index(coords(i).as_uvec3()), i as usize);
        }
    }
    #[test]
    fn coloured_returns_are_occluded_and_cannot_escape_an_opaque_back_face() {
        let mut grid = Grid::new(sector());
        let mut first = vec![0; PAGE_BYTES];
        let p = Vec3::splat(10.5);
        let wall = p + Vec3::X * 6.;
        let start = p + Vec3::X * 0.76;
        let sample = Sample {
            rgb: [160, 30, 25],
            coverage: 255,
            normal: [-127, 0, 0],
            leaf: false,
        };
        grid.put(wall, sample);
        let k = index(wall.as_uvec3()) * 4;
        first[k..k + 4].copy_from_slice(&[126, 25, 18, 255]);
        let ray = |grid: &Grid| grid.gather(&first, start, Vec3::X);
        assert_eq!(ray(&grid), vec3(126., 25., 18.));
        grid.put(
            p + Vec3::X * 3.,
            Sample {
                coverage: 127,
                ..sample
            },
        );
        assert!((ray(&grid).x - 63.).abs() < 1.);
        grid.put(p + Vec3::X * 3., sample);
        assert_eq!(ray(&grid), Vec3::ZERO);
        assert_eq!(
            grid.gather(&first, wall + Vec3::X * 4., Vec3::NEG_X),
            Vec3::ZERO
        );
    }
    #[test]
    fn mip_levels_conserve_solid_tint_and_keep_empty_space_clear() {
        for c in [[0, 0, 0, 0], [177, 108, 54, 255]] {
            let mut pixels = c.repeat(8);
            reduce(&mut pixels, 0, UVec3::splat(2));
            assert_eq!(pixels[32..], c);
        }
        let mut data = vec![0; 32];
        data[..4].copy_from_slice(&[255, 0, 0, 255]);
        reduce(&mut data, 0, UVec3::splat(2));
        assert_eq!(data[32..], [60, 0, 0, 60]);
    }
    #[test]
    fn stale_neighbourhoods_cannot_light_a_new_world_or_a_collapse() {
        let centre = sector();
        assert!(centre.compatible(Sector { x: -1, ..centre }));
        for other in [
            Sector { step: 1, ..centre },
            Sector {
                breaks: 2,
                ..centre
            },
            Sector {
                generation: 9,
                ..centre
            },
            Sector { z: -2, ..centre },
        ] {
            assert!(!centre.compatible(other));
        }
        assert_eq!(
            centre.start() + GRID.as_vec3() * SIZE,
            vec3(30., 30.75, 30.)
        );
    }
}
