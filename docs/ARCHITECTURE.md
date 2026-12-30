# Inside the district

The model has no window, camera, input loop or GPU dependency. This lets a test run a thousand years, restore a point in time and compare the result without rendering a frame. The desktop front end uses Bevy for native windows, input, ECS scheduling, the render world, batching, shadows and user interface. A dedicated model worker and a small number of asynchronous geometry jobs keep expensive work out of input handling.

```text
mouse / keys / controller  ──► controls ──► observer  ──► camera
                                   │                          │
                                   ▼                          ▼
                            time dial / seek           select block detail
                                   │                          │
                            single request slot               │
                                   ▼                          │
              district::Timeline on one worker                │
                   │            │                             │
           checkpoints     immutable snapshot ───► build block meshes
                                │                             │
                      inspect / maps / save           install in Bevy ECS
                                │                             │
                      weather / light ───────────► native render world
```

## A reproducible clock

[District](../district/src/lib.rs) owns contiguous arrays of sites, cells and corner bays plus an ordered failure log. One site represents a 4 m square. All 4,636 samples evolve, including the ones behind the camera. Since version 5 the solver has routed storm events downstream and moved erodible fines separately. Version 6 also carries leaf mass, retains snow and liquid in the crown, and routes some of the excess at inlets into buildings. Recruitment uses the preceding state of each neighbour. Samples of chance are keyed by identity, seed and, where needed, event time. See [the model notes](MODEL.md) for units and equations.

[The dial](../src/clock.rs) stores its target in whole simulation seconds. A fractional accumulator converts elapsed wall time to increments. Rate choices are real time, a minute, hour, day, month, year or decade per second. Faster rates quantize requests more coarsely. The worker still crosses every five-day water interval and monthly ecology and structure boundary. It can move the displayed clock within a single interval without rebuilding its state. At year 1,000 the dial pauses. The dial, saved world validator, camera tracks and command line all use the same limit of 31,104,000,000 simulation seconds.

A mutex and condition variable protect a single pending request and a single latest result. A worker pass handles up to 12 ticks before polling requests again. It can publish intermediate results about every 42 ms during longer seeks. A newer direct seek invalidates replies from earlier seeks. A reset or load increments the world generation and shuts down the old worker. Each geometry job holds shared read-only references to its own map and snapshot. Results from the previous world are discarded.

The [timeline](../district/src/timeline.rs) retains ten-year checkpoints. A rewind can restore an earlier snapshot and integrate the remainder, so it never runs wear or damage equations backwards. The 1,000-year horizon bounds the history at 101 checkpoints, including year zero. A structure can lose each original floor only once per bay. Each event stores nine pieces. There is no continuously expanding frame history.

## What becomes a mesh

1. [Streaming](../src/world/streaming.rs) measures the camera's distance from each block's 60 × 40 × 60 m box. Vertical distance beyond the box is scaled by 0.59 for aerial views. A 5 m retention margin reduces repeated swaps at a boundary. Leaving the outer ring drops entities, their strong mesh references and the block's pending task.
2. Each resident block has a generation, level of detail, model tick and local failure count. During seeks and rates of one month per second or faster, geometry may be reused across a quarter year nearby, one year in the middle distance or three years far away. A changed failure count invalidates that reuse. Pausing and slower playback request the exact five-day tick. A few frames may be needed to install all replacements.
3. Missing blocks have priority over similarly distant replacements. At most four block tasks are tracked at once. Old geometry stays visible until a replacement arrives. Each frame can install up to three completed blocks and update up to five near or middle water meshes. Snow deposits have a separate cutout mesh per resident block, refreshed when water storage changes or the block is replaced. A teleported observer can see detail arriving in stages. The still and film recorders wait for the queue to settle.
4. Each task writes indexed triangles to a [canvas](../src/world/mesh.rs) grouped by material. The static part of one block produces up to 24 material batches. Doors, window mullions, railings, flowers and lettering contribute vertices to those batches. Shared tree meshes use five crown forms at three detail levels, five species materials sharing a leaf atlas, plus instance transforms, allowing Bevy to batch compatible entities. The renderer applies frustum culling. Distant geometry, many small surfaces and translucent effects skip shadow casting.
5. [Animated debris](../src/world/debris.rs) is a temporary exception to static batching. One newly observed failure per resident block can have independently moving pieces. Its paths come from the same constrained collision solver that produced the saved resting positions. Other debris is baked into the block. Vegetation and water are sampled from that same snapshot.

