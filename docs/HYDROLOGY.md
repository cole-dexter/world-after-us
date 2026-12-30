# Follow a storm down Tideway

Start a new Bellwater world and visit the opening street during rain. From the repository root, launch a [local build](BUILD.md) with

```sh
target/release/world-after-us --seed 1979 --view 1 --days 34 --hours 13
```

Look down at the road near the parked car. Press **I** and move the crosshair across the pavement. In a catchment with standing water the upper line shows depth at the half-metre sample under the crosshair. A dry tile can be surrounded by water. The pool reading below, where present, is the average across that four-metre catchment. The grate reading reports blockage, and the aquifer reading is the fraction of local groundwater capacity filled.

Press **O** for moisture. Small squares near the observer show the stored pool, blending toward pale blue over the first 12.5 mm of depth. Large squares show the longer-term wetness of each catchment or dampness of a roof. Even after the street stops shining, water can remain in low spots.

## The same weather at different playback speeds

The [climate integrator](../district/src/climate.rs) divides each five-day interval into segments of at most one hour, splitting at storm boundaries. The [water solver](../district/src/water/storm.rs) joins consecutive wet segments into one event and keeps each intervening dry period separate. Snowpack and potential melt accumulate in chronological order. Rain, actual melt and upstream discharge enter the water balance for each event. Flow is assumed to reach the downstream end of a short urban catchment within that event. Equal totals spread across different durations can give different runoff because drains and infiltration have finite rates.

The worker advances a fixed five days at a time. During pauses and playback up to a day per second, a separate view recalculates the current partial interval from its last committed boundary, rounded down to a half hour. Pool meshes and the inspector use the same view. Fast scrubbing uses the completed five-day results until playback slows or pauses. Neither the half-hour display nor the camera position can alter future flow. The snow mesh still updates on five-day boundaries. Saved worlds from revisions 1–4 retain their earlier routing rules.

## Trees, inlets and cellars

In new worlds, [water and leaf transport](COUPLING.md) links a tree to the street below and to buildings farther downstream. The inspector reports leaf mass at grates and water in cellars. The rainfall budget includes liquid and snow held in branches. Roof leaks and surcharged inlets can feed the same cellar. Water entering a cellar leaves the donor store.

## Where the water goes

Each 4 × 4 m site has 64 equal-area samples on a 0.5 m grid. The bed includes road crossfall, local settlement, surface irregularities and a depression at a drain. At the downhill edge a low point and a 2 mm lip set the spill elevation. Summing the depth below this elevation gives the storage available before overflow. Damage and root lift deepen depressions and loose sediment smooths them. Computing the unscaled storage once keeps a millennium of weather tractable.

At a known total volume, sort the bed samples from low to high and raise the water level until the stored volume matches the sum of inundated depths. A millimetre on one sample equals 0.25 L. The same mean depth over the whole site equals 16 L. The renderer interpolates the wet boundary using those 64 depths. Its vertical position includes a small drawing offset to avoid flickering. The scheme assumes the pools inside a site equilibrate. Transfer between sites uses the four-metre network. It cannot resolve the velocity of a particular rivulet or flow across a blocked path between individual hollows.

* Standing roofs retain 0.3 mm before runoff enters the adjacent downspout cell. A collapse removes that downspout.
* Each event permits up to 0.225 mm/h of infiltration, scaled by surface porosity. Cracks, fragmentation and roots open the pavement. Plant use and evaporation depend on light, canopy and living cover.
* Clear grates remove up to 11.25 mm/h of catchment depth (0.05 L/s). The rate falls with the square of the remaining opening. Water above the spill threshold passes through the network from high sites to low sites. Closed depressions have a 64 mm mean-depth ceiling. Deeper water leaves the modeled domain, and individual low samples can exceed 64 mm.
* Percolation below the 85 mm root-zone store recharges a local perched reservoir after all events. A specific yield of 0.15 in a layer 0.8 m thick gives 120 mm capacity. A dry root zone draws from prior groundwater storage by capillary rise. Slow drainage and overflow leave the budget. Standing roofs bypass this store.
* Runoff above 1 mm/h can entrain loose cover, with roots protecting up to 87% of the exposed material. Fines settle in the next catchment and can move again in the next five-day step. Cover above 650 mm is counted as sediment export. Transport uses equivalent bulk thickness across equal areas. Separate monthly litter, deposition and erosion models still approximate local production and loss.

