use super::{
    botany::{self, PROTOTYPES, SPECIES, Tree},
    *,
};
use crate::{
    archive::{Quality, Settings},
    clock::Session,
};
use bevy::{
    light::NotShadowCaster,
    tasks::{AsyncComputeTaskPool, Task, futures::check_ready},
};
use district::{BLOCKS, MONTH, STEP, YEAR, block_center};
use std::time::Instant;

#[derive(Resource)]
pub struct Forest(Vec<Vec<(Finish, Handle<Mesh>)>>);
#[derive(Component)]
pub struct Crown {
    home: Quat,
    phase: f32,
}
#[derive(Default, Resource)]
pub struct Stream {
    blocks: [Resident; BLOCKS],
    coast: Coast,
    pub pending: usize,
    pub completed: u64,
    pub compiled_ms: f64,
    pub vertices: usize,
    pub batches: usize,
    pub trees: usize,
    pub active: usize,
    pub resident: [usize; 3],
    pub tasks: usize,
    pub uploads: usize,
}

#[derive(Default)]
struct Resident {
    version: Option<Stamp>,
    task: Option<Task<Built>>,
    geometry: Vec<Entity>,
    pools: Option<Entity>,
    litter: Option<Entity>,
    snow: Option<Entity>,
    snow_stamp: Option<(u64, u64)>,
    wet: Option<(u64, u64)>,
    vertices: usize,
    batches: usize,
    trees: usize,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Stamp {
    generation: u64,
    detail: Detail,
    step: u64,
    failures: usize,
}
impl Stamp {
    /// Fast travel can reuse geometry within a rate bucket. Stopping, a
    /// structural failure, or a load always resolves the exact displayed tick.
    fn represents(self, requested: Self, exact: bool) -> bool {
        let period = match requested.detail {
            Detail::Near => MONTH * 3,
            Detail::Middle => YEAR,
            Detail::Far => YEAR * 3,
        } / STEP;
        self == requested
            || (!exact
                && self.generation == requested.generation
                && self.detail == requested.detail
                && self.failures == requested.failures
                && self.step / period == requested.step / period)
    }
}
struct Built {
    version: Stamp,
    geometry: Vec<(Finish, Mesh)>,
    trees: Vec<Tree>,
    loose: Vec<debris::Piece>,
    duration: f64,
}
fn compile(s: Scene, version: Stamp, animate_from: usize) -> Built {
    let start = Instant::now();
    let mut m = Canvas::default();
    streets::build(&mut m, s);
    let loose = debris::build(&mut m, s, animate_from);
    architecture::build(&mut m, s);
    let plants = m.mark();
    botany::understory(&mut m, s);
    m.follow(plants, &s.state.land, f32::MAX);
    let trees = botany::trees(&mut m, s);
    Built {
        version,
        geometry: m.bake(),
        trees,
        loose,
        duration: start.elapsed().as_secs_f64() * 1000.,
    }
}

/// Block meshes for a shutter frozen at the saved instant. Crown meshes are
/// built once per species, variant and level and referenced by transform.
pub(crate) struct StillBatch {
    pub parts: Vec<(Finish, Mesh)>,
    pub instances: Vec<(usize, Transform)>,
}

pub(crate) fn still_block(
    map: &District,
    state: &Snapshot,
    water: &[district::Cell],
    when: u64,
    eye: Vec3,
    block: usize,
) -> StillBatch {
    let dist = distance(eye, block);
    let detail = if dist < 44. {
        Detail::Near
    } else if dist < 132. {
        Detail::Middle
    } else {
        Detail::Far
    };
    let s = Scene {
        map,
        state,
        block,
        detail,
    };
    let built = compile(
        s,
        Stamp {
            generation: 0,
            detail,
            step: state.seconds / STEP,
            failures: state.failures.len(),
        },
        usize::MAX,
    );
    let mut parts = built.geometry;
    let mut overlays = Canvas::default();
    snow::build(&mut overlays, s, water);
    if !s.far() {
        if state.version >= 6 {
            streets::windfall::stored(&mut overlays, s, water);
        }
        streets::wet(&mut overlays, water, s, when);
    }
    parts.extend(overlays.bake());
    StillBatch {
        parts,
        instances: built
            .trees
            .into_iter()
            .map(|t| {
                (
                    t.detail as usize * PROTOTYPES + t.variant * SPECIES + t.variety,
                    t.transform,
                )
            })
            .collect(),
    }
}

/// Build a fixed middle-detail proxy from the same geometry. Leaving out
/// fine street debris, rain and snow avoids constant voxel uploads as the
/// camera passes a detail threshold or a surface film changes thickness.
pub(crate) fn probe_block(map: &District, state: &Snapshot, block: usize) -> StillBatch {
    let detail = Detail::Middle;
    let scene = Scene {
        map,
        state,
        block,
        detail,
    };
    let built = compile(
        scene,
        Stamp {
            generation: 0,
            detail,
            step: state.seconds / STEP,
            failures: state.failures.len(),
        },
        usize::MAX,
    );
    StillBatch {
        parts: built.geometry,
        instances: built
            .trees
            .into_iter()
            .map(|t| {
                let id = Detail::Middle as usize * PROTOTYPES + t.variant * SPECIES + t.variety;
                (id, t.transform)
            })
            .collect(),
    }
}

pub(crate) fn still_crown(key: usize) -> (usize, Vec<(Finish, Mesh)>) {
    let detail = [Detail::Near, Detail::Middle, Detail::Far][key / PROTOTYPES];
    (key % SPECIES, botany::prototype(key % PROTOTYPES, detail))
}

pub(crate) fn still_coast(map: &District, state: &Snapshot, when: u64) -> StillBatch {
    let stage = state.climate.sea_level_m(when);
    let offset = stage - district::MEAN_SEA_M;
    let mut coast = Canvas::default();
    headlands::build(&mut coast);
    horizon::coastline(&mut coast, map, state);
    let mut boats = Canvas::default();
    for line in harbour::build(&mut coast, &mut boats, state) {
        line.draw(&mut coast, offset);
    }
    let mut parts = coast.bake();
    if !state.land.bed.is_empty() {
        parts.push((
            Finish::Water,
            crate::swell::frozen(state.climate, state.seed, when),
        ));
    }
    for (kind, m) in &mut parts {
        if *kind == Finish::Water {
            m.translate_by(Vec3::Y * offset);
        }
    }
    for (kind, mut m) in boats.bake() {
        m.translate_by(Vec3::Y * offset);
        parts.push((kind, m));
    }
    if !state.land.bed.is_empty()
        && (state.climate.has_gauge() || state.climate == district::Climate::Exposed)
    {
        let mut tide = Canvas::default();
        terrain::tide::flood(&mut tide, state, stage);
        parts.extend(tide.bake());
    }
    StillBatch {
        parts,
        instances: Vec::new(),
    }
}

/// Exercise the same geometry builders as a live session without opening a GPU.
/// Every attribute emitted by Canvas contains 32-bit floats.
pub fn verify_meshes(map: &District, state: &Snapshot) -> usize {
    fn check(parts: &[(Finish, Mesh)]) -> usize {
        assert!(parts.len() <= super::mesh::FINISHES.len());
        let mut count = 0;
        for (_, mesh) in parts {
            let vertices = mesh.count_vertices();
            let indices = mesh.indices().expect("indexed triangles");
            assert!(vertices > 0 && indices.len().is_multiple_of(3));
            assert!(indices.iter().all(|i| i < vertices));
            for (name, data) in mesh.attributes() {
                assert_eq!(data.len(), vertices, "{}", name.name);
                assert!(
                    data.get_bytes()
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .all(|bytes| f32::from_ne_bytes(*bytes).is_finite()),
                    "{}",
                    name.name
                );
            }
            count += vertices;
        }
        count
    }
    let mut n = 0;
    for detail in [Detail::Far, Detail::Middle, Detail::Near] {
        for k in 0..PROTOTYPES {
            n += check(&botany::prototype(k, detail));
        }
        for block in 0..BLOCKS {
            let scene = Scene {
                map,
                state,
                block,
                detail,
            };
            let built = compile(
                scene,
                Stamp {
                    generation: 0,
                    detail,
                    step: 0,
                    failures: 0,
                },
                usize::MAX,
            );
            assert!(
                built
                    .trees
                    .iter()
                    .all(|t| t.variety < SPECIES && t.transform.compute_affine().is_finite())
            );
            n += check(&built.geometry);
            let mut deposits = Canvas::default();
            snow::build(&mut deposits, scene, &state.cells);
            if !scene.far() {
                streets::wet(&mut deposits, &state.cells, scene, state.seconds);
            }
            n += check(&deposits.bake());
        }
    }
    let mut m = Canvas::default();
    headlands::build(&mut m);
    horizon::coastline(&mut m, map, state);
    terrain::tide::flood(&mut m, state, state.climate.sea_level_m(state.seconds));
    let mut afloat = Canvas::default();
    for line in harbour::build(&mut m, &mut afloat, state) {
        line.draw(
            &mut m,
            state.climate.sea_level_m(state.seconds) - district::MEAN_SEA_M,
        );
    }
    n + check(&m.bake()) + check(&afloat.bake())
}

pub fn init(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<crate::irradiance::Surface>>,
    session: Res<Session>,
) {
    let palette = Palette::new(&mut images, &mut materials, &session);
    // The distant bedrock has no model cells. Keep it allocated between
    // weather buckets and world resets.
    let mut outlying = Canvas::default();
    headlands::build(&mut outlying);
    for (kind, mesh) in outlying.bake() {
        commands.spawn((
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(palette.handle(kind)),
            NotShadowCaster,
        ));
    }
    let mut forest = Vec::new();
    for detail in [Detail::Near, Detail::Middle, Detail::Far] {
        for k in 0..PROTOTYPES {
            let parts = botany::prototype(k, detail)
                .into_iter()
                .map(|(f, m)| (f, meshes.add(m)))
                .collect();
            forest.push(parts);
        }
    }
    drift::init(&mut commands, &mut meshes, &palette);
    commands.insert_resource(palette);
    commands.insert_resource(Forest(forest));
    commands.init_resource::<Stream>();
}

// The distant port has no independent clock. Only refresh this low-detail
// proxy on a new exposure bucket, or on reaching an exact saved position.
#[derive(Default)]
struct Coast {
    basin: Option<Handle<Mesh>>,
    stamp: Option<(u64, u64)>,
    entities: Vec<Entity>,
    floating: Vec<Entity>,
    lines: Vec<harbour::Mooring>,
    rope_mesh: Option<Entity>,
    overtopping: Option<Entity>,
    extent: Option<(u64, u64, i32)>,
    last_mm: Option<i32>,
}
impl Coast {
    fn refresh(
        &mut self,
        session: &Session,
        commands: &mut Commands,
        meshes: &mut Assets<Mesh>,
        palette: &Palette,
    ) {
        let month = session.snapshot.seconds / MONTH;
        let exact = !session.seeking && (session.dial.paused || session.dial.rate < 4);
        let tide = session.snapshot.climate.sea_level_m(session.shown);
        let offset_mm = ((tide - district::MEAN_SEA_M) * 1000.).round() as i32;
        if !session.snapshot.land.bed.is_empty()
            && (session.snapshot.climate.has_gauge()
                || session.snapshot.climate == district::Climate::Exposed)
        {
            // Only remesh the wet/dry boundary at a new centimetre in
            // motion. Translate the whole surface at millimetre precision.
            let bin = if exact {
                offset_mm
            } else {
                offset_mm.div_euclid(10) * 10
            };
            let stamp = (session.generation, session.shown / STEP, bin);
            if self.extent != Some(stamp) {
                self.extent = Some(stamp);
                if let Some(id) = self.overtopping.take() {
                    commands.entity(id).despawn();
                }
                let mut incoming = Canvas::default();
                let stage = district::MEAN_SEA_M + bin as f32 * 0.001;
                terrain::tide::flood(&mut incoming, &session.snapshot, stage);
                self.overtopping = overlay(incoming, commands, meshes, palette);
            }
            if let Some(id) = self.overtopping {
                commands.entity(id).insert(Transform::from_xyz(
                    0.,
                    (offset_mm - bin) as f32 * 0.001,
                    0.,
                ));
            }
        } else if let Some(id) = self.overtopping.take() {
            commands.entity(id).despawn();
            self.extent = None;
        }
        if self.stamp.is_some_and(|(generation, previous)| {
            generation == session.generation
                && (previous == month || (!exact && previous / 120 == month / 120))
        }) {
            self.set_tide(offset_mm, commands, meshes, palette);
            return;
        }
        self.stamp = Some((session.generation, month));
        for id in self.entities.drain(..) {
            commands.entity(id).despawn();
        }
        self.floating.clear();
        self.last_mm = None;
        if !session.snapshot.land.bed.is_empty() {
            // This immutable wave basis is shared across all tide changes
            // and coast rebuilds. Only the scalar coefficients animate.
            let handle = self
                .basin
                .get_or_insert_with(|| meshes.add(crate::swell::moving()));
            let basin = commands
                .spawn((
                    Mesh3d(handle.clone()),
                    MeshMaterial3d(palette.handle(Finish::Water)),
                    crate::swell::Roadstead,
                    crate::swell::start(),
                    NotShadowCaster,
                ))
                .id();
            self.entities.push(basin);
            self.floating.push(basin);
        }
        // Keep the breakwater's bounds separate for culling and shadows.
        let mut coast = Canvas::default();
        horizon::coastline(&mut coast, &session.map, &session.snapshot);
        let mut wharf = Canvas::default();
        let mut boats = Canvas::default();
        self.lines = harbour::build(&mut wharf, &mut boats, &session.snapshot);
        for (builder, casts, floating) in [
            (coast, false, false),
            (wharf, true, false),
            (boats, true, true),
        ] {
            for (finish, mesh) in builder.bake() {
                let mut e = commands.spawn((
                    Mesh3d(meshes.add(mesh)),
                    MeshMaterial3d(palette.handle(finish)),
                ));
                if !casts {
                    e.insert(NotShadowCaster);
                }
                if floating || finish == Finish::Water {
                    self.floating.push(e.id());
                }
                self.entities.push(e.id());
            }
        }
        self.set_tide(offset_mm, commands, meshes, palette);
    }