The reported batch count measures resident block meshes. It excludes shared tree instances, water, snow, horizon, sky, user interface, shadows and extra render passes. Use a GPU frame debugger to measure actual draw submissions on a specific driver.

The [material history](../district/src/decay.rs) tracks surface loss, glazing, rubber, burial and breakup alongside [storey, cohort and debris histories](LIVING.md) to each snapshot. It updates on the monthly clock. Renderer and collision queries use the same vehicle-frame and settled-fragment rules. The off-grid [coastline](../src/world/horizon.rs) and [freight docks](../src/world/harbour.rs) use nearby steel loss and district-wide structural damage. Their meshes have a separate cache keyed by world generation and month. Fast seeks can reuse a decade, then resolve the exact month when paused.

### Leaves, twigs and litter

The [seasonal model](PHENOLOGY.md) reconstructs five leaf states from weather on demand. The observer, light and sound read those states without modifying the snapshot. At high clock rates the presentation interpolates leaf cover and pigment. A paused or restored world samples them at the displayed time. Tree inspection reports the model fraction of a full crown. Projected coverage depends on view, overlap and distance.

* [Terminal twigs](../src/world/botany/wood.rs) stay on the shared deciduous meshes when branches lose their leaves. The [atlas builder](../src/world/surfaces/foliage.rs) assigns release ranks per leaf after building mipmaps. The strongest child passes its rank to the next level. A material alpha multiplier moves the effective mask threshold from 0.47 towards 1, so colour, depth and shadows shed the same blades. Pine keeps its original mask.
* [Falling leaves](../src/world/drift.rs) use a pool of 64 small folded meshes. Only trees with both attached and recently shed foliage can contribute. Wind changes the drift. Pause freezes flight and the motion setting can disable it. Individual paths are transient and their phases are absent from saves.
* [Ground litter](../src/world/streets/windfall.rs) uses loose and trapped mass from the storm overlay for new worlds. The model mixes the species of transported leaves, so each rendered blade has a representative shape. Older snapshots sample recent fall at the start of the five-day mesh interval. The budget per near block is 960 leaves plus up to 192 by grates. Middle blocks allow 168 and far blocks omit them. Local tree species, kerbs, drain obstruction, surface wetness and snow affect the spread or appearance. These samples leave the existing soil, litter and drain budgets untouched.

### Photographic surfaces and scanned meshes

