# How much does the first century depend on climate?

The [local ensemble](../district/examples/ensemble.rs) runs the complete district simulation for 100 years in each of three climates. It repeats that comparison with five fixed seeds. Each comparison starts with the same buildings, street layout, species, material variation and random samples within a seed. The seed also changes the map and synthetic weather, so the range between seeds includes several sources of variation.

* **Bellwater** uses the original fictional seasonal cycle and storm distribution.
* **Portland** uses temperature, precipitation and wet-day normals from Portland, Maine, as inputs to a synthetic weather generator. The district stays fictional.
* **Warm** adds 3 °C to Portland's air temperature throughout the run. The two scenarios share the same total precipitation, storm timing, cloud and wind for each seed. Snow, melt, drying and their effects on biology and materials can diverge.

[Climate inputs and transforms](../district/src/climate/normals.rs) · [Structural and ecological assumptions](LIVING.md) · [Storm routing](HYDROLOGY.md)

## Results across five seeds

These 15 local runs use the [version 6 model](BENCHMARKS.md#watershed-preview), including branch storage, drain blockage and cellar wetting.

By year 100 the warmer scenario had less road breakup and more standing floors than Portland under **every seed tested**. Mean differences were 5.16 percentage points less breakup and 4.72 percentage points more of the original floors still standing. This is a useful test of the model's sensitivity to temperature. Multiple processes respond at once, including snow, wet freezing, evaporation and growing conditions. This comparison cannot separate their contributions.

The warmer run had fewer occupied tree sites in four of the five pairs. At the largest seed it had eight more. Its total canopy fraction rose for some seeds and fell for others. A count of occupied sites alone misses differences in crown size.

Each entry gives the arithmetic mean across seeds followed by **[minimum, maximum]**. Seeds were 1979, 1, 44, 704 and 18446744073709551615, the largest unsigned 64-bit seed. The sample includes the default and boundary cases. Five fixed seeds are too few to estimate a population distribution. These ranges describe only the runs shown here.

| Measure | Bellwater | Portland | Warm |
| --- | ---: | ---: | ---: |
| Pooled mm | 7.932 [7.773, 8.139] | 7.545 [7.409, 7.776] | 7.420 [7.270, 7.670] |
| Breakup % | 26.723 [26.316, 27.159] | 27.455 [27.366, 27.663] | 22.291 [21.950, 22.518] |
| Steel mm | 0.913 [0.905, 0.918] | 0.944 [0.939, 0.948] | 0.900 [0.894, 0.904] |
| Floors left % | 68.883 [65.735, 73.287] | 65.629 [60.463, 71.104] | 70.353 [64.617, 76.090] |
| Tree sites | 934.6 [891.0, 976.0] | 918.4 [889.0, 940.0] | 896.6 [852.0, 948.0] |
| Canopy % | 9.060 [8.388, 9.553] | 8.557 [8.119, 8.985] | 8.654 [8.089, 9.252] |

## Paired differences

For each column, subtract the second scenario from the first **within each seed**, then summarize the five differences. The abbreviation **pp** means percentage points. Each seed has equal weight, even when the original number of floors differs. Rounding happens after subtraction.

| Measure | Portland minus Bellwater | Warm minus Portland | Warm minus Bellwater |
| --- | ---: | ---: | ---: |
| Pooled mm | -0.388 [-0.468, -0.352] | -0.125 [-0.177, -0.081] | -0.512 [-0.568, -0.469] |
| Breakup pp | 0.732 [0.322, 1.050] | -5.164 [-5.417, -4.963] | -4.432 [-4.641, -4.175] |
| Steel mm | 0.032 [0.028, 0.034] | -0.045 [-0.046, -0.042] | -0.013 [-0.017, -0.011] |
| Floors left pp | -3.254 [-5.272, -1.867] | 4.724 [3.653, 6.620] | 1.470 [-1.118, 2.804] |
| Tree sites | -16.2 [-36.0, 6.0] | -21.8 [-39.0, 8.0] | -38.0 [-49.0, -28.0] |
| Canopy pp | -0.503 [-0.825, -0.181] | 0.096 [-0.099, 0.524] | -0.407 [-0.512, -0.280] |

Only the middle column isolates the change in temperature input. Comparisons with Bellwater also change the distribution of storms, precipitation and temperatures. A decrease in this experiment cannot establish that warmer weather will extend the life of real structures. The local model has a fixed shoreline, a 360-day year and assumed rates of corrosion, weathering and plant growth. The scenarios use repeating seasonal statistics with daily variability and no trend through the century.

## Reading the measurements

Each road mean uses all originally mapped asphalt and tramway sites, including those reclaimed by plants. Each site has equal weight. Pooled water is mean surface storage in millimetres across all 7,200 five-day boundaries. It includes dry samples. The five-day sampling can miss short flood peaks.

All other measures describe the end of year 100. Breakup is the fraction of the original wearing course that has lost continuity. Steel loss measures penetration of one reference face in millimetres. The floor measure divides standing bay storeys by the number present at abandonment for that seed. Tree sites count ground samples with a living tree cohort. Canopy averages the model's fractional tree cover across all 4,636 sites, including occupied buildings.

## Reproduction

From the repository root with the locked dependencies already cached, run the following local commands.

```sh
cargo build --release --locked --offline -p district --example ensemble
target/release/examples/ensemble
```

The executable processes 15 timelines in series. At each ten-year checkpoint it validates the snapshot, checks that all original floors are either standing or recorded as failures, and checks that each bay's coarse and fine mineral masses account for the lost floors to within 0.1 kg. These checks test internal consistency. They cannot establish the true lifespan of pavement or the rate of forest recovery in an abandoned city.


<details>
<summary>Individual results from the 15 local runs</summary>

| Seed | Climate | Pooled mm | Breakup % | Steel mm | Floors left % | Tree sites | Canopy % |
| ---: | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1979 | Bellwater | 7.906 | 27.005 | 0.916 | 66.009 | 964.000 | 9.475 |
| 1979 | Portland | 7.514 | 27.663 | 0.945 | 64.038 | 933.000 | 8.985 |
| 1979 | Warm | 7.338 | 22.382 | 0.899 | 68.218 | 920.000 | 8.998 |
| 1 | Bellwater | 8.139 | 26.628 | 0.914 | 65.735 | 941.000 | 9.283 |
| 1 | Portland | 7.776 | 27.371 | 0.948 | 60.463 | 933.000 | 8.747 |
| 1 | Warm | 7.670 | 22.270 | 0.903 | 64.617 | 905.000 | 8.821 |
| 44 | Bellwater | 7.778 | 26.316 | 0.905 | 73.287 | 901.000 | 8.601 |
| 44 | Portland | 7.426 | 27.366 | 0.939 | 69.470 | 889.000 | 8.119 |
| 44 | Warm | 7.306 | 21.950 | 0.894 | 76.090 | 852.000 | 8.089 |
| 704 | Bellwater | 7.773 | 26.509 | 0.910 | 66.413 | 891.000 | 8.388 |
| 704 | Portland | 7.409 | 27.393 | 0.944 | 63.070 | 897.000 | 8.208 |
| 704 | Warm | 7.270 | 22.334 | 0.898 | 68.085 | 858.000 | 8.109 |
| 18446744073709551615 | Bellwater | 8.066 | 27.159 | 0.918 | 72.971 | 976.000 | 9.553 |
| 18446744073709551615 | Portland | 7.598 | 27.481 | 0.946 | 71.104 | 940.000 | 8.728 |
| 18446744073709551615 | Warm | 7.517 | 22.518 | 0.904 | 74.756 | 948.000 | 9.252 |

</details>
