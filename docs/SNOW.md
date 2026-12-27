# A late snow along the tracks

Open **F3** and visit **15** and **16**. The tram, shopfronts and street stay in frame as the snow settles and melts. On foot, press **I** and point at an open patch of snow. The first number is the estimated thickness. The second is the depth of water held in that snow. A metre of fresh snow and a metre of wet old snow release different amounts of water.

The [Portland hourly](STATIONS.md) district uses the weather of **27 and 31 March 1993**. Both visits line up at 10:00 local standard time on the **harbour** clock. The weather and sun use 30 representative days per month. Their clocks show 13:32:55 and 10:27:06 on these visits. The date on a title card does not recover the exact minute of an airport observation. The depth measurements below are a separate comparison at model noon.

## What the station can tell us

The [Portland Jetport snow record](https://www.ncei.noaa.gov/data/global-historical-climatology-network-daily/access/USW00014764.csv) supplies a check on a variable the solver never reads. We used weather reports and snow measurements **through June 2010** to choose the model. We evaluated the committed rules on the remaining reports through December 2020. This is a retrospective test with observed weather inputs at one station. It cannot predict future Portland snow or certify the entire model over 1,000 years.

| Test on later observations | Earlier calculation | Current hourly calculation |
| --- | ---: | ---: |
| Rain or snow, Brier score, 5,713 reports | 0.0872 | 0.0556 |
| Within 3 °C of freezing, Brier score, 1,917 reports | 0.2542 | 0.1611 |
| Depth, mean absolute error over 2,473 dates | 31.68 mm | 23.15 mm |
| Depth, root mean square error | 66.47 mm | 47.81 mm |
| Depth, mean model minus station | −30.58 mm | −9.48 mm |
| At least 25 mm, correctly detected days out of 857 | 557 | 697 |
| At least 25 mm, false alarms | 7 | 20 |
| Critical success index, hits / (hits + misses + false alarms) | 0.645 | 0.795 |

Lower Brier scores mean the estimated probability was closer to the observed 0 or 1 label. Near freezing, classification accuracy at a probability threshold of 0.5 moved from 72.9% to 74.3%. The probabilities improved more than the binary choice.

The comparison uses the mean of soil sites with very little tree or shrub cover in the cell (tree below 0.025, shrub below 0.12). Neighbours can still shade these sites. The district mean, including roofs and tree-covered streets, had a depth RMSE of 48.96 mm on the same dates. An airport gauge and a planted urban courtyard have different exposure and surface temperatures.

In the [winter results](evidence/winters.csv), the revised depth RMSE is lower in **nine of the ten complete evaluation winters**. It is 3.63 mm worse in the winter ending in 2018. Dropping one whole winter at a time gives a reduction of 14.18 to 21.82 mm across the other nine. This range shows sensitivity to particular winters. It is not a confidence interval. The full-period figures above include October–December 2020. Snow-free days count, and the model still misses 160 days with at least 25 mm of measured cover.

## How rain becomes snow

1. The station preparation retains at most one regular report close to each hour. For fitting we use only unambiguous rain or snow labels with measured air temperature between −12 and +12 °C and relative humidity from 20% to 100%. The fit excludes mixed or freezing precipitation and blowing snow. The code in [phase_curve.py](../scripts/phase_curve.py) fits a logistic curve to 9,167 early reports. The [physical motivation](https://pmc.ncbi.nlm.nih.gov/articles/PMC5861046/) is that dry air permits evaporative cooling of falling precipitation.
2. The log odds of snow are `−0.20695 − 1.62931 × T + 9.06576 × (1 − RH)` for Celsius temperature and humidity as a fraction. The runtime uses the expected probability as a share of the hourly water input. It treats odds beyond ±4.6 on the log scale as a pure phase and caps the transition at −6 and +8 °C. Mixed-event water shares are an approximation. A missing or out-of-range humidity falls back to the original linear transition from −1 to +1 °C. Daily climates retain their original rule.
3. Positive temperature integrates to a melt dose. The hourly coast uses **0.8 times** the previous four light-dependent melt rates, or 1.4, 1.8, 2.2 and 2.6 mm of water per positive degree-day. Canopy and ground receive the same timing. Earlier heat cannot melt later snowfall. This is a temperature-index approximation without a surface energy balance.
4. The [bulk layer](../district/src/water/settlement.rs) applies the temperature and wind terms for new snow, destructive metamorphism and overburden in the [CLM5 technical note](https://escomp.github.io/CTSM/release-clm5.0/tech_note/Snow_Hydrology/CLM50_Tech_Note_Snow_Hydrology.html), equations 2.8.8–10 and 2.8.33–37. We approximate layer temperature by mid-event air temperature capped at freezing, use dry viscosity and half the pack weight, and update density at most six hours apart within each wet or dry pulse. Old and new thicknesses add. Fresh snow and branch shedding get half a pulse of residence. Seasonal density stays in 50–550 kg/m³. We omit multiple layers, refreezing, snow transport by wind and liquid retention. The layer changes depth without modifying water mass.
5. The simulation persists both the water equivalent and hourly bulk density. For display, snow surfaces interpolate every 40 cm, with small variations for rails, curb edges, drifts and slush. Individual caps on vehicles and roofs are illustrative. Street rise and walking height are capped at 65 cm. The field export gives uncapped depth, in millimetres, and the estimated density where available. Other climates preserve the earlier three-to-one conversion.

## Calibration and measurement limits

We screened [GHCN-D](https://www.ncei.noaa.gov/pub/data/ghcn/daily/readme.txt) for missing entries and any quality flag. SNWD is depth in mm, with traces counted as zero. WESD is water equivalent in tenths of a millimetre. The usable positive water-equivalent record paired with positive depth is much shorter, **250 dates** in 1991–96. Later records include zeros even on some dates with deep snow. We excluded zero WESD from that comparison. Selection on positive values can bias the result, and there is no independent later test of the water inventory here.

We tried a constant melt multiplier and a small set of seasonal variations. For annual mean `a`, amplitude `b` and model day `d` starting at zero in January, the multiplier was `a + b × sin(2π × (d − 80) / 360)`. The table ranks the models by error in the early **water equivalent** record. A depth conversion cannot improve this metric.

| Phase | a | b | Water RMSE (mm) |
| --- | ---: | ---: | ---: |
| Humidity | 0.80 | 0.00 | 21.72 |
| Humidity | 1.00 | 0.00 | 23.16 |
| Humidity | 1.00 | 0.30 | 23.25 |
| Humidity | 0.80 | 0.25 | 24.06 |
| Humidity | 1.15 | 0.50 | 24.61 |
| Humidity | 1.00 | 0.50 | 24.67 |
| Temperature only | 1.00 | 0.00 | 25.33 |
| Humidity | 1.25 | 0.30 | 26.28 |

We kept the simplest winning multiplier. For depth, we also checked constant and calendar-based density conversions on the early data. The physical layer allows two storms on the same calendar day to settle differently. It gave an early depth RMSE of 70.20 mm over 4,391 dates, compared with 83.21 mm originally. A constant density fitted specifically to the revised water balance gave 69.56 mm on those early dates. All choices preceded scoring the later data.

Model noons start on 25 May 1991 and stop on 31 December 2020. The nearest representative station date maps each noon into a real month. Where two noons use the same date, we average their estimates before scoring. Dates skipped in the shorter model month are omitted. We score October through May. The first and last winters in the CSV are partial. Depth measurements may be taken at different times of day. Weather, temperature and total precipitation from this station are inputs, whereas depth, water equivalent and the precipitation code are comparison variables only.

## Reproduce locally

Use the [station input instructions](STATIONS.md) to populate `../station`. The executable requires no downloads. For the historical comparison, use a clone containing the review branch history. The earlier solver and the measurement tool are together at [5e46895](https://github.com/cole-dexter/world-after-us/commit/5e46895e1f374bfa668797fcf66ab3776bcb857e).

```sh
mkdir ../old-snow
git archive 5e46895e1f374bfa668797fcf66ab3776bcb857e | tar -x -C ../old-snow
(cd ../old-snow && cargo run --locked --release -p district --example snowline) > ../prior.csv
cargo run --locked --release -p district --example snowline > ../noons.csv
curl -fL https://www.ncei.noaa.gov/data/global-historical-climatology-network-daily/access/USW00014764.csv -o ../station/USW00014764.csv
python3 scripts/phase_curve.py ../station --evaluate
python3 scripts/snow_depth.py ../station/USW00014764.csv ../noons.csv --previous ../prior.csv --evaluate --csv ../winters.csv
```

The curve fit needs NumPy. The depth comparison uses the Python standard library. Omit `--previous` to use just the current tree. The depth script checks a digest of the six relevant station columns for 1991–2020. Later additions to this rolling file do not affect the comparison. The full NOAA file used here had SHA-256 `1d16302ea7bc610dc623bca530cdea18e90c6ddd6d388ac37085b682cb4a86dc`. The original comparison used Linux x64. Small floating-point differences across targets are possible.
