# The tide line

**Strata preview · model 10**

Use F3 and choose visit **11**. Descend from the ridge, pin a strip of grass with Z and use X to find **Tidal meadow**. Read time flooded, tall and short grass cover, accumulated deposit, scour loss and wave shelter. The numbered visits are separate histories. Visits 09, 10 and 11 use the same seed and year with different forcing. Visit 12 and 13 follow a single storm at high water and ebb.

## A changing shoreline

The old model could leave broad, bare ground wherever salt suppressed ordinary plants. Here a tidal meadow can occupy the gap, reduce erosion and change the route of future floods. Only the Exposed and gauge-driven histories admit seawater onto the district through the spill search. The synthetic Exposed trajectory is a stress test. It assumes a specific rise in sea level and provides no probabilities.

* A 4 × 4 m site records hours with a connected path from the sea over its current sill. The gauge histories sample every six minutes, the synthetic coast every fifteen. A five-day update accumulates actual hours separately from the depth-weighted storm dose. Sampling always starts at the tick boundary even if the visitor pauses between ticks.
* Each 30-day month, the model smooths the flooded fraction with weight `0.018 + 0.147 × growing activity`. Tall and short plants have different responses to that history. They share finite area. New seed requires wetting, salt and recurrent exposure. Lateral spread uses the previous month's four neighbours. Light, soil, broken pavement, overhanging trees, drowning and drying affect success.
* Cover changes evapotranspiration, litter, nitrogen demand, material wash and wave scour. A closed sward at 16% monthly flooding and unit supply intercepts 2.8 mm of equivalent deposited thickness per year before scour. Capture saturates at 1.15 times this reference. Bare sites intercept 8.5% as much. Export is limited by sediment already present. The new bed height enters the next flood search, local relief, walking surface and rooting depth.
* Import minus export equals tidal storage. The ledger converts millimetres to cubic metres using site area. It is separate from the building mineral ledger in kilograms. The sea is an open sediment boundary. There is no upstream supply depletion, explicit current transport, peat compaction or resolved marsh channel hydraulics. Neither the clumps of blades nor individual waves add water to the solver.

## What constrains the numbers

[Plum Island Estuary observations](https://doi.org/10.1890/06-0452.1) describe typical growing-season inundation of about 35% for tall smooth cordgrass and 12% for saltmeadow cordgrass and the short form of smooth cordgrass. These values anchor two response peaks. The group names combine species and growth forms. The widths, competitive rates and how plants modify erosion are assumptions.

[Goodman and colleagues](https://www.sciencedirect.com/science/article/pii/S0025322706002313) measured marker horizons at 11 relocated Maine marsh sites over 1986–2003. Average vertical accretion was 2.8 mm/year with a range of 1.4–4.2. That measurement includes processes the simplified deposit layer does not separate. It supplies a scale for the model, so agreement is not independent validation.

In a controlled plot with 35% inundation, 5 m/s wind, full light, fixed flooding and ten years of establishment, the following 17 years produced **1.55, 3.13 and 4.71 mm/year** at half, reference and 1.5 times supply. The upper stress case exceeds the measured range. This plot intentionally holds flooding constant to isolate accretion. The district updates elevation and flooding together.

## Matched millennium runs

Three seeds (1979, 829 and 5017), each using the same Exposed climate at trials 17, 0 and 18. A pair changes the incoming sediment multiplier only. The sample describes sensitivity to these inputs, with no confidence interval or assigned likelihood.

For the guide's seed 1979, the three low, reference and high runs retained about 36,612, 44,735 and 48,917 m³ of tidal material by year 1,000. Corresponding meadow area was 5.35, 4.86 and 3.90 hectares. Sediment can raise land beyond the inundation band that supports the plants, so adding sediment need not expand the meadow. The paired audit reports the spread across seeds and the high-minus-low change for each metric.

## What to look for

* **01 and 08** share the street camera. Look for changes in the bark, low growth, branching and patches of sky. Thin leaves still use cutout textures. Far woodland uses simplified crowns.
* **02 and 03** bracket a support failure. Inspect window recesses, broken frames, service passages, stair flights, pipework and exposed plaster. These interior details follow the bay state. Individual furnishings have no independent structural solver.
* **12 and 13** show the freight quay. Compare the gauge against the stained pilings and look along the water for crossing swells, sheltered foam streaks and reflections. Half-metre relief shapes the wet fringe. Wind, camera footprint, submerged supports and the surviving deck affect appearance. Offshore landmarks use regional exposure.
* **Extreme** gathers a second diffuse return from neighbouring surfaces in the local 37.5 cm voxel grid. Opaque backs block the ray, leaves can transmit a fraction. Roughness controls reflection width. This cache is an approximation with a finite extent. F8 traces a still independently on the CPU, separates the glossy return of wet and coated materials, stratifies the first material choice and suppresses isolated high-variance sparks. Real-time frames and stills use different lighting algorithms.

## Local reproduction

Build and generate the [16 visits](BUILD.md#strata-preview-packages) from this revision. A version 9 player save keeps the old solver. Use a new world for the marsh model and a separate folder for each build's visit files. Use an empty output directory for each check.

```sh
cargo test --release --locked -p district --lib land::marsh -- --nocapture --test-threads=1
cargo test --release --locked -p district --test marsh
python3 scripts/strata_runs.py --marsh dist/tidal --jobs 2
python3 scripts/marsh_range.py dist/tidal
# Set app to the extracted executable. The error check uses Pillow.
"$app" --field 11 --readings dist/ridge.json
python3 scripts/photo_error.py "$app" dist/optics
```

The survey records all 72,000 water updates per case in cumulative budgets. Each run checks the end state after rewind and export. The audit recomputes final cover and storage from 4,636 sites, tests water and mineral residuals and reports paired differences. Repeating the [59-case design](BUILD.md#strata-preview-packages) is a separate experiment. The previous [model 9 verification](evidence/README.md) describes that revision only.
