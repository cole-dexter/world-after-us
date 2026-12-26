# How Bellwater changes

Bellwater is a fictional coastal neighborhood. Its model is tuned for an interactive artwork. The units help explain how processes are connected. The coefficients have no calibration against surveys or buildings. Do not use this model to judge the condition, safety or remaining life of an actual structure.

## A walk through the model

1. At Tideway, press **I** and aim down at a joint in the paving. **O** shows moisture. Look across a gutter and a planted square. The four-metre squares represent areas of ground, so several individual paving stones share one reading.
2. Use **]** to advance a decade. Press **O** again for roots, then again for damage. The last press clears the overlay. Follow the same square as its damage permits more infiltration and plants begin to spread.
3. Use **3** to look at the exchange. Aim at a wall with **I** on. Look at the condition of that corner, its moisture, and the margin between support and load. Press **2** to see the district from above. When one corner loses a floor the adjoining corners may be left with less support.
4. Save with **F5**. Jump a century with **J**. **C** takes the same camera back to the first afternoon and **C** again returns to the later state. **F9** restores the saved time, seed and camera. Try **N** with another seed. The landmarks remain recognizable and the succession and failure history change.

The six guided stops use the same navigation commands and simulator. Their dates and captions are framing devices. No scene, failure or vegetation is triggered by entering a stop.

## Coordinates and time

| Quantity | Value |
| --- | --- |
| Origin and axes | Metres, Y up, X east, north along negative Z |
| District | 4 by 5 blocks at 60 m pitch, 240 × 300 m inside the seawall |
| Sampling | 61 × 76 sites at 4 m intervals, including boundary samples |
| Built form | Four linked corner bays per lot, 3.45 m per level, 0.16 m curb |
| Calendar | Starts at 16:24 on 23 May in year 0. Twelve 30-day months make one 360-day year |
| Water and surface wear | Every 5 days, 72 updates per year |
| Ecology and structures | Every 30 days, after that interval's water updates |
| History | Ten-year checkpoints through year 500, at most 51 in memory |

The model stores whole elapsed seconds. Weather and light can change between the discrete updates. A five-day tick always covers the same interval, even when divided across frames, saves or pauses. The [calendar and forcing](../district/src/climate.rs) integrate the partial civil days at the two ends of a tick. Within an interval the weather display may say it is raining before the next water balance is committed.

The [map](../district/src/map.rs) fixes the initial buildings, local rooting depth, approximate light access, catch basins and downhill neighbors. Roof cells initially route runoff to a corner downspout. Each ground cell has four neighbors. An outward neighbor at the edge refers back to the edge cell. The island beyond this model, including the viaduct and lighthouse, is scenery.

## One five-day update

**Weather.** A seeded four-day front and a daily variation determine cloud, wind, rain onset, duration and depth. Smooth annual and daily curves give a daylight fraction, solar elevation proxy and temperature in °C. The model accumulates precipitation and potential evaporation in millimetres. A mean temperature within 3.5 °C of freezing adds freeze–thaw exposure. Cold precipitation has a snow appearance. The water model treats it as liquid equivalent with no snowpack, tides, groundwater or sea-level rise.

**Water.** [Each site](../district/src/water.rs) has a pore store capped at 85 mm and surface storage capped at 64 mm. Rain enters the surface store. Porosity limits infiltration to at most 27 mm times local porosity per update. Cracks and roots make hard surfaces more permeable. Shade modifies evaporation, and living cover draws water from the pore store. Deep drainage leaves the model. An open catch basin can remove up to 80 mm per tick, scaled by its remaining unclogged fraction.

After these withdrawals a depression retains a small amount of water. A donor sends 93% of the excess to its outlet, unless it is a local minimum or an exposed former roof. All transfers arrive together after all donors finish. Overflow above 64 mm counts as export. The water test checks the following balance using equal statistical weight for each sample, including edge samples.

```text
previous pore + previous pool + rain
    = next pore + next pool + evaporation and transpiration + export
```

A millimetre across an interior 4 × 4 m square corresponds to 16 litres. The simulation's budget sums depths over the samples. It does not compute real island discharge. The retained wetness index blends 74% of the previous value with 26% of current saturation and pooling.

