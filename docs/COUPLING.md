# Follow an autumn storm

Start a new district with seed **1979**. A tree can change which inlet blocks and how much water reaches the building next door. The outcome depends on when the tree sheds, where water runs, what remains caught in the grate and how much drainage capacity the street has left.

For an autumn comparison, visit the same spot twice from the opening date. The clock counts 360 days per year. These day offsets land at 16:24 in the default climate.

```sh
app=target/release/world-after-us
"$app" --days 130 --paused
"$app" --days 175 --paused
```

Look along the eastern edge of the district, close to X 116 m and Z 2 m. Use **I** near the grates. Follow a winter thaw across the same street or try a different climate. A recent storm can move loose material downstream or flush an inlet that held leaves a week earlier.

In a full timeline on the default seed, site 2377 held 0.209 kg of dry leaves in its grate on day 130 and 1.981 kg on day 175. The roof cell at X −104 m and Z 138 m had 80.735 mm of equivalent water in its cellar on day 250. Each location has its own catchment. The two locations illustrate separate effects.

## Where the water goes

The [storm solver](../district/src/water/storm.rs) works in equivalent millimetres per 4 × 4 m site. One millimetre at one site represents 16 litres. It partitions five days into wet and dry events, preserving the order of hourly temperature and snowfall samples. [Canopy and street storage](../district/src/water/cycle.rs) travel with the snapshot.

1. The solver samples [seasonal leaf cover](PHENOLOGY.md) at each end of the interval. It uses the mean cover for water use, understorey shade and snowmelt. Bare branches retain 12% of the fully leafed interception area. Evergreen needles persist.
2. Up to 86% of rain over the effective crown enters the branch store. Evaporation uses part of the available energy and the remainder of the energy reaches the ground. Excess above 1.85 mm at full cover spills immediately. A thinner film of up to 0.54 mm resists gravity. Between those limits liquid drains with a three-hour time scale. Snow remaining after the current event's melt can lodge in branches, up to 4.8 mm water equivalent. Wind unloads it onto the ground. Thaw of older branch snow feeds the liquid store.
3. Throughfall, drip, ground snowmelt and upstream inflow supply the [surface basins](HYDROLOGY.md). Soil and perched groundwater exchange water beneath them. Concentrated flow can entrain leaves and erode mineral fines. Roots reduce both.
4. A partly covered inlet drains more slowly. After drainage, more than 8 mm of equivalent water depth at a linked grate represents potential surcharge. Up to 2.1 mm per hour can enter nearby cellar connections. More blockage increases the transferred fraction. Each connection shares that volume among standing roof sites whose downspouts are within 8.1 m of the inlet. All sites have equal area, so the receiver shares sum to the donor debit before overflow.
5. A leaking roof can also admit some percolation to the cellar. The buried water store is bounded at 400 mm and loses 21% per full five-day interval to drainage. Excess leaves the district. After the last floor goes, the cellar below its footprint continues draining but receives no further water. At each monthly update the [structural model](../district/src/structure/members.rs) uses cellar water to increase dampness, wetting of the lowest deck and foundation deterioration. Freeze exposure compounds the effect.

These parameters approximate aggregate flows. A grate's surcharge depth represents pressure in a simplified connection, independent of kerb height. The model lacks a surveyed pipe network, individual foundations and explicit energy or groundwater pressure solutions. A five-day mean canopy and event-scale runoff cannot resolve the exact order of each raindrop and leaf.

## Where the leaves go

Each full deciduous crown supplies up to 5.6 kg of dry leaves over a complete shedding season, equivalent to 350 g/m². Pine needles turn over at 2.8 kg per full crown per year. Tree cover scales both. Some litter falls one site downwind with a preference for positive X. The amount shed during each step follows the decrease in attached foliage. The solver distributes this input across events by duration. Litter moving along a runoff path can cross several sites in one event.

