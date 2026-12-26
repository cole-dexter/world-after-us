# What survives in Bellwater?

On Tideway, compare **K** → **100**, **300**, then **1000**. Keep the camera fixed. Look for missing panels, flattened frames, broken kerbs and the line of the former tramway. Try **I** over the old road and then over a building footprint. A material can still be present beneath the soil after it stops obstructing the walk.

## One street through time

[See the current forest and storm captures](FIELD.md). The comparisons here record earlier model revisions. The run table below records the model before the version 6 changes to drainage and corrosion.

| Year 100 | Year 300 |
| --- | --- |
| ![First century, the car and tram still stand](images/decay/tideway-100.png) | ![The same track bed after three centuries](images/decay/tideway-300.png) |

| Year 1,000 in the previous model | Year 1,000 with continued material loss |
| --- | --- |
| ![Tram and car still standing in the previous build](images/decay/previous-1000.png) | ![Woodland grows over the former street and tramway](images/decay/tideway-1000.png) |

These are unedited native window captures from Linux with Mesa llvmpipe, Balanced quality, camera 1 and seed 1979. The previous model is [9c7c383](https://github.com/cole-dexter/world-after-us/commit/9c7c383b1eacdbbf9c072fa02589479538c097fa). To visit this camera at the same date in your local build, run the following command. New simulations use different drainage, weather exposure and succession rules.

```sh
target/release/world-after-us --windowed --size 1280x720 --medium --year 1000 --view 1 --capture tideway-1000.png
```

## What the numbers mean

The [monthly model](../district/src/decay.rs) uses the same five-day weather and water history as [plant succession](../district/src/ecology.rs) and [structural failures](../district/src/structure.rs). Materials don't switch off at a given anniversary. Two cars of the same age can be in different states.

| Observation | Process | Assumptions |
| --- | --- | --- |
| Paint fails before a frame collapses | The existing metal finish index progressively exposes steel. Salt, local moisture, rain, ponding and litter set the exposure increment each month. | The reference is a single exposed face of carbon steel. A vehicle is a mixture of materials. |
| A shell buckles while heavier fittings survive | [Vehicle geometry](../src/world/streets/fixtures.rs) compares section loss with separate allowances for the body and chassis. A car uses 1.23 and 3.35 mm. A tram uses 1.96 and 5.16 mm. | These are effective failure thresholds with local variation. They include the effects of joints and the supporting frame. They are not measured panel thicknesses. |
| Old paint, rails and asphalt disappear at different rates | Cracks connect above a damage index of 0.25. Wet thaws, ponding, roots and course type loosen the remaining intact fraction. [Paving](../src/world/streets/paving.rs) exposes irregular stone islands, fines and leaf cover. | Breakup is the fraction that has lost continuity. Crumbled aggregate still exists. Drifting fines and humified litter build cover, while rain removes some from exposed, poorly vegetated spots. |
| The old road admits trees | Breakup moves infiltration toward the open-soil limit, constrained by available water and soil storage. The effective rooting depth gains up to 310 mm from the opened base plus the modeled loose cover. | The pavement foundation and its original elevation remain. Cover represents an effective depth within and over fragments. The model does not transport a conserved mass of sediment or solve terrain elevation. |
| A recently fallen bay stands out from older rubble | Each bay starts its own clock on losing its last floor. Wet freezing, dampness, roots and a seeded mortar susceptibility control loss of cohesion. Burial combines cover and up to 95 mm of settled fines. Earlier [fragments](../src/world/debris.rs) use time since their individual impacts. | Failure records retain their original geometry for replay. Walkers collide with the exposed core of large fragments. Small pieces, buried foundations and traces of glass can remain. |
| The far shore ages with the district | The bridge, docks and distant buildings use nearby steel loss and the district's loss of floors and masonry as exposure proxies. | The off-grid skyline has no separate structural solver. |

### The reference steel curve

At a reference exposure of `t` years the accumulated loss is `0.07755 × sqrt(t)` mm in version 6 and `0.075 × sqrt(t)` mm in earlier snapshots for the first 20 equivalent years. Beyond 20 years the model uses the tangent, about 0.00867 mm per additional equivalent year in version 6. The update integrates in depth space, including partial months crossing the transition. A sheltered site can take many calendar years to accumulate one reference year.

A [review of atmospheric corrosion models](https://doi.org/10.3390/ma10040422) describes power-law and power-linear fits, including differing choices for when rates stabilize. The [version 6 reference scale](CALIBRATION.md) uses two field measurements. The square-root exponent, transition and exposure weights remain scenario choices. Chloride deposition, atmospheric pollutants, paint systems, detailed pitting and burial chemistry are unknown. Extrapolating the curve to a millennium is highly uncertain.

### Evidence and limits

* The [FHWA study of environment and pavement performance](https://www.fhwa.dot.gov/publications/research/infrastructure/pavements/ltpp/16078/index.cfm) supports including climate-related deterioration. Traffic, maintenance and drainage vary greatly across real roads. Bellwater has no traffic or repair after abandonment.
* [Heyne's field study of abandoned paved roads](https://doi.org/10.25669/951r-fqe3) found soil and vegetation recovery alongside residual pavement in Puerto Rico. That tropical study motivates separating plant recovery from material removal. Its dates cannot be transferred to this fictional, seasonally freezing port.
* These relationships guide the mechanisms. No observations calibrate the specific district, collapse dates or thousand-year rates. The [climate scenarios](CLIMATE.md) include tidal changes and alternative sea level and temperature baselines. The model omits long-term climate trends, fire, excavation and major ground movements. It cannot predict the safety or lifespan of a real structure.

## Reproduce the default run

```sh
cargo run --release --locked -p district --example decay -- 1979
cargo test --release --locked --workspace
```

The road columns average the equal-area asphalt and tramway samples. Steel loss is a reference depth at those samples. The masonry column averages only bays that have already lost their final floors. The model uses 360-day years.

| Year | Road breakup | Loose cover | Steel loss | Standing bay floors | Collapsed bays | Masonry disintegration |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 0 | 0% | 0 mm | 0 mm | 1,268 | 0 | — |
| 100 | 28.73% | 5.9 mm | 0.91 mm | 919 | 37 | 8.81% |
| 300 | 83.74% | 54.2 mm | 2.64 mm | 76 | 237 | 68.31% |
| 500 | 95.88% | 112.9 mm | 4.35 mm | 6 | 259 | 91.99% |
| 1,000 | 99.79% | 209.0 mm | 8.58 mm | 0 | 264 | 99.83% |

These are reproducible outputs for one seed. The decimal places help detect changes between revisions. They convey no corresponding real-world precision.