    /// Share one translation between the sea and all launches. Only the
    /// short lines between fixed and moving fittings need fresh vertices.
    fn set_tide(
        &mut self,
        offset_mm: i32,
        commands: &mut Commands,
        meshes: &mut Assets<Mesh>,
        palette: &Palette,
    ) {
        if self.last_mm == Some(offset_mm) {
            return;
        }
        self.last_mm = Some(offset_mm);
        let offset = offset_mm as f32 * 0.001;
        for &id in &self.floating {
            commands
                .entity(id)
                .insert(Transform::from_xyz(0., offset, 0.));
        }
        if let Some(id) = self.rope_mesh.take() {
            commands.entity(id).despawn();
        }
        if !self.lines.is_empty() {
            let mut cables = Canvas::default();
            for line in &self.lines {
                line.draw(&mut cables, offset);
            }
            self.rope_mesh = overlay(cables, commands, meshes, palette);
        }
    }
}

fn lod(distance: f32, preset: Quality, previous: Option<Detail>) -> Option<Detail> {
    let (near, mid, far) = match preset {
        Quality::Low => (14., 48., 134.),
        Quality::Medium => (32., 88., 204.),
        Quality::High => (53., 132., 302.),
        Quality::Ultra => (69., 165., 336.),
        Quality::Extreme => (76., 181., 355.),
    };
    let keep = |d| if previous == Some(d) { 5. } else { 0. };
    if distance < near + keep(Detail::Near) {
        Some(Detail::Near)
    } else if distance < mid + keep(Detail::Middle) {
        Some(Detail::Middle)
    } else if distance < far + keep(Detail::Far) {
        Some(Detail::Far)
    } else {
        None
    }
}
fn distance(pos: Vec3, block: usize) -> f32 {
    let [x, z] = block_center(block);
    let d = (pos - Vec3::new(x, 0., z)).abs() - Vec3::new(30., 20., 30.);
    (d.max(Vec3::ZERO) * Vec3::new(1., 0.59, 1.)).length()
}
fn retire(zone: &mut Resident, commands: &mut Commands) {
    for entity in zone.geometry.drain(..) {
        commands.entity(entity).despawn();
    }
    if let Some(e) = zone.litter.take() {
        commands.entity(e).despawn();
    }
    if let Some(e) = zone.pools.take() {
        commands.entity(e).despawn();
    }
    if let Some(e) = zone.snow.take() {
        commands.entity(e).despawn();
    }
    zone.snow_stamp = None;
    zone.wet = None;
    zone.version = None;
    zone.trees = 0;
    zone.vertices = 0;
    zone.batches = 0;
}

/// Pools blend while snow uses a cutout. Keep each overlay in its own
/// batch so refreshing one cannot replace the other.
fn overlay(
    m: Canvas,
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    palette: &Palette,
) -> Option<Entity> {
    let mut parts = m.bake();
    let (finish, mesh) = parts.pop()?;
    let root = commands
        .spawn((
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(palette.handle(finish)),
            NotShadowCaster,
        ))
        .id();
    // Snow may have opaque ground and a cutout layer on roofs and vehicles.
    // Keep those batches under one removal and visibility lifetime.
    for (finish, mesh) in parts {
        commands.spawn((
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(palette.handle(finish)),
            NotShadowCaster,
            ChildOf(root),
        ));
    }
    Some(root)
}

pub fn stream(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    palette: Res<Palette>,
    forest: Res<Forest>,
    session: Res<Session>,
    settings: Res<Settings>,
    camera: Single<&Transform, With<Camera3d>>,
    mut stream: ResMut<Stream>,
) {
    stream
        .coast
        .refresh(&session, &mut commands, &mut meshes, &palette);
    let pos = camera.translation;
    let mut pending = 0;
    let mut active = 0;
    let mut total = (0, 0, 0);
    let mut completed = 0;
    let mut duration = 0.;
    let mut in_flight = 0;
    let mut wanted = Vec::with_capacity(BLOCKS);
    let mut wet_budget = 5;
    let mut uploads = 0;
    let mut failures = [0; BLOCKS];
    for f in &session.snapshot.failures {
        failures[session.map.lots[f.lot].block] += 1;
    }
    let mut order = std::array::from_fn::<_, BLOCKS, _>(|id| (id, distance(pos, id)));
    order.sort_by(|a, b| a.1.total_cmp(&b.1));
    for (id, dist) in order {
        let zone = &mut stream.blocks[id];
        let Some(detail) = lod(dist, settings.quality, zone.version.map(|v| v.detail)) else {
            retire(zone, &mut commands);
            zone.task = None;
            continue;
        };
        active += 1;
        // Keep at least the most recent geometry visible until a replacement
        // is ready. Reclamation is tied to model state, never elapsed frames.
        if uploads < 3
            && let Some(built) = zone.task.as_mut().and_then(check_ready)
        {
            zone.task = None;
            if built.version.generation == session.generation {
                retire(zone, &mut commands);
                zone.version = Some(built.version);
                zone.trees = built.trees.len();
                zone.batches = built.geometry.len();
                for (f, mesh) in built.geometry {
                    zone.vertices += mesh.count_vertices();
                    let mut e = commands
                        .spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(palette.handle(f))));
                    if matches!(
                        f,
                        Finish::Pane | Finish::Shade | Finish::Herb | Finish::Moss | Finish::Loam
                    ) || built.version.detail == Detail::Far
                    {
                        e.insert(NotShadowCaster);
                    }
                    zone.geometry.push(e.id());
                }
                for piece in built.loose {
                    for (kind, mesh) in piece.meshes {
                        zone.vertices += mesh.count_vertices();
                        zone.batches += 1;
                        let e = commands.spawn((
                            Mesh3d(meshes.add(mesh)),
                            MeshMaterial3d(palette.handle(kind)),
                            piece.flight.clone(),
                        ));
                        zone.geometry.push(e.id());
                    }
                }
                for tree in built.trees {
                    for (f, part) in &forest.0
                        [tree.detail as usize * PROTOTYPES + tree.variant * SPECIES + tree.variety]
                    {
                        let mut e = commands.spawn((
                            Mesh3d(part.clone()),
                            MeshMaterial3d(if matches!(f, Finish::Leaf | Finish::Evergreen) {
                                palette.crowns[tree.variety].clone()
                            } else {
                                palette.handle(*f)
                            }),
                            tree.transform,
                        ));
                        if tree.detail == Detail::Far {
                            e.insert(NotShadowCaster);
                        }
                        if matches!(f, Finish::Leaf | Finish::Evergreen)
                            && tree.detail == Detail::Near
                        {
                            let p = tree.transform.translation;
                            e.insert(Crown {
                                home: tree.transform.rotation,
                                phase: p.x * 0.43 + p.z * 0.21,
                            });
                        }
                        zone.geometry.push(e.id());
                    }
                }
                uploads += 1;
                completed += 1;
                duration += built.duration;
            }
        }
        let exact = !session.seeking && (session.dial.paused || session.dial.rate < 4);
        let version = Stamp {
            generation: session.generation,
            detail,
            step: session.shown / STEP,
            failures: failures[id],
        };
        if zone.task.is_some() {
            in_flight += 1;
        }
        if !zone.version.is_some_and(|v| v.represents(version, exact)) || zone.task.is_some() {
            pending += 1;
            if zone.task.is_none() {
                let priority = if zone.version.is_some() {
                    dist + 32.
                } else {
                    dist
                };
                wanted.push((priority, id, version));
            }
        }
        let wet_stamp = (session.generation, session.water_time());
        // Update snow even at Far, independently of the slower structural
        // mesh buckets and the near-field pools budget. Use the resident
        // detail level to avoid snow floating above absent street furniture.
        if zone.snow_stamp != Some(wet_stamp)
            && let Some(current) = zone.version
        {
            if let Some(e) = zone.snow.take() {
                commands.entity(e).despawn();
            }
            if current.generation == version.generation && current.failures == version.failures {
                let mut m = Canvas::default();
                snow::build(
                    &mut m,
                    Scene {
                        block: id,
                        detail: current.detail,
                        map: &session.map,
                        state: &session.snapshot,
                    },
                    session.water(),
                );
                zone.snow = overlay(m, &mut commands, &mut meshes, &palette);
            }
            zone.snow_stamp = Some(wet_stamp);
        }
        // Pool contours use the same projected storm as the inspector.
        let water_stamp = (session.generation, session.water_time());
        if zone.wet != Some(water_stamp) && detail != Detail::Far {
            if wet_budget > 0 {
                wet_budget -= 1;
                if let Some(e) = zone.pools.take() {
                    commands.entity(e).despawn();
                }
                let mut m = Canvas::default();
                let scene = Scene {
                    block: id,
                    detail,
                    map: &session.map,
                    state: &session.snapshot,
                };
                if let Some(e) = zone.litter.take() {
                    commands.entity(e).despawn();
                }
                if session.snapshot.version >= 6 {
                    let mut leaves = Canvas::default();
                    streets::windfall::stored(&mut leaves, scene, session.water());
                    zone.litter = overlay(leaves, &mut commands, &mut meshes, &palette);
                }
                streets::wet(&mut m, session.water(), scene, session.shown);
                zone.pools = overlay(m, &mut commands, &mut meshes, &palette);
                zone.wet = Some(water_stamp);
            } else {
                pending += 1;
            }
        }
        total.0 += zone.vertices;
        total.1 += zone.batches;
        total.2 += zone.trees;
    }
    wanted.sort_by(|a, b| a.0.total_cmp(&b.0));
    let pool = AsyncComputeTaskPool::get();
    for (_, id, version) in wanted.into_iter().take(4_usize.saturating_sub(in_flight)) {
        let map = session.map.clone();
        let state = session.snapshot.clone();
        // Only continuous playback animates new damage. Limit each block
        // to one floor's fragments, even if a slow frame crosses many ticks.
        let animate_from = stream.blocks[id]
            .version
            .filter(|prior| {
                prior.generation == version.generation
                    && prior.failures < version.failures
                    && prior.step < version.step
                    && version.step - prior.step <= YEAR / STEP
                    && !session.dial.paused
                    && settings.motion
                    && session.dial.rate <= 5
                    && !session.seeking
            })
            .map_or(usize::MAX, |_| version.failures - 1);
        stream.blocks[id].task = Some(pool.spawn(async move {
            compile(
                Scene {
                    block: id,
                    detail: version.detail,
                    map: &map,
                    state: &state,
                },
                version,
                animate_from,
            )
        }));
    }
    let mut resident = [0; 3];
    for stamp in stream.blocks.iter().filter_map(|z| z.version) {
        resident[stamp.detail as usize] += 1;
    }
    stream.resident = resident;
    stream.tasks = stream.blocks.iter().filter(|z| z.task.is_some()).count();
    stream.uploads = uploads;
    stream.pending = pending;
    stream.completed += completed;
    stream.active = active;
    stream.compiled_ms += duration;
    (stream.vertices, stream.batches, stream.trees) = total;
}
pub fn wind(
    mut leaves: Query<(&Crown, &mut Transform)>,
    time: Res<Time>,
    session: Res<Session>,
    presentation: Res<crate::exposure::Exposure>,
    track: Res<crate::sequence::Sequence>,
    settings: Res<Settings>,
) {
    if (session.dial.paused && !track.enabled()) || !settings.motion {
        return;
    }
    let elapsed = track.time().unwrap_or_else(|| time.elapsed_secs());
    let wind = presentation.air.wind_ms;
    for (c, mut t) in &mut leaves {
        let sway = (elapsed * 1.24 + c.phase).sin() * wind * 0.0015;
        t.rotation = Quat::from_rotation_z(sway) * c.home;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn geometry_changes_with_model_state_and_stays_finite() {
        use district::{DEFAULT_SEED, Timeline};
        let mut history = Timeline::new(DEFAULT_SEED);
        let start = verify_meshes(&history.map, &history.now);
        history.seek(100 * YEAR);
        let after = verify_meshes(&history.map, &history.now);
        assert_ne!(after, start);
        assert!(start > 100_000 && after > 100_000);
    }

    #[test]
    fn pause_corrects_bucketed_geometry_and_events_invalidate_immediately() {
        let a = Stamp {
            generation: 0,
            detail: Detail::Middle,
            step: 3,
            failures: 1,
        };
        let b = Stamp { step: 6, ..a };
        assert!(a.represents(b, false));
        assert!(!a.represents(b, true));
        assert!(!a.represents(Stamp { generation: 1, ..b }, false));
        assert!(!a.represents(Stamp { failures: 2, ..b }, false));
        assert!(!a.represents(
            Stamp {
                step: YEAR / STEP,
                ..b
            },
            false
        ));
    }

    #[test]
    fn lod_has_hysteresis_and_evicts() {
        let q = Quality::Low;
        assert_eq!(lod(15., q, None), Some(Detail::Middle));
        assert_eq!(lod(15., q, Some(Detail::Near)), Some(Detail::Near));
        assert_eq!(lod(19., q, Some(Detail::Near)), Some(Detail::Middle));
        assert_eq!(lod(142., q, Some(Detail::Far)), None);
        assert_eq!(distance(Vec3::ZERO, 9), 0.);
    }
}
