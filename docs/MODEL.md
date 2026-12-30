# How Bellwater changes

Bellwater is a fictional coastal neighborhood. Its model is tuned for an interactive artwork. The units help explain how processes are connected. The optional [Portland scenarios](CLIMATE.md) use NOAA temperature and precipitation summaries. Material, soil and ecological coefficients have no site calibration. Do not use this model to judge the condition, safety or remaining life of an actual structure.

## A walk through the model

1. At Tideway, press **I** and aim down at a joint in the paving. **O** shows moisture. Look across a gutter and a planted square. The four-metre squares represent areas of ground, so several individual paving stones share one reading.
2. Use **]** to advance a decade. Press **O** again for roots, then again for damage. Continue through ground displacement, salt and humus to clear the overlay. Follow the same square as its damage permits more infiltration and plants begin to spread.
3. Use **3** to look at the exchange. Aim at a wall with **I** on. Look at the condition of that corner, its moisture, and the margin between support and load. Press **2** to see the district from above. When one corner loses a floor the adjoining corners may be left with less support.
4. Save with **F5**. Jump a century with **J**. **C** takes the same camera back to the first afternoon and **C** again returns to the later state. **F9** restores the saved time, seed and camera. Try **N** with another seed. The landmarks remain recognizable and the succession and failure history change.

The six guided stops use the same navigation commands and simulator. Their dates and captions are framing devices. No scene, failure or vegetation is triggered by entering a stop.

## Coordinates and time

| Quantity | Value |
| --- | --- |
| Origin and axes | Metres, Y up, local north along negative Z, local east along positive X |
| District | 4 by 5 blocks at 60 m pitch, 240 × 300 m inside the seawall |
| Sampling | 61 × 76 sites at 4 m intervals, including boundary samples |
| Built form | Four linked corner bays per lot, 3.45 m per level, 0.16 m curb |
| Calendar | Starts at 16:24 on 23 May in year 0. Twelve 30-day months make one 360-day year |
| Water and surface wear | Rain and dry events within five-day commits, 72 commits per year |
| Ecology and structures | Every 30 days, after that interval's water updates |
| History | Ten-year checkpoints through year 1,000, at most 101 in memory |

The model stores whole elapsed seconds. Weather and light can change between the discrete updates. A five-day tick always covers the same interval, even when divided across frames, saves or pauses. The [calendar and forcing](../district/src/climate.rs) integrate the partial civil days at the two ends of a tick. Half-hour previews reconstruct water without modifying the committed state.

The [sun path](../district/src/solar.rs) assumes a circular orbit at latitude 44° N, with an axial tilt of 23.44°. Grid north points 76° west of geographic north. The clock uses local apparent solar time, so solar noon falls at 12:00 throughout the year. The daylight factor fades across the horizon. The model omits atmospheric refraction, time zones and the equation of time. The same sun directions determine long-term light access for plants and water.

The [map](../district/src/map.rs) fixes the initial buildings, local rooting depth, catch basins and downhill neighbors. Roof cells initially route runoff to a corner downspout. Each ground cell has four neighbors. An outward neighbor at the edge refers back to the edge cell. The island beyond this model, including the viaduct and lighthouse, is scenery.

## Light between buildings

[Sunlight access](../district/src/access.rs) uses the current height of each structural bay. The ground under a standing bay receives its sample at the roof, 3.45 m per remaining floor above the curb. When the last floor falls, the receiver returns to ground level. The model traces rays from the centre of each four-metre cell up to 56 m horizontally. At each grid crossing it tests the height of the next cell against the height of the ray.

The annual estimate samples the solstices and equinoxes every two hours from 06:00 through 18:00 solar time. It ignores sun positions at or below about 0.6° above the horizon. Each visible direction contributes in proportion to the vertical component of the sun vector. The two equinoxes share the same path and count twice. An assumed diffuse component supplies 30% of full exposure even when every direct ray is blocked.

