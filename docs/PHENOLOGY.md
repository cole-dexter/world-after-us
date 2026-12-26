# When does the canopy turn?

Return to the opening street on the default seed. Look for the first yellow on birch, then watch what happens to maple while oak still carries most of its leaves. In January the pine retains its needles. The next spring, willow opens before oak.

## Four noons on Tideway

In the [development build](BUILD.md), open the district with the default seed **1979**. From the first afternoon, press **R** once per visit or use the season buttons on the time page. **Shift R** returns to the preceding noon. The clock pauses at every stop. The camera stays in place while time advances in the same district. These stops recur every 90 days in the 360-day model year. Stepping past the first or last visit takes you to the corresponding end of the timeline.

| July 18 · rainwater on the tracks | October 18 · maple turning red beside the bakery |
| --- | --- |
| [![July, wet tracks and green trees](images/seasons/summer.png)](images/seasons/summer.png) | [![October, different colours on either side of the tram](images/seasons/autumn.png)](images/seasons/autumn.png) |
| **January 18 · open sky between the branches** | **April 18 · new leaves alongside bare crowns** |
| [![January, snow between the rails](images/seasons/winter.png)](images/seasons/winter.png) | [![April, some trees have leaves and others are still bare](images/seasons/spring.png)](images/seasons/spring.png) |

The four frames come from the Linux application at [8b2ca2e](https://github.com/cole-dexter/world-after-us/commit/8b2ca2e2eaf96d49bacf7203952dba7d4deb1fe9), on Balanced at 1280 × 720 with Mesa software Vulkan. Select a picture to open the original. [Reproduce the captures](BUILD.md#still-images-and-film).

## A walk in late October

![The cinema, its benches and a copper canopy in afternoon light](images/seasons/cinema.png)

Stand by the Oriel and look across the pavement. The first colour change comes before the bulk of leaf fall. Watch the leaves drift downwind as they fall. During playback, press **Space** to freeze them. Press **I** and look at the ground by a tree to read its species, age and leaf cover. The covered fraction refers to the crown at full leaf, so a tree can look thinner even with the same trunk size.

![The ochre car with a small drift of leaves in the gutter by the hydrant](images/seasons/car.png)

The two afternoon studies above use the earlier [cd3c409 build](https://github.com/cole-dexter/world-after-us/commit/cd3c409a3fa745a696abc4d159964a3e03ed01b7) on the same preset and seed. Ground leaves and reflections now sample the beginning of each five-day mesh interval to make their placement repeatable after reloading. Leaf coverage on branches continues to follow the current time. [How the meshes and shadows work](ARCHITECTURE.md#leaves-twigs-and-litter).

For a closer look at the timing, start on the tracks at four points between October and April. Close the window between commands.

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

## Thirty paired springs

Repeat the experiment over 30 consecutive simulated springs. In [the 120 paired observations](paired-springs.csv), each pair uses the same year and weather sequence with the air temperature raised by 3°C in the second run. The sampling time is 16:24 local model time each day from 11 February to 22 July. The first day at half cover is counted from the preceding May anniversary. Each comparison is the difference between two whole-day samples.

| Group | Mean days earlier | Median | Range |
| --- | ---: | ---: | ---: |
| Oak | 14.2 | 14 | 10–22 |
| Maple | 14.6 | 14.5 | 8–23 |
| Birch | 14.5 | 14 | 8–21 |
| Willow | 13.7 | 14 | 7–22 |

```sh
cargo run --release --locked -p district --example seasons -- --paired > springs.csv
```

These are weather-driven sensitivity checks using one seed. The ranges describe variation between simulated years. They carry no statistical confidence level for real trees. The thresholds are illustrative. Weather normals constrain the climate inputs, but no observations of bud break or leaf drop calibrate the four responses. The model omits chilling requirements, local heat islands, insect defoliation and species-specific drought stress. These dates cannot predict a real forest's response to warming.

## What to test next

1. **How much water reaches the pavement?** Repeat the same shower with full and bare deciduous crowns and an evergreen control. The current [storm model](../district/src/water/storm.rs) uses tree size for shade and water uptake. A useful next experiment would add temporary storage on branches and leaves, dripping and evaporation. Compare pavement wetting time, runoff volume and snowmelt under each canopy. Reconcile rainfall with storage, evaporation and outflow.
2. **Can a storm clear a grate?** Existing [blockage](../district/src/ecology.rs) increases with litter and roots. The visible leaves follow that state. To let them change it, distribute the existing annual litter input across the actual shedding season, then track its mass through kerbs, drains, decay and export. Compare identical storms with one partially obstructed inlet. Measure peak water depth and time to drain.
3. **How far off are the dates?** Use observed temperature, bud break and leaf fall at a site with comparable species. Fit only on part of the record and report median error in days on years withheld from fitting. Convert the calendar consistently before comparing. Repeat the paired experiment with chilling requirements to check whether a warmer winter can delay spring growth.

The first two proposals would change persistent history. They need a versioned model and checks that existing saves still replay their original trajectories.