A grate traps up to 2 kg. Flow exceeding an equivalent 14 mm/h can tear out part of the mat. The model counts this loss as export through the drainage system. Damage, roots and soil organic matter can still impede flow after loose leaves wash away. Warm, damp sites decompose the loose leaves more quickly. Decayed material contributes to the soil litter index, replacing the former uniform tree contribution. The index affects seedling establishment. A defensive loose-leaf ceiling of 80 kg per site exports any excess.

## Reproduce the balances

Run these commands locally from the repository root.

```sh
cargo run --release --locked -p district --example exchange
cargo test --release --locked -p district --lib coupling_tests
```

The [audit](../district/examples/exchange.rs) holds the initial stand, building geometry and topography fixed over one year. Water, surface deposits, blockage and litter change. These are internal transfers over a 4,636-site district, rounded to the nearest cubic metre. The last column is part of the total cellar input.

| Climate | Rain and snow intercepted | Evaporation from canopy | Liquid drip | Total cellar input | From surcharged grates |
| --- | ---: | ---: | ---: | ---: | ---: |
| Bellwater | 621 | 140 | 448 | 500 | 500 |
| Portland normals | 664 | 106 | 456 | 738 | 737 |
| Portland +3°C | 707 | 122 | 512 | 654 | 654 |
| High water | 664 | 106 | 456 | 749 | 749 |
| Portland historical | 1,187 | 127 | 1,005 | 711 | 710 |

In Bellwater, trees shed **494.755 kg**. Of this, 116.939 kg decomposed, 70.475 kg left the district and 307.342 kg remained loose or caught. The small difference is rounding. The cumulative 756.363 kg carried over site edges counts each crossing, so one leaf can contribute several times.

Across all five scenarios, the largest absolute residual per step was below 0.000007 mm per site for both water and snow and below 0.000007 kg district-wide for dry leaves. Water storage includes canopy, branch snow, ground snow, pools, soil, groundwater and cellars. Drip, transfers, melt and backflow stay internal. These checks establish numerical consistency. Field observations would still be needed to estimate flow or flood error.

The [paired test](../district/src/water/coupling_tests.rs) starts the same inlet with a 35 mm pulse and compares a clear site against a 1.8 kg leaf deposit. It checks that the deposit increases obstruction, cellar inflow, dampness, lowest-deck moisture and foundation damage. A stronger follow-up flow clears part of the mat.

For a closer look, we logged the two return values from that comparison. The initial pulse is 560 litres at inlet 63 with four hours to drain, no new rain and no upstream input. The leaf deposit is loose mass at the start, before trapping. The cellar reading gives the equivalent depth over a single 16 m² cell in bay 0 of lot 0. Damage and dampness are unitless indices after one structural update.

| Starting loose leaves | Obstruction | Cellar water | Lowest deck dampness | Foundation wear |
| --- | ---: | ---: | ---: | ---: |
| 0 kg | 1.08% | 0.000062 mm | 0.005071 | 0.000018626 |
| 1.8 kg | 90.59% | 1.400062 mm | 0.010112 | 0.000037294 |

That is **22.4 litres more water** under this one roof site. This isolated experiment shows the effect of the assumed drainage and backflow rules. It does not give a measured flood volume for a real basement. The inlet in this experiment is separate from the [photographed grate](WATERSHED.md#where-the-autumn-leaves-go).

## Saved worlds

New worlds use snapshot revision 6. Existing revisions 1–5 retain their original wetting, vegetation and structural rules through rewind and reload. A Portland save from [the revision 5 source](https://github.com/cole-dexter/world-after-us/commit/b6e1261d70fc95df2f05c632ff52cb2e42dc60d5) matched the complete simulation state after a cold rewind and replay through 3 years, 157 days and 181 seconds. Missing revision 6 storage is invalid. At a partial step the water view replays only the elapsed part from the last committed boundary. The worker later advances the whole step once. Camera speed and frame timing cannot feed extra water or leaves back into a saved district.