**Wear.** [Ground damage](../district/src/ecology.rs) accumulates from baseline fatigue, wetness, wet freeze–thaw exposure, root pressure, ponding and small local depressions. Asphalt, paving and the track bed resist damage differently. Organic debris and roots increase blockage. The next water tick uses that new porosity and clog state. The lines, moss and broken patches are fine-scale visual interpretations of a cell value.

## One monthly update

Grass, scrub and tree cover can overlap vertically. Their values range from zero to one. A double buffer gives every site the same previous state of its neighbors. Seed rain comes from nearby cover, local vegetation and a small outside supply. Substrate and damage set the barrier to establishment. Light, water availability, warmth, competition and prolonged pooling affect recruitment and loss.

A tree requires sufficient rooting depth and spacing. It cannot establish on a standing roof. Each stand has age in years, a local growth ceiling and a seeded chance of mortality that increases with age and stress. Dead stands contribute litter. Roots respond gradually to the vegetation on and around the site. Litter decays faster when warm and wet. Rendered crown shapes add diversity to one shared tree model.

Each [corner bay](../district/src/structure.rs) samples a ground site and a roof site. Rain, wet feet, roof leakage and ivy contribute to damp. Warm dampness promotes timber decay. Salt exposure toward the eastern waterfront and cracking accelerate corrosion. Wet freezing, roots, leakage and corrosion open cracks. Spalling accelerates once combined cracking and corrosion exceed a threshold. Vegetation can climb walls once there is local access.

A corner's normalized support falls with cracking, corrosion, spalling and timber loss. Demand depends on remaining floors, wind, ponding, vegetation and the height of adjacent bays. Two neighboring bays can share reserve if they still reach the affected level. The graph reads those ties from the previous month's structure. When support falls below demand, that bay loses one level. The next month's support test includes the changed geometry. A bay can lose at most one level per month. The final loss exposes its cells to ground succession.

**Debris.** A failure records nine seeded fragments. The solver uses 30 Hz steps for at most five seconds, gravity of 9.81 m/s², a vertical rebound factor of 0.18 and lateral speed retention of 0.54 on impact. Adjacent wall footprints constrain horizontal motion. Some fragments stay on a slab. Ground strikes add surface damage, inhibit grass and can obstruct a drain. Later floor losses can lower pieces resting on a slab.

The snapshot stores the event and final positions. During continuous playback through one year per second, a nearby newly observed failure can replay those same integration samples with visual interpolation. One recent floor per resident block can be in motion. Leaps, loading, reduced motion and very high speeds resolve directly to rest. Pausing settles any moving pieces. There are no fragment-to-fragment contacts, stress tensors, engineered joints or rigid-body simulations of entire buildings.

## What the inspector can tell you

The reticle samples model columns and surfaces along a ray. Fine fixtures, panes, foliage and individual chunks of rubble are outside that query. If no volume is hit, the fallback samples the nearby ground. Numbers correspond to the current simulation tick. Explanatory text highlights one active influence and does not establish a unique cause. The map shows site values. Actual cracks, stems and small puddle shapes are procedural geometry inside those sites.

Every site accumulates a separate metal wear index over five-day intervals. Salt exposure increases toward the harbor. Rain, retained moisture, standing water and litter accelerate oxidation. This also weathers fixtures at planted sites where there is no pavement to crack. Point the inspector at the road or track bed to read the local index. Vehicles use this value to weather paint and window frames. Growth on them also depends on nearby grass, scrub and litter. Details such as the bakery's paper bags use the decay of their parent bay. The clock on the exchange is stopped. The live clock in the corner of the display belongs to the simulation.

## Reproducibility

A seed and a site's or bay's identity determine the variation. Event samples also use the month or event time. No mutable random stream depends on camera direction, mesh build order, graphics preset or frame rate. The [timeline](../district/src/timeline.rs) restores an earlier state and integrates forward on rewind. A save contains the current state, not its entire history. A first rewind after a load may have to start at year zero. Snapshot version 2 includes the metal index. The program reconstructs that field for a version 1 review save by replaying the original seed and checks the remaining fields for exact agreement. Incompatible histories are rejected.

The regression tests compare exact snapshots on the same build, including after serialization, reloading and different advance schedules, and check every trajectory endpoint in the default 500-year run. Cross-platform bit equality, compatibility with future file versions and identical rendered pixels across GPU drivers are outside these guarantees.
