# The weather along the quay

**N → C → Portland hourly → 1979 → Enter** starts a new district with Portland weather. Save first. In this mode the wind, light and snow you see come from the same data used for exposure. Press **F9** to reload a saved world.

## What happened on 16 April 2007

At the Portland gauge the water at 09:42 was **2.541 m above mean sea level**. At 15:54 it was **1.221 m below**. The difference is 3.762 m. The hourly reports at 09:00 and 10:00 would miss the peak. At the airport, the 09:51 report has wind and visibility but lacks a usable hourly rain depth. Those two uncertainties affect different parts of the simulation. We know the level at the gauge much more precisely than we know where rainwater was collecting on the street.

The fictional quay uses an assumed street elevation of 1.76 m above mean sea level. The shape of the coast, cellars and drains belongs to Bellwater. A water level from the harbour cannot establish the depth of flooding on a particular street.

## Embedded records

The 1991–2020 climate record repeats after thirty model years. **Portland tide record** combines daily weather with the gauge. **Portland hourly** uses the same gauge and the airport hours below. **Sheltered** and **Exposed** sample the same three-year weather blocks for a given seed, with different illustrative sea-level histories. Exposed is an extreme sensitivity experiment.

| Observation | Source and treatment |
| --- | --- |
| Water | [NOAA CO-OPS 8418150](https://tidesandcurrents.noaa.gov/stationhome.html?id=8418150). Verified elevations, metric, MSL, local standard time. 259,584 accepted hours out of 262,992. Six-minute observations for April 2007, January 2018 and March 2018 resolve high water. |
| Temperature, wind and humidity | [NOAA NCEI Local Climatological Data](https://www.ncei.noaa.gov/data/local-climatological-data/access/), Jetport 72606014764. 258,806 temperatures, 258,466 wind speeds and 258,583 relative humidities in 259,200 model hours. |
| Clouds, visibility and gusts | 114,245 cloud codes, 258,853 visibility readings and 30,851 reported gusts. Missing gusts give no evidence of calm. Sky fraction is reconstructed from coded cover where available. |
| Rain and snow | Hourly depths set timing within days. [GHCN-D](CALIBRATION.md) daily totals set the amount. The 36,666.6 mm record includes 1,028.0 mm on 239 wet days without usable positive amounts for timing. These use a seeded storm window. The [snow model](SNOW.md) uses temperature and relative humidity, with a temperature-only fallback. |

The gauge advances uniformly between real month boundaries. The 30-day months therefore stretch or compress the astronomical tide period slightly. When available, interpolate adjacent verified six-minute readings. At gaps try adjacent verified hourly observations, then use the illustrative harmonics. Exact observations remain usable at a gap edge. The April comparison involves no calendar compression. A leap day enters its own source month.

Weather uses the same calendar mapping as [the daily series](CALIBRATION.md). Temperatures use a representative day near the centre of each model interval. The weather file stores regular station reports within 20 minutes of the hour. An accumulation ending near 10:00 belongs to 09:00–10:00. Special reports do not add a second copy of the same rain. Trace reports contribute no depth. A merged day can receive rain from two source days. The total survives integer rounding to 0.01 mm. An unavailable temperature uses the adjacent reading or the daily curve. Humidity, wind and station pressure feed an hourly [FAO-56](https://www.fao.org/4/x0490e/x0490e00.htm) reference grass demand estimate. Solar transmission and longwave loss are simplified. Pressure falls back to 101.1 kPa. Missing humidity falls back to the temperature rule. Actual losses remain limited by available water.

## Rebuild and audit

The station and conversion code run entirely on local files after the optional download. The game requires no internet access. The inputs are public US government observations from NOAA. [NOAA guidance](https://www.noaa.gov/disclaimer) applies. NOAA has not endorsed this interpretation.

```sh
python3 scripts/station_inputs.py ../station --download
python3 scripts/station_pack.py ../station
cargo test --locked -p district --release station
```

[The source manifest](../district/data/station-inputs.sha256) records all 63 input hashes. Existing files stay in place. A station archive can be revised after publication. A mismatch stops the comparison. Inspect the revision before using either program's `--write` option to update the release inputs.
