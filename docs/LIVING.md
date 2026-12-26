# Following a building into the forest

Start a fresh world with seed **1979**. At the exchange (**3**), press **I** and look at a building corner. Advance decades with **]**. Watch the gap between load and support change as water reaches the structure. At a collapsed corner, inspect the ground and look for exposed pieces among the seedlings. Use **K**, **300**, **Enter** to visit a later generation. The tree growing in the same gap at year 1,000 can belong to a different species.

Version 5 introduced these processes. Version 6 also links [cellar flooding](COUPLING.md) to the lowest deck and foundation, and applies [field calibration](CALIBRATION.md) to seasonal timing and pine growth. Older histories use their original growth and collapse rules during playback and rewind. The coefficients below represent a fictional coastal district. They have no site calibration and cannot establish the safety or remaining lifetime of a building.

## From the roof to the footing

The [structural model](../district/src/structure/members.rs) evaluates four linked bays per building. Each standing storey within a bay has three memories, all dimensionless and bounded from zero to one. They record dampness, slab damage and damage at the bearing joint. The model visits the roof first each month. A broken slab passes a larger share of its dampness signal to the next floor. A missing neighbouring wall opens up a path for wind-driven rain. The signal drives deterioration without drawing a second volume of rain from the water budget.

* Carbonation follows a square-root front. Each increment adds `k² × aeration × effective years` to the squared depth in mm². The initial coefficient varies from 2.1 to 5.6 mm per square root year. Saturation restricts gas exchange. Cracking shortens the effective path through 23–45 mm of initial cover.
* A separate chloride index rises with sea exposure, damp and driving rain. Either the carbonation front approaching steel or a rising chloride index can accelerate corrosion. The chloride index has no conversion to a laboratory concentration.
* Timber joints decay faster under sustained warm damp conditions. Wet freezing and salt promote mortar loss. Roots, thaw and standing water weaken the foundation. The weaker of the column and floor bearing checks controls the bay's capacity.
* Wind, ponding, snow water equivalent, missing ties and retained fallen material add demand. An overloaded bay can transfer demand to each of its two neighbours if that support reaches the same height. Connection damage reduces the transfer limit. Each neighbour offers at most half its unused capacity per request. Load leaving one bay enters another.
* An unsupported bay loses its uppermost storey and damages the slab below. Further loss can follow next month. This bounded approach omits simultaneous dynamic failures and detailed stress fields. [Fragment trajectories](../district/src/structure.rs) still use the original short collision simulation.

## Where the mineral mass goes

Each failed floor releases its share of dry mineral material. The model multiplies bay plan area by a density of 2,300 kg/m³ and an assumed equivalent thickness. Market and terrace buildings use 115 mm, foundry and exchange buildings 245 mm, and others 185 mm. This inventory excludes steel, timber and furnishings.

Monthly fragmentation converts coarse rubble to fines faster on wet, freezing or rooted sites. The sum of both reservoirs equals the original mineral mass of the lost floors within floating-point tolerance. [Exposed stone, bent bars and fine deposits](../src/world/debris/deposit.rs) represent a sample of that inventory. Relief is compressed for walking. The ledger follows each source bay even when a visible fragment lands elsewhere. It does not locate each kilogram or couple these fines to the separate ground sediment budget.

The [vehicle exposure model](../district/src/decay.rs) separately tracks rubber weathering and glazing failure. Light reaching a site after building and canopy shade, along with warmth, degrades tyres and gaskets. Corroded frames with failed seals, freezing in damp conditions and branches in high winds increase the risk of losing a pane. Broken glass can survive the window assembly.

## The next generation

Each four-metre ground site stores a [canopy cohort](../district/src/ecology/forest.rs) and five competing seed supplies. A site's first living cohort inherits the original planting plan. Each successor gets a new generation number and growth ceiling. The species names are broad ecological groups. Their characteristics are assumptions for testing succession.

| Group | First seed crop in years | Reference onset of senescence in years | Minimum rooting depth | Tendency |
| --- | ---: | ---: | ---: | --- |
| Oak | 23 | 193 | 74 cm | Deep roots and slow growth |
| Maple | 14 | 132 | 63 cm | Shade tolerance |
| Pine | 13 | 136 | 57 cm | Drought tolerance and poor flood tolerance |
| Birch | 8 | 65 | 47 cm | Quick establishment in clearings |
| Willow | 7 | 58 | 55 cm | Fast growth on damp ground |

Mature neighbours contribute seed. Stronger wind favours dispersal along positive district X, with a smaller response for heavy oak seeds. This fixed prevailing direction is an assumption. A low external seed supply also reaches isolated sites. Light, water, competition, rooting depth and gaps in the canopy change which species can establish. Newcomers cannot root on intact roofs.

The model uses the previous month's forest for all neighbour interactions. Disease pressure rises near infected trees of the same group in warm, damp conditions. A large crown rooted in wet, shallow soil is more vulnerable to windthrow. Death adds leaf litter and longer-lived coarse wood. [Fallen trunks](../src/world/botany/fallen.rs) can remain beside a replacement tree. Moist wood breaks down into litter and improves establishment in a clearing. The logs are small visual details without collision bodies.

## Reproduce a census

Run the following locally from the repository root.

```sh
cargo run --release --locked -p district --example succession -- 1979
cargo test --release --locked -p district
```

The [census](../district/examples/succession.rs) counts occupied canopy sites and checks every bay's mineral balance at each reporting date. Each *floor* in the table is one storey in one structural bay. The last two columns are metric tonnes of fallen material. Test cases cover opposing moisture preferences, dispersal, infection, regeneration, leaking decks, winter load, transfer conservation, fragmentation and degradation of window seals.

| Year | Oak | Maple | Pine | Birch | Willow | Standing bay floors | Coarse t | Fine t |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 0 | 53 | 39 | 48 | 51 | 41 | 1,268 | 0.0 | 0.0 |
| 100 | 196 | 288 | 178 | 151 | 151 | 837 | 11,313.3 | 1,967.4 |
| 300 | 464 | 753 | 415 | 361 | 244 | 61 | 8,884.9 | 29,296.8 |
| 500 | 593 | 860 | 443 | 360 | 248 | 4 | 1,723.4 | 38,205.2 |
| 1,000 | 907 | 919 | 448 | 215 | 177 | 0 | 16.0 | 40,020.8 |

This local run used the [version 6 build](BENCHMARKS.md#watershed-preview), default climate and seed 1979. The decimal places make it easier to compare simulation revisions. Neither the composition of this forest nor the year of any particular collapse has been validated against field observations.