Falling floors can open a nearby courtyard to sunlight. The resulting exposure changes evaporation, snowmelt and monthly plant growth. The simulation caches ray paths and recomputes the affected sites together after each month with failures. Loading or rewinding updates the cache from the restored heights. The cache stays outside the save file.

This estimate averages the year and omits obstacles beyond the sampling range, rooftop equipment, trees and cloud along the rays. Tree cover and cloud affect the model separately. A moving shadow on screen can cross a site between samples.

## One five-day update

**Weather.** The [historical option](CALIBRATION.md) cycles through thirty years of daily weather from Portland, Maine. In the default scenario a seeded four-day front and daily variations set cloud, wind and the timing and depth of precipitation. The temperature curve combines seasonal and daily variation with the mean and cloud cover of consecutive days. Morning blending keeps the transition smooth across midnight. The model samples that same air temperature in intervals of at most one hour, splitting at storm boundaries and the start and end of each five-day step. Midpoint samples drive potential evaporation, growing conditions and precipitation phase.

**Freeze and thaw.** A thaw counts when air temperature crosses from at or below 0 °C to above 0 °C between consecutive sample boundaries. A cold spell crossing several updates contributes once when it ends. The wear model multiplies local moisture by the number of thaws per five days divided by five, capped at one. This air-temperature index can miss brief crossings within an interval. It approximates exposure without solving the temperature or ice content inside soil, concrete or brick.

**Snow.** Below −1 °C all precipitation falls as snow. Above 1 °C it falls as rain. Between them the snow fraction decreases linearly, with equal parts at 0 °C. Each cell stores snow as millimetres of water equivalent, the liquid depth it would yield on melting. One millimetre of water equivalent represents one kilogram of water per square metre. The thickness of fresh snow depends on its density.

The [temperature-index calculation](../district/src/climate.rs) applies 1.75, 2.25, 2.75 or 3.25 mm of possible melt per degree-day above freezing. Sites fall into four equal bands of light exposure, after tree cover reduces the local light factor by up to 35%. Sunlit sites melt faster. During each interval, first add that interval’s snowfall, then remove at most the snow available. The implementation summarizes each class once per tick by tracking surviving new snow and how much older snow could have melted. A warm Monday cannot melt snow that first falls on Wednesday.

Snow and runoff reach the saved state together every five days. The air can change before the ground does. For a reproducible example, on seed 1979, compare elapsed days 235, 240 and 255 in the first winter. Look for the winter pack on day 235, longer retention in the shade after warming, and the thaw by day 255.

**Water.** Since revision 5, [storm routing and depression storage](HYDROLOGY.md) use timed precipitation events, 64 half-metre relief samples per site, ordered downhill spill, groundwater exchange and sediment transport. The sea-level experiment also restricts some gravity drainage. A millimetre across one interior 4 × 4 m site corresponds to 16 litres. The budget uses equal sample areas including the edges. Melt transfers between stores and contributes no new mass.

```text
initial storage + rain + snowfall = final storage + evapotranspiration + export
storage = soil + surface + groundwater + ground snow
        + branch liquid + branch snow + cellar water  (last three in revision 6)
```

Earlier snapshots use [the original routing](../district/src/water.rs). In versions 2–4 a donor sends up to 93% of excess water to an outlet after infiltration and drainage, with all transfers arriving together at each five-day boundary. Those histories exclude the groundwater store.

**Wear.** [Ground damage](../district/src/ecology.rs) accumulates from baseline fatigue, wetness, wet freeze–thaw exposure, root pressure, ponding and small local depressions. Asphalt, paving and the track bed resist damage differently. Organic debris and roots increase blockage. The next water tick uses that new porosity and clog state. The lines, moss and broken patches are fine-scale visual interpretations of a cell value.

### What happens between water updates

The [street sheen](../src/exposure.rs) estimates a thin film from the last eight simulated hours in five-minute segments. Liquid precipitation adds to a film capped at 0.45 mm. Wind, temperature and sunlight dry it. Snowfall alone does not wet the asphalt. This district-wide estimate only changes reflectivity and color, so returning to a time gives the same sheen without adding water twice to the balance. Version 5 previews storage every half hour while paused or playing at up to one day per second. Faster travel and legacy timelines use the five-day state. Snow geometry follows committed updates. Their outlines and the thickness of snow on roofs and parked vehicles are visual approximations. Walking height stays the same.

