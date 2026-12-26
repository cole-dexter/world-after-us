# Weather experiments beside the Atlantic

Open the new district panel with **N**. Cycle the climate with **C**, type **1979** and press **Enter**. This starts over, so save your current world first. Each point keeps its climate. **Home** returns to the start of the same experiment and **F9** restores the saved one.

| Scenario | Startup option | What changes |
| --- | --- | --- |
| Bellwater | `--climate bellwater` | Original stylized weather generator, now feeding the storm and succession models |
| Portland normals | `--climate portland` | Daily weather drawn from monthly temperature, wet-day frequency and precipitation constraints |
| Portland +3°C | `--climate warm` | Same Portland storms, wind, cloud cover and sunlight with a constant 3°C air temperature perturbation |
| High water +0.8 m | `--climate highwater` | Portland weather, higher tidal datum, reduced gravity drainage at the eastern gates when submerged |
| Portland 1991–2020 | `--climate historical` | [Recorded weather](CALIBRATION.md) from Portland Jetport, mapped to the 360-day calendar. The thirty-year record repeats while the district continues to age. |

These choices are controlled experiments. They keep the urban plan and random seed fixed. They describe alternative conditions throughout the run. They do not predict how the climate will change over the coming millennium.

## Check the inputs

The solar latitude is 44° N. The reference station at 43.65° N is [NOAA NCEI Portland International Jetport, Maine, USW00014764](https://www.ncei.noaa.gov/data/normals-monthly/1991-2020/access/USW00014764.csv). The [1991–2020 U.S. Climate Normals](https://www.ncei.noaa.gov/products/land-based-station/us-climate-normals) provide long-term summaries. The project uses U.S. federal weather data. No map or building comes from the station. The five monthly values are [included in the model](../district/src/climate/normals.rs). Optionally check them against the source, then run the local comparison.

```sh
curl -fLO https://www.ncei.noaa.gov/data/normals-monthly/1991-2020/access/USW00014764.csv
python3 scripts/check_normals.py USW00014764.csv
cargo run --locked --release -p district --example normals
```

For each calendar month, the generator uses the mean °F converted to °C, total precipitation converted from inches to millimetres, and the count of days with at least 0.01 inch (0.254 mm). Wet-day probability divides the count by 30, because the simulation uses equal-length months. Fronts last four days. A probability transform keeps this correlation while giving the requested marginal wet-day probability. Depth above 0.254 mm is a skewed random variable scaled to the expected amount per wet day. The seasonal slope is centred within the month. The timing of each storm, daily temperature range, wind and cloud relationships are assumptions.

## What happened in the local check

The [comparison](../district/examples/normals.rs) samples weather every 15 minutes through 100 complete model years at seed 1979. The average of the twelve monthly temperatures gives equal weight to each month. The water column includes snowfall as liquid equivalent. An intraday sample may miss the exact minimum temperature or an edge of a shower.

| Annual statistic | NOAA | Bellwater | Portland | Portland +3°C |
| --- | ---: | ---: | ---: | ---: |
| Mean temperature, °C | 8.61 | 11.50 | 8.60 | 11.60 |
| Precipitation, mm | 1,222.2 | 959.4 | 1,237.2 | 1,237.2 |
| Wet days | 131.4 | 123.6 | 131.8 | 131.8 |
| Days with at least 25.4 mm | 11.9 | 0.0 | 13.4 | 13.4 |
| Days with low at or below 0°C | 143.9 | 93.3 | 134.3 | 103.0 |

The first three rows measure agreement with inputs used to fit Portland. Monthly mean absolute differences there were 0.11°C, 4.28 mm and 0.20 wet days. **The last two rows were withheld from the generator.** Heavy precipitation occurs about 1.5 days too often per year and freezing lows about 9.6 days too seldom. Those differences matter for drainage and frost damage. A day with a freezing low does not imply a wet freeze–thaw cycle inside masonry.

[Five-seed comparison](ENSEMBLE.md) · [Tides and storm budgets](HYDROLOGY.md) · [Material and ecological assumptions](LIVING.md)

The temperature experiment also changes the balance of snow and rain, evaporation, thaw frequency, soil moisture and subsequent vegetation. It cannot isolate which mechanism dominated an individual collapse. The same-site comparisons do not establish the lifetime of steel, the safety of a building, a species distribution or a flood return period. Agreement at the weather station gives no independent validation of those outcomes.
