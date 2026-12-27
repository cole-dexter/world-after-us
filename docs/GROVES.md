# Measuring the canopy

Stand at a tree and press **Z** to hold the location. Press **X** to reach the tree and forest gap pages. The living stem can be much younger than the fallen log. The two have separate histories.

## How large should the tree be?

The [Harvard Forest HF339 field study](https://doi.org/10.6073/pasta/4de496ce2e8e3d0ce1242edfd1a0b4bd) records 374 trees across fourteen species. It includes trunk diameter at breast height (DBH), two opposing crown radii, tree height, and the height at which the live crown begins. Red oak, red maple, and white pine have at least thirty trees with complete measurements and a counterpart in Bellwater. The other two simulation groups, birch and willow, still use proxies.

The table gives **mean absolute errors in metres**, holding out one entire measurement plot at a time. The same held-out rows score the original and fitted curves. Each tree contributes one residual. The comparison concerns the size of a tree of known diameter. It says nothing about how quickly the tree reached that diameter.

| Group | Complete trees / available | Plots | Observed DBH (cm) | Height, prior → fit | Crown radius, prior → fit | Curves retained in the app |
| --- | ---: | ---: | --- | ---: | ---: | --- |
| Red oak | 84 / 85 | 28 | 15.0–65.8 | 2.53 → 2.54 | 1.27 → 1.20 | Prior height, fitted radius |
| Red maple | 56 / 60 | 30 | 4.6–45.5 | 4.27 → 2.75 | 0.73 → 0.76 | Fitted height, prior radius |
| White pine | 42 / 46 | 18 | 18.0–71.1 | 2.84 → 1.97 | 2.37 → 0.95 | Fitted height and radius |

We used those errors to choose the curves, so they are **model-selection evidence**. An independent site would give a stronger test. Differences as small as a few centimetres per tree do not settle the question. This was a size-weighted sample from a forest in Massachusetts. The results reflect its growing conditions and sampling design. Bellwater's street trees, especially small seedlings and trees released from competition, may have substantially different shapes.

The [aggregate file](crown-fit.csv) includes signed bias, RMSE, and the coefficients obtained by refitting the complete sample. The response is `offset + A × (1 − exp(−k × DBH))` with DBH in centimetres and offsets of 1.3 m for height or zero for radius. The mean of the two **signed** inward/outward distances estimates half the projected span. We retain three negative inward radii where the crown projects away from the trunk and one zero span. Nine records missing at least one required field are excluded. A bounded least-squares search fits the two parameters. Oak and maple radius reach the 9 m upper bound on the amplitude, a warning against extrapolation. The prior radius is `min(5.6, 0.17 + 0.11 × DBH)` over the observed range. Prior height uses `k = 0.039` with amplitudes of 29, 25 and 32 m respectively. Young stems below 2.5 cm use a taper on the generic radius and biomass relations. Height and diameter of new recruits are proxies for a leading sapling.

The script computes all the results from the two checksum-pinned source tables. It downloads them only on request. The desktop build contains the chosen coefficients and works offline.

```sh
python3 scripts/crown_fit.py /tmp/hf339 --download > /tmp/crown-fit.csv
diff docs/crown-fit.csv /tmp/crown-fit.csv
```

## From stem to rain reaching the pavement

Each occupied site has its own species, diameter, directional competition, injury and waterlogging history. Each month its four reaches relax 10.5% of the way toward the size that the current diameter, open space, injury and competing neighbours permit. The plot fit gives a reference size. The rate and directional adjustments are illustrative. Neighbouring buildings constrain reach until their roofs are lost.

To estimate rain capture we replace four quarter ellipses with a rectangle of equal area. Each reach is scaled by √π / 2. Its overlap with each 4 m ground cell supplies a fractional coverage, reduced for disease and injury. Empty space under different crowns combines multiplicatively. This prevents double counting rain on overlapping branches. Each species has its own leaf calendar and retains a winter branch fraction. Ponding, soil, exposure and oxygen stress alter the next generation. A test projects an asymmetric tree onto the next paving cell, checks conservation of projected area, and compares drip and storage during otherwise identical storms.

One leading tree per 16 m² sample cannot track multiple canopy strata. The model keeps a seed bank, low shrubs, herbs, leaf litter, a recent stem death and older fragmented wood. Broad-group [Jenkins et al. (2003)](https://research.fs.usda.gov/download/treesearch/6996.pdf) equations estimate dry aboveground mass. A fraction of that mass remains after death. The last recorded log can stand for years before it falls. Fungal activity, moisture and temperature affect loss of dry wood. A fraction enters litter and humus. The model does not close a carbon or nutrient budget.

**Source** — Sullivan F, Ducey M, Palace M (2023). *Crown Geometry Measurements of 14 Species in the CTFS-ForestGEO Plot at Harvard Forest 2013.* Harvard Forest Data Archive HF339 v3, Environmental Data Initiative. [Study design and source tables](https://harvardforest1.fas.harvard.edu/exist/apps/datasets/showData.html?id=HF339). The fits and errors here are specific to Bellwater. No field coordinates, tags or source tables ship in the app.