## One monthly update

Grass, scrub and tree cover can overlap vertically. Their values range from zero to one. A double buffer gives every site the same previous state of its neighbors. Seed rain comes from nearby cover, local vegetation and a small outside supply. Substrate and damage set the barrier to establishment. Light, water availability, warmth, competition and prolonged pooling affect recruitment and loss.

A tree requires sufficient rooting depth and spacing. It cannot establish on a standing roof. Each stand has age in years, a local growth ceiling and a seeded chance of mortality that increases with age and stress. Dead stands contribute litter. Roots respond gradually to the vegetation on and around the site. Litter decays faster when warm and wet. In new worlds, [five competing species](LIVING.md) respond to wind, rooting depth, wetness and disturbance. Dead wood and fallen stems add habitat. The original single stand model remains available through older saves.

Each [corner bay](../district/src/structure.rs) samples a ground site and a roof site. Rain, wet feet, roof leakage and ivy contribute to damp. Warm dampness promotes timber decay. Salt exposure toward the eastern waterfront and cracking accelerate corrosion. Wet freezing, roots, leakage and corrosion open cracks. Spalling accelerates once combined cracking and corrosion exceed a threshold. Vegetation can climb walls once there is local access.

Since revision 5, [individual decks, joints and footings](LIVING.md) track their own damage. Carbonation, chloride exposure, saturation and foundation wear affect capacity. A corner's normalized support falls with cracking, corrosion, spalling and timber loss. Demand depends on remaining floors, wind, ponding, vegetation and the height of adjacent bays. Two neighboring bays can share reserve if they still reach the affected level. The graph reads those ties from the previous month's structure. When support falls below demand, that bay loses one level. The next month's support test includes the changed geometry. A bay can lose at most one level per month. The final loss exposes its cells to ground succession.

**Debris.** A failure records nine seeded fragments. The solver uses 30 Hz steps for at most five seconds, gravity of 9.81 m/s², a vertical rebound factor of 0.18 and lateral speed retention of 0.54 on impact. Adjacent wall footprints constrain horizontal motion. Some fragments stay on a slab. Ground strikes add surface damage, inhibit grass and can obstruct a drain. Later floor losses can lower pieces resting on a slab.

The snapshot stores the event and final positions. During continuous playback through one year per second, a nearby newly observed failure can replay those same integration samples with visual interpolation. One recent floor per resident block can be in motion. Leaps, loading, reduced motion and very high speeds resolve directly to rest. Pausing settles any moving pieces. There are no fragment-to-fragment contacts, stress tensors, engineered joints or rigid-body simulations of entire buildings.

## After the first failure

The [decay model](DECAY.md) tracks section loss in millimetres, the fraction of a wearing course that has broken apart, loose cover depth and the separate history of each collapsed corner. Each monthly update uses the current moisture, roots, litter and thaw exposure. Newly fallen masonry accumulates its first post-collapse weathering in the following month. The original impact history remains intact for replay. Settled fragments gradually lose exposed radius and can cease to obstruct a walker. The collision query, snow caps and vehicle meshes use the same local frame condition.

## What the inspector can tell you

The light access reading uses the same rays as the model, evaluated against the displayed heights before local tree shade. The percentage describes average annual access at the selected site. For saves using the original liquid-only model it reports the original fixed site estimate.

The reticle samples model columns and surfaces along a ray. Fine fixtures, panes, foliage and individual chunks of rubble are outside that query. If no volume is hit, the fallback samples the nearby ground. Numbers correspond to the current simulation tick. Explanatory text highlights one active influence and does not establish a unique cause. The map shows site values. Actual cracks, stems and small puddle shapes are procedural geometry inside those sites.