The resulting cover changes infiltration through relief, rooting depth and burial. The ground mesh samples cover and root lift on shared two-metre vertices. Visible displacement is capped at 124 mm because much of the cover fills voids. The original transport network, curb datum and walking heights remain fixed.

## A rising harbour

Press **5** to visit the breakwater. Watch the waterline, the fairleads on the launches and the painted depth staff on the first working pier ahead. The stripes are 10 cm apart, with a yellow mark at the original mean sea level. The sea and floating boats share a vertical translation. Each mooring stretches between a moving boat and a fixed cleat, with an approximate sag. Foundering still depends on steel loss.

For the same daylight and weather, compare the first two commands. The third shows the raised harbour closer to low tide the following morning.

```sh
target/release/world-after-us --seed 1979 --view 5 --climate portland
target/release/world-after-us --seed 1979 --view 5 --climate highwater
target/release/world-after-us --seed 1979 --view 5 --climate highwater --hours 18
```

The model adds three cosine waves to a mean elevation of −1.76 m relative to the street. The principal lunar semidiurnal constituent M2 has period 12.4206012 hours and amplitude 0.56 m. Solar S2 contributes 0.17 m every 12 hours. Diurnal K1 contributes 0.06 m every 23.934472 hours. The first two drift in and out of phase over roughly 14.8 days, producing a spring–neap cycle. All three start at their crests. Elapsed hours keep the phase continuous through the 360-day calendar and saved checkpoints.

**High water** repeats Portland weather with a fixed 0.8 m increase in mean sea level. At the start the harbour reaches −0.17 m, falling to −1.66 m at hour 18. It remains below the street. Gravity outlets serving grates in the easternmost 24 m lose capacity linearly from −0.95 m and close at −0.60 m. Flap gates prevent backflow. The solver samples closure at the centre of each weather interval, then subtracts the equivalent closed hours from each event’s drain time. A high tide during a storm can leave more rain on the street. The other scenarios stay below the closure threshold.

This is a paired sensitivity test. The harbour and pipes are fictional, the amplitudes are scenario values, and the sea-level offset has no forecast date. This model omits surge, wave run-up, astronomical phase corrections, line tension and overtopping. The shaders add wind ripples independently of the tide.

## Local checks

```sh
cargo test --release --locked -p district --lib water::storm
cargo run --release --locked -p district --example storm_check -- 10
```

The [fixture](../district/examples/storm_check.rs) finds a daylight rain view during the first 40 days of the evolving district. It samples 432 m² on Tideway, at site centres within 4 m of the track centreline and between −15 and +18 m along Z. The figures below use seed 1979 and the Bellwater climate on snapshot revision 6.

| Hours relative to the opening command | Rain (mm/h) | Area over 1 mm deep (m²) |
| ---: | ---: | ---: |
| −6 | 0 | 137.25 |
| 0 | 4.40 | 205.75 |
| +6 | 0 | 167.50 |
| +12 | 0 | 134.00 |
| +24 | 0 | 94.75 |

A second check holds buildings, vegetation and drainage fixed for ten simulated years to isolate the solver. For each of 720 updates it compares initial storage plus rain and snowfall with final storage plus evaporation and export. Melt is an internal transfer. The largest absolute error in mean depth over the district was below 0.00004 mm in each of the three climates listed below. The [one-year coupling tests](COUPLING.md) also cover the higher tidal boundary and recorded Portland weather.

| Climate | Rain and snow (mm/year) | Evaporation and plant use (mm/year) | Export (mm/year) |
| --- | ---: | ---: | ---: |
| Bellwater | 923.6 | 228.7 | 693.3 |
| Portland normals | 1,090.0 | 216.7 | 869.3 |
| Portland +3 °C | 1,090.0 | 230.6 | 857.1 |

The difference between inputs and outputs remains in storage. Numerical closure measures bookkeeping. Drain ratings, permeability, topography, groundwater exchange and erosion coefficients are scenario assumptions. No survey, gauged storm or measured soil profile calibrates this fictional district. The model omits lateral groundwater flow, dynamic sewer pressures, individual basement geometry and changes to drainage routes after major earth movement.