* [Facades](../src/world/architecture/masonry.rs) use the physical repeat lengths of the source maps. Adjacent bays share the same origin along the wall. The damp edge of exposed brick aligns to ground level, including after the neighbouring bay collapses. Four [height maps](../src/world/surfaces/relief.rs) are inverted to linear 8-bit depth. High uses Bevy's parallax occlusion mapping with up to 14 layers. Its maximum apparent relief ranges from 5.4 mm on plaster to 22.5 mm on cut stone. This changes texture sampling at grazing angles. The wall outline and collision stay fixed. Other presets skip the depth search.
* [Vehicle bodies](../src/world/streets/transport/car.rs) have metre-scale UVs, factory colour, clear coat, dirt and a photographic painted metal finish. Each panel has a repeatable exposure threshold, lower on the sills. The metal wear index selects oxidised steel as coatings fail. Remnant steel thickness and burial still govern the subsequent loss of the shell. These are visual rules, with no change to the material history or save format.
* A small [reader](../src/world/mesh/objects.rs) decodes six embedded glTF exports. It reads packed UVs, positions, normals and 16-bit triangle indices. It ignores the artist's display layout, generates MikkTSpace tangents once per asset and appends transformed vertices to each block's existing batches. Near cars fit a 2,880-triangle tyre around each original rim. Farther cars use lighter wheel geometry. Mapped rubber and wood share each material's packed occlusion and roughness texture.
* The [bakery and other shop interiors](../src/world/architecture/interiors.rs) share one material. Each of four 1K glTF texture sets occupies a 512 × 512 quadrant in runtime colour, normal and packed material atlases. [Fitting placement](../src/world/mesh/objects.rs) registers the lowest source vertex against the receiving surface. The croissant scan has 1,990 triangles and the cake has 13,790. The last delivery loses volume and darkens as warm days accumulate. This visual index uses afternoon temperature sampled by day, clamped to 0.25–1.6 times a 24°C reference and accumulated over a nominal twenty days. It updates at mesh boundaries and carries no food safety or biological meaning. Timber rot thins the stock and removes joinery.
* Each near shop pier has four [carved blocks](../src/world/mesh/facing.rs). A sample of the same stone height map that shades the face displaces the actual vertices on an 8 × 6 grid. Edges slope back into the mortar bed. Flaking render lifts at the perimeter of a missing patch, which casts a narrow shadow on exposed brick.
* [Lost rooms](../src/world/architecture/sections.rs) expose an irregular three-sided slab edge. Joint damage, slab wear and corrosion reduce its projection and the thickness of the torn reinforcement. Each brick fragment uses up to six interlocked broken courses inside its original moving mesh. Header stones along surviving footings disappear as the ruin crumbles and is buried. These details have no independent collision bodies and do not add mass to the saved debris.
* Three photoscanned dead branches provide different silhouettes. Nearby exposed undergrowth selects one when the cell's litter exceeds a site-specific threshold. Pose stays stable as thickness and wetness change. With uniform site keys, about 11% of eligible sites can have a branch at maximum litter. They are small visual details with no collision bodies. The [foliage sampler](../src/world/surfaces/foliage.rs) arranges real cutouts into two shared atlases. The tree forms, seasonal colour and density still come from the local model.

