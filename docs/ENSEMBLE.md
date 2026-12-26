# How much does the first century depend on climate?

The [local ensemble](../district/examples/ensemble.rs) runs the complete district simulation for 100 years in each of three climates. It repeats that comparison with five fixed seeds. Each comparison starts with the same buildings, street layout, species, material variation and random samples within a seed. The seed also changes the map and synthetic weather, so the range between seeds includes several sources of variation.

* **Bellwater** uses the original fictional seasonal cycle and storm distribution.
* **Portland** uses temperature, precipitation and wet-day normals from Portland, Maine, as inputs to a synthetic weather generator. The district stays fictional.
* **Warm** adds 3 °C to Portland's air temperature throughout the run. The two scenarios share the same total precipitation, storm timing, cloud and wind for each seed. Snow, melt, drying and their effects on biology and materials can diverge.

[Climate inputs and transforms](../district/src/climate/normals.rs) · [Structural and ecological assumptions](LIVING.md) · [Storm routing](HYDROLOGY.md)

## Results across five seeds

By year 100 the warmer scenario had less road breakup and more standing floors than Portland under **every seed tested**. Mean differences were 4.86 percentage points less breakup and 4.72 percentage points more of the original floors still standing. This is a useful test of the model's sensitivity to temperature. Multiple processes respond at once, including snow, wet freezing, evaporation and growing conditions. This comparison cannot separate their contributions.

The warmer run also had fewer occupied tree sites for every seed. Its total canopy fraction rose for some seeds and fell for others. A count of occupied sites alone misses differences in crown size.

Each entry gives the arithmetic mean across seeds followed by **[minimum, maximum]**. Seeds were 1979, 1, 44, 704 and 18446744073709551615, the largest unsigned 64-bit seed. The sample includes the default and boundary cases. Five fixed seeds are too few to estimate a population distribution. These ranges describe only the runs shown here.

| Measure | Bellwater | Portland | Warm |
| --- | ---: | ---: | ---: |
| Pooled mm | 9.110 [8.983, 9.218] | 8.646 [8.531, 8.735] | 8.581 [8.449, 8.692] |
| Breakup % | 28.546 [28.232, 28.950] | 28.856 [28.743, 28.959] | 24.000 [23.739, 24.207] |
| Steel mm | 0.906 [0.900, 0.910] | 0.934 [0.929, 0.937] | 0.894 [0.891, 0.898] |
| Floors left % | 73.623 [69.409, 78.271] | 70.215 [64.058, 75.487] | 74.939 [68.211, 80.296] |
| Tree sites | 890.0 [853.0, 953.0] | 878.2 [840.0, 931.0] | 845.8 [800.0, 887.0] |
| Canopy % | 8.404 [7.863, 9.037] | 7.931 [7.470, 8.435] | 7.979 [7.395, 8.562] |

## Paired differences

For each column, subtract the second scenario from the first **within each seed**, then summarize the five differences. The abbreviation **pp** means percentage points. Each seed has equal weight, even when the original number of floors differs. Rounding happens after subtraction.

| Measure | Portland minus Bellwater | Warm minus Portland | Warm minus Bellwater |
| --- | ---: | ---: | ---: |
| Pooled mm | -0.464 [-0.517, -0.431] | -0.065 [-0.125, -0.032] | -0.529 [-0.592, -0.473] |
| Breakup pp | 0.311 [-0.007, 0.589] | -4.856 [-5.082, -4.717] | -4.546 [-4.743, -4.274] |
| Steel mm | 0.028 [0.025, 0.030] | -0.039 [-0.040, -0.038] | -0.012 [-0.016, -0.009] |
| Floors left pp | -3.407 [-5.351, -2.029] | 4.724 [4.101, 5.927] | 1.317 [-1.198, 2.192] |
| Tree sites | -11.8 [-22.0, 4.0] | -32.4 [-44.0, -9.0] | -44.2 [-66.0, -28.0] |
| Canopy pp | -0.473 [-0.602, -0.282] | 0.048 [-0.075, 0.127] | -0.425 [-0.580, -0.311] |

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
| 1979 | Bellwater | 9.115 | 28.735 | 0.909 | 72.476 | 895.000 | 8.586 |
| 1979 | Portland | 8.648 | 28.959 | 0.934 | 70.268 | 876.000 | 8.168 |
| 1979 | Warm | 8.523 | 24.063 | 0.894 | 74.369 | 867.000 | 8.275 |
| 1 | Bellwater | 9.166 | 28.511 | 0.907 | 69.409 | 890.000 | 8.560 |
| 1 | Portland | 8.735 | 28.817 | 0.937 | 64.058 | 894.000 | 8.003 |
| 1 | Warm | 8.692 | 23.966 | 0.897 | 68.211 | 862.000 | 8.123 |
| 44 | Bellwater | 9.068 | 28.232 | 0.900 | 78.271 | 859.000 | 7.974 |
| 44 | Portland | 8.615 | 28.822 | 0.929 | 75.078 | 840.000 | 7.470 |
| 44 | Warm | 8.571 | 23.739 | 0.891 | 80.296 | 800.000 | 7.395 |
| 704 | Bellwater | 8.983 | 28.300 | 0.904 | 70.441 | 853.000 | 7.863 |
| 704 | Portland | 8.531 | 28.743 | 0.933 | 66.185 | 850.000 | 7.581 |
| 704 | Warm | 8.449 | 24.026 | 0.893 | 72.112 | 813.000 | 7.543 |
| 18446744073709551615 | Bellwater | 9.218 | 28.950 | 0.910 | 77.516 | 953.000 | 9.037 |
| 18446744073709551615 | Portland | 8.701 | 28.943 | 0.935 | 75.487 | 931.000 | 8.435 |
| 18446744073709551615 | Warm | 8.669 | 24.207 | 0.898 | 79.708 | 887.000 | 8.562 |

</details>
