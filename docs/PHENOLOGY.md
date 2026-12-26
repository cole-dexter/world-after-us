# When does the canopy turn?

Return to the opening street on the default seed. Look for the first yellow on birch, then watch what happens to maple while oak still carries most of its leaves. In January the pine retains its needles. The next spring, willow opens before oak.

Use a [local build](BUILD.md) to visit the same camera on four dates. Close the window between commands.

```sh
app=target/release/world-after-us
"$app" --seed 1979 --view 1 --days 145 --paused
"$app" --seed 1979 --view 1 --days 155 --paused
"$app" --seed 1979 --view 1 --days 239 --hours 21 --paused
"$app" --seed 1979 --view 1 --days 324 --paused
```

## One year in Bellwater

The table shows the percentage of a fully developed crown still carrying leaves, rounded to the nearest percentage point. Each day number counts from the opening on 23 May at 16:24 in the 360-day calendar. These are [model outputs](../district/src/phenology.rs) for each tree group. The number of trees, size of each crown and amount of foliage visible from the street also depend on [competition and mortality](LIVING.md).

| Elapsed days | Local date | Oak | Maple | Pine | Birch | Willow |
| ---: | --- | ---: | ---: | ---: | ---: | ---: |
| 0 | 23 May | 100 | 100 | 100 | 100 | 100 |
| 145 | 18 October | 100 | 90 | 100 | 70 | 100 |
| 155 | 28 October | 86 | 38 | 100 | 15 | 85 |
| 170 | 13 November | 8 | 0 | 100 | 0 | 6 |
| 239 | 22 January | 0 | 0 | 100 | 0 | 0 |
| 324 | 17 April | 0 | 27 | 100 | 55 | 83 |

A tree can turn colour before losing many leaves. On 18 October the maple colour fraction is already 1.0 and its recent fall fraction is 0.10. Ten days later about 62% of a full maple crown has fallen in the preceding 24 days.

## How weather sets the timing

Phenology describes when seasonal changes occur. On each request the model reconstructs a growing season from 11 February, the assumed dormant point. It can use seeded weather from before the opening afternoon. Even a jump to year 1,000 needs at most one model year of weather for this calculation. A rewind follows the same arithmetic. There is no extra save field.

* Day length comes from the [solar path](../district/src/solar.rs) at 44° N. Temperature and wind come from the [selected climate](CLIMATE.md). The calculation samples three-hour intervals at their midpoint and includes the elapsed part of the final interval.
* Until the summer solstice, each interval contributes the temperature above 5°C multiplied by its duration in days. A daylight factor rises smoothly from zero at 10.5 daylight hours to one at 12.5 hours. Willow starts opening after 47 weighted degree-days, birch after 70, maple after 92 and oak after 155. Leaf expansion takes another 114 degree-days. Tender spring growth has its own short-lived colour weight.
* After the solstice, shorter days trigger colour change. The critical day lengths range from 13.03 hours for birch to 12.28 hours for willow. Cooler temperatures accelerate ageing, and freezing adds a further contribution. Once foliage is ageing, wind above 5 m/s can increase the rate of detachment. Recent fall compares cumulative loss with loss 24 days earlier.
* Pine stays evergreen and gets a smaller spring flush. The model treats each group as one typical crown. The visual fall fraction leaves the separate ecosystem litter inventory unchanged. It cannot double the material entering the soil.

## Check the temperature response

```sh
cargo run --release --locked -p district --example seasons
cargo test --release --locked -p district --lib phenology
```

The [example](../district/examples/seasons.rs) samples each day at 16:24 to find the first spring day at or above half leaf cover after the first winter. Both Portland scenarios use seed 1979 and the same storm history.

| Group | Portland day | Portland +3°C day | Days earlier |
| --- | ---: | ---: | ---: |
| Oak | 357 | 345 | 12 |
| Maple | 351 | 334 | 17 |
| Birch | 347 | 330 | 17 |
| Willow | 344 | 328 | 16 |

This is one sensitivity check. The thresholds are illustrative. Weather normals constrain the climate inputs, but no observations of bud break or leaf drop calibrate the four responses. The model omits chilling requirements, local heat islands, insect defoliation and species-specific drought stress. These dates cannot predict a real forest's response to warming.