Every site accumulates a separate metal wear index over five-day intervals. Salt exposure increases toward the harbor. Rain, retained moisture, standing water and litter accelerate oxidation. This also weathers fixtures at planted sites where there is no pavement to crack. Point the inspector at the road or track bed to read the local index. The steel loss readout estimates one face of reference steel at that site. It cannot measure the remaining thickness of a specific door or axle. The damage overlay tracks cracking. The inspector switches to breakup as pavement separates and shows rubble loss and burial at collapsed bays. Vehicles use this value to weather paint and window frames. Growth on them also depends on nearby grass, scrub and litter. Details such as the bakery's paper bags use the decay of their parent bay. The clock on the exchange is stopped. The live clock in the corner of the display belongs to the simulation.

## Reproducibility

A seed and a site's or bay's identity determine the variation. Event samples also use the month or event time. No mutable random stream depends on camera direction, mesh build order, graphics preset or frame rate. The [timeline](../district/src/timeline.rs) restores an earlier state and integrates forward on rewind. A save contains the current state. A first rewind after a load may have to start at year zero.

New worlds use version 10. This adds [tidal meadows and sediment exchange](MARSH.md) to the version 9 landscape model. It retains floor member histories, mineral inventories, directional tree crowns, deadwood, rooting conditions and the hydraulic connections to the shore. See the [station records](STATIONS.md), [tree measurements](GROVES.md) and [snow checks](SNOW.md) for specific comparisons. A millennial trajectory is an illustrative scenario. There are no thousand-year observations of this district against which to validate it.

Formats 7 and 8 were internal experiments. The preview accepts the original formats 1 through 6 as well as versions 9 and 10. Version 9 worlds keep their original tide sampling and have no tidal meadow ledger. Keep a copy before saving a legacy world. Version 6 records [canopy water, snow, mobile leaves, trapped leaves and cellar flooding](COUPLING.md). Version 5 preserves its storm network and separate member histories without these stores. The saved climate selects weather at every resolution, including cold rewinds. Older worlds retain their original update rules. Version 4 introduced persistent decay histories. Hardscape breakup increases the next water interval's infiltration potential. Loose cover and the opened base increase the effective rooting depth. Version 3 retains its original snow, solar access, infiltration and plant rules. Version 2 retains fixed site lighting, daily-mean thermal forcing and liquid-only hydrology. Version 1 replays that older model to recover and verify its metal wear history before continuing as version 2.

An older archive without the two exposure arrays is reconstructed from the seed and its own model up to the saved instant. The loader keeps the saved state and attaches the reconstructed material history. That first load can take as long as a simulation from the beginning. The next save stores the arrays alongside the original model version. This lets older worlds show material loss while preserving their original growing conditions. Older executables cannot read these extended saves. Keep a separate slot for the original file.

The regression tests compare exact snapshots on the same build, including after serialization, reloading and different advance schedules, and check every trajectory endpoint in the default 1,000-year run. The model keeps the same time steps throughout. In the revision 5 default run, six bay floors remain at year 500 and none at year 1,000. The water balance, plant competition, growth and mortality continue to change the landscape through year 1,000. Cross-platform bit equality, compatibility with future file versions and identical rendered pixels across GPU drivers are outside these guarantees.

## A numerical check on the weather

The [forcing check](../district/examples/forcing_check.rs) compares the integrator with five-minute samples from the public weather function over 100 years on seed 1979. It samples rain at interval midpoints and temperatures for thaw events at interval boundaries. In the Linux release profile there were 7,200 five-day comparisons.

| Water input | Mean absolute difference per update | Largest absolute difference per update |
| --- | ---: | ---: |
| Rain | 0.04269 mm | 0.48010 mm |
| Snow water | 0.00920 mm | 0.38214 mm |

The thaw index differed in 8 intervals. The hourly calculation can miss brief crossings. Both paths use the same synthetic weather. These numbers measure numerical agreement at two time resolutions. Validation against observed climate, actual buildings or ecological surveys remains outside this model.

```sh
cargo run --release --locked -p district --example forcing_check
```
