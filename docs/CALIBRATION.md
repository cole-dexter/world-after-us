# What the field records can tell us

Choose **Portland 1991–2020** in the new district panel, or run `world-after-us --climate historical`. Bellwater opens on 23 May in the first model year. A 30-year sequence of observed weather drives the same runoff, canopy, soil and decay models used in free exploration. The sequence repeats. A tree growing under its second cycle inherits the soil, competition and structural debris left by the first.

Only a few quantities have field anchors. The simulated streets, drain layout, flood depths, failure dates and thousand-year outcomes have no corresponding observed district. Use them to explore cause and effect.

![The new district panel with Portland 1991-2020 and seed 1979](images/watershed/climate.png)

The Linux desktop check selected this option on Low at 800 × 450 from the [packaged build](BENCHMARKS.md). **F9** restores a previously saved district and its original climate.

## Weather at Portland Jetport, Maine

The [NOAA GHCN-Daily station file for USW00014764](https://www.ncei.noaa.gov/data/global-historical-climatology-network-daily/access/USW00014764.csv) supplies 10,958 calendar days from 1991 through 2020. The import checks quality flags, converts the calendar and embeds an 86,400-byte table. The game works offline.

* Temperature minima and maxima and average wind use the nearest source day at each model day's midpoint. Four missing wind measurements carry forward the last available value. The model anchors the reported low at 03:00 and high at 15:00. A continuous transition across midnight can carry the previous day’s weather outside that range for a few hours. The timing of extremes is assumed.
* Daily precipitation is water equivalent. Each measured day contributes its entire amount to the nearest model day within that month. Two days can combine in long months and February can gain dry days. This preserves monthly totals while changing some event durations and intensities. The seed selects timing within a day and cloud detail. The daily scenarios use a temperature rule to partition rain and snow. [Portland hourly](SNOW.md) also uses humidity.
* In a local run at seed 1979 the hourly solver received **36,666.60 mm** across 30 years, matching the sum of daily source amounts. The model passed annual state checks. A saved year 29 restored through JSON and advanced to year 30 reproduced the entire final snapshot exactly. This checks the import, clock and persistence. The weather station supplies no observations of Bellwater's drainage.

## Seasonal timing at Harvard Forest, Massachusetts

Two open records at the same research forest let us test a different question. Given the weather that actually occurred, how well does the canopy model recover the observed season?

* O'Keefe and VanScoy, [HF003 v37, Phenology of Woody Species at Harvard Forest since 1990](https://doi.org/10.6073/pasta/bc5d2c15df4fa81aeadcd59ed7580c91). Tables 06 and 08 supply spring and autumn species means for red oak, red maple and yellow birch.
* Boose and VanScoy, [HF001 v35, Fisher Meteorological Station at Harvard Forest since 2001](https://doi.org/10.6073/pasta/00eae8d70316abe9b27a18760093d3fb). Table 06 supplies daily temperatures and wind. We retain archive temperature estimates and carry forward the last usable wind measurement across missing or questionable values. Both datasets are [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/).

The [fit](../district/src/phenology_fit.rs) uses the production three-hour seasonal accumulator, the district's 44° N solar approximation and a 360-day calendar. The day containing the midpoint of each observed date in its calendar month becomes the comparison date. For each species we take median accumulated heat, pigment ageing and leaf-loss exposure on the observed dates over **2002–2013**. Rounded medians set the three half-response thresholds. Other parameters, including the daylight gate, remain assumptions.

We withheld **2014–2023**. Each entry is mean absolute error in model days over those ten seasons, comparing the old timing rules to the fitted ones under identical recorded weather.

| Representative species | Bud break | Half coloured | Half fallen |
| --- | ---: | ---: | ---: |
| Red oak | 4.0 → 3.0 | 11.3 → 4.0 | 4.9 → 5.3 |
| Red maple | 7.1 → 2.5 | 3.9 → 2.1 | 17.5 → 2.0 |
| Yellow birch | 13.5 → 2.3 | 4.4 → 3.7 | 11.5 → 3.1 |
| Across species | **8.2 → 2.6** | **6.5 → 3.3** | **11.3 → 3.5** |

Oak leaf-fall timing worsened by 0.4 day. The record measures emergence on half the buds. That is the proxy for the midpoint of spring opening here. Observers can see emerging leaves well before they fill half the crown. Willow and pine retain their original seasonal thresholds. These are one site's seasonal errors, with no correction for local tree genetics, urban heat or winter chilling. The [paired warming experiment](PHENOLOGY.md#thirty-paired-springs) uses synthetic Portland weather and measures sensitivity separately.

## Growth and materials

**Pine.** The USDA Forest Service [Eastern White Pine chapter in Silvics of North America](https://research.fs.usda.gov/silvics/eastern-white-pine) describes slow establishment in years 1–3 and peak annual height growth around 1 m at ages 10–15 on a productive site. In version 6, a quadratic ramp after year two raises extension potential until year twelve. A [reference check](../district/src/ecology/forest.rs) uses Portland weather, full sun, no disease or moisture stress, unit growth ceiling and the nominal pine mesh height scale. Mean extension at ages 0–3 changes from 0.47 to 0.20 m/year. At ages 10–15 it rises from 0.34 to 0.91 m/year. Peak extension is 1.02 m/year. This is a tuning target under favourable conditions. Planted street trees can have very different vigour.

**Exposed steel.** Paterlini et al. (2024), [Table 13](https://pmc.ncbi.nlm.nih.gov/articles/PMC11679332/#materials-17-06211-t013), report annualized carbon steel corrosion rates of 79.3 and 75.8 µm/year at four and eight months of exposure in Bonassola, Italy. Their arithmetic mean, 77.55 µm/year, sets the numerical scale of the first equivalent year of [unprotected steel loss](DECAY.md#the-reference-steel-curve) in version 6. Those are short-term polarization measurements. Converting them to a first-year reference is an assumption. Neither the long-term curve nor its transfer to Portland, coated panels, sea salt or individual structural members has been validated. Earlier saved models keep the prior 75 µm scale and pine growth rules.

## Reproduce the checks

The checked-in observations suffice to run the diagnostics locally.

```sh
cargo run --locked --release -p district --example archive
cargo test --locked --release -p district --lib paired_field_observations -- --nocapture
cargo test --locked --release -p district --lib pine_height_increment -- --nocapture
cargo test --locked --release -p district --lib marine_reference
```

To audit provenance, download the public sources into a temporary directory from the repository root. [The importer](../scripts/check_observations.py) compares the resulting bytes with all three files in [district/data](../district/data). Its optional `--write` flag refreshes them. Review any differences before changing the model, since revised records can affect replay.

```sh
work=$(mktemp -d)
base=https://harvardforest.fas.harvard.edu/data/p00
curl -fL https://www.ncei.noaa.gov/data/global-historical-climatology-network-daily/access/USW00014764.csv -o "$work/USW00014764.csv"
for file in hf001-06-daily-m.csv hf003-06-spring-mean-spp.csv hf003-08-fall-mean-spp.csv
do
    curl -fL "$base/${file%%-*}/$file" -o "$work/$file"
done
python3 scripts/check_observations.py "$work"
```

The two weather files contain eight bytes per model day. Little-endian signed 16-bit minimum and maximum temperatures are followed by unsigned 16-bit precipitation and wind speed. Units are tenths of °C, mm and m/s. Fisher's precipitation column is reserved and zero. The species table retains Gregorian day numbers. Only the Portland records ship in the application. The Harvard Forest data are test fixtures.