[Source credits and file restoration](CREDITS.md#photographic-material-sources) cover each mesh and material.

## Window lifecycle

[The native entry point](../src/main.rs) keeps rendering on the event-loop thread on macOS and Windows. This lets the graphics surface shut down on the same thread after a screenshot or a quit request. Linux uses Bevy’s pipelined renderer. All three keep the simulation worker, asynchronous mesh generation and multithreaded ECS. The systems that apply user input, time, camera and geometry are explicitly ordered, so a screenshot request reads the current pose.

The portable build test checks both display-free validation and the path from opening a real window to saving a PNG and exiting. It fails if the process hangs after writing an image. On Linux a separate session exercises the controls through X11. See [test commands](BUILD.md#linux-desktop-regression) for the fixtures.

## Light and motion

| Setting | Near, middle, far limits in metres | Directional shadows | Atmosphere |
| --- | --- | --- | --- |
| Low | 14, 48, 134 | 1 cascade, 1024 px, 46 m | Distance fog, FXAA and local sky visibility |
| Balanced | 32, 88, 204 | 3 cascades, 2048 px, 106 m | Fog, bloom, ambient occlusion, temporal antialiasing and contrast-adaptive sharpening |
| High | 53, 132, 302 | 4 cascades, 4096 px, 180 m | Balanced effects plus contact shadows, soft shadows, 36-step volumetric fog, screen-space reflections and masonry relief |
| Ultra | 69, 165, 336 | 4 cascades, 4096 px, 224 m | 64 fog steps, 44 screen reflection steps, 26 contact steps, 32 parallax layers, Ultra ambient occlusion and depth of field |

The [lighting system](../src/light.rs) uses HDR rendering, an ACES fitted display transform and a moving sun. The [sky shader](../src/sky.wesl) takes the shape and internal contrast of clouds from a [4K photographic source](CREDITS.md#photographic-material-sources). Steeper sight lines pass through less marine haze. The simulation determines the sun direction, daylight and weather. High uses Bevy’s experimental percentage-closer soft shadows (PCSS) for widening penumbras, plus a short depth-buffer ray to pick up details where objects meet. The camera discards its temporal history on abrupt cuts and jumps. Fast movement or translucent objects may still leave brief trails.

### What lights a street

A [small field](../src/irradiance.rs) holds the local view of the sky at heights of 0.2, 4, 10 and 18 metres. For each district sample, eight directions look for the steepest nearby obstruction out to eight grid steps. The blocked fraction is the squared sine of the horizon angle for a horizontal, diffuse receiver. Roofs are opaque. Effective crown opacity ranges from 9.5% for bare wood to 52% at full leaf cover. The shader interpolates the result across heights and positions, tinting indirect light with a warmer component near walls. This approximation cannot resolve the underside of a particular ledge. Screen-space ambient occlusion supplies smaller details from Balanced upward.

A 61 × 912 RGBA8 atlas (about 217 KiB) packs this visibility alongside heights, water, current facade albedo, four samples of coloured indirect light, their four dominant directions and a final band for canopy and foundation conditions. The [light transport pass](../src/irradiance/transfer.rs) traces sunlight to each height against the actual roof columns and attenuates it through seasonal crowns. Eight horizontal rays approximate the solid angle and solar incidence of nearby reflectors. The first pass gathers diffuse colour from the wall paint, canopy and local ground, including wet soil or snow. A second pass redistributes some of that energy among neighbours. The first angular moment of the incoming luminance estimates which side of a lamppost or bay should catch that colour. Opposing sources can cancel one another, leaving diffuse fill. The fragment shader weights the result by receiver colour, orientation and metallic fraction. Low skips that exchange in shading.

The clock bins this calculation at 15 simulated minutes. Updates during playback are limited to twice per second, with a catch-up on pause. Thin obstacles, individual window openings and offsets smaller than a four-metre site can leak or lose light. The return gains are tuned for the display transform. This is approximate diffuse transfer, without a hardware ray tracing requirement.

The sun uses relative optical mass from [Kasten and Young (1989)](https://doi.org/10.1364/AO.28.004735) and Beer–Lambert attenuation with illustrative channel depths. A Rayleigh phase and forward aerosol lobe add single scattering to the sky. From Balanced up, the sky and surface shaders use the same moving bank at 505 m and photographic cloud sheet at 1,480 m. Each surface samples along the solar direction from its world position. High and Ultra take extra offset samples to soften the moving edge of the lower bank. The shaders approximate attenuation of lit materials. The CPU light field has no per-cloud shadow map. Exposure responds to overhead cover, cloud, daylight and view pitch. Ultra focuses a simulated 24 mm high sensor at f/3.5 on an approximate centre-line intersection with ground or a building, with blur limited to four pixels. The focus query can miss small props.

### Glazing, wet surfaces and the coast

A [local reflection probe](../src/reflections.rs) samples 256 directions of roof and canopy heights around the observer into a 64-pixel-per-face cubemap with seven roughness levels. It moves in 6 × 4 × 6 m steps and samples seasonal crown cover and colour at the same five-day boundary as ground litter. The [surface shader](../src/surface.wesl) samples up to 13 points along a reflection ray on Balanced and High, 29 on Ultra. The height field returns actual facade colour and approximate glazing patterns even behind the viewer. High and Ultra also use visible geometry on opaque glass, metal, the harbour and asphalt via screen-space reflections. Transparent glass and pools remain forward shaded. On High and Ultra, puddles also trace a ray against the depth prepass and sample the already lit, opaque scene from Bevy’s transmission texture. The search refines a depth crossing, fading back to the local approximation near the frame edge, on uncertain hits or outside 55 m. Thin shapes and objects hidden behind the nearest surface can disappear from the reflection. The probe cannot reconstruct offscreen signage and can change at a cell boundary.

An optical wet film, local depth and surface texture modify asphalt. Damped rings respond to liquid rain. Wave normals change shading, while [tidal elevation](HYDROLOGY.md) moves the water surface and boats and changes the mooring lines. The elevated tidal scenario also restricts outflow through low drain gates. Low retains the base materials and sky visibility.

The [tree builder](../src/world/botany.rs) places branching shoots at limb ends. [Indexed rings](../src/world/botany/wood.rs) carry bark around each bend. Two mipmapped 1024 × 1024 [cutout atlases](../src/world/surfaces/foliage.rs) supply four kinds of leaf sprays and four kinds of low growth. Light can pass through leaves. The tree meshes are shared between instances, with fewer forks and shoots at greater distances. Silhouettes and individual leaves remain approximations, particularly at grazing angles.

The [precipitation shader](../src/air.wesl) moves up to 4,800 quads from one mesh. A local roof and crown map lets precipitation reach newly opened buildings. A separate fraction of the quads falls from wet branches, using the [canopy store](COUPLING.md) for drip. Particle counts never add water to the simulation. The moving leaves, cloud position and precipitation phase are visual. Fast travel [eases changes in light](../src/exposure.rs) to reduce abrupt flashes. Pausing restores the instantaneous weather. The inspector and water model always read the underlying climate. There is no bespoke GPU compute dependency. The model's small spatial grid, checkpoint reconstruction and fixed arithmetic order favor CPU integration.

## Environmental sound

[CPAL output](../src/sound.rs) uses the default device. The callback reads a small, nonblocking stereo mix and never accesses the simulation or allocates buffers during synthesis. Within three sites of the listener, the model weights canopy, road, drainage, surrounding walls and open water. The wind, leaf noise, runoff, birds and insects respond to weather, life and daylight. A bounded feedback delay changes with enclosure. The nearest newly observed collapse can send a directional impact during playback. A seek does not replay centuries of failures. The synthesized sources are illustrative and do not represent tracked wildlife or acoustic ray tracing.

The environmental bed can continue while the clock is paused. **B** releases or opens the stream and saves the preference. Missing output devices leave the visual experience playable. Still images, camera tracks and profiles do not start the device. The [same mixer](../src/sound/field.rs) renders a twelve-second stereo PCM recording with `--listen`, independent of local device availability. No music, microphone or streamed recordings are involved.

## Navigation and persistence

The [observer](../src/camera.rs) walks at 2.85 m/s or flies at 8.2 m/s before speed adjustments. The first-person path subdivides travel into steps no longer than 0.17 m and tries each horizontal axis separately. A 0.24 m margin and simplified footprints provide wall sliding. Flight passes through the geometry. Landing searches nearby ground up to 23 m away. A general-purpose physics engine would add contact and persistence state without improving the small set of interactions being modeled.

[The archive](../src/archive.rs) stores three numbered JSON files with a camera pose and a versioned snapshot, plus separate preferences. A save writes a temporary file, synchronizes it and renames it into place. Reads cap settings at 64 KiB and a point at 16 MiB. Loading reconstructs the seed's static map and checks the schema, dimensions, numeric bounds, failure order, remaining floors and roof exposure. An invalid save is rejected. A save excludes generated meshes, settings, checkpoint history and visual animation phases.

## Extending the installation

For a new landmark, start with its footprint and four structural bays in [the map](../district/src/map.rs). Build interiors, street fronts and roof details in local coordinates in [architecture](../src/world/architecture.rs). Levels, vegetation and wear must continue to read from the snapshot. Keep expensive fittings near the observer and confirm sight lines at all three detail levels.

The 20-block island is deliberately finite. Enlarging the grid requires revisiting the worker budget, snapshot limits, map boundaries, skyline, rain-height encoding, visibility thresholds and movement tests. Rendering a wider ring of blocks alone will not enlarge the simulation. Changing tick semantics, plan generation or stored state requires a version decision and new save and replay fixtures.
