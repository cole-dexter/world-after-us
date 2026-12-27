mod forest;
use crate::{Forcing, POOL_MM, SNOW_MM, SOIL_MM, Site, Surface, hash, sample, unit};
pub use forest::{Cohort, SPECIES as TREE_TYPES, Species};
use serde::{Deserialize, Serialize};

const INITIAL_AGE_SCALE: f32 = 38.;
// Include trees present on day one and allow for rounding of monthly f32 increments.
const MAX_AGE_YEARS: f32 = crate::MAX_YEAR as f32 + INITIAL_AGE_SCALE + 1.;

/// Water stores in mm, age in years, normalized cover and damage.
/// The canopy cohort and water cycle carry their own units.
/// The three cover layers can overlap vertically.
#[derive(Clone, Copy, Default, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cell {
    /// The last floor above this site has failed.
    pub exposed: bool,
    pub soil: f32,
    /// Drainable water storage below the rooting layer, mm.
    #[serde(default)]
    pub groundwater: f32,
    #[serde(default = "crate::Cycle::missing")]
    pub cycle: crate::Cycle,
    pub pool: f32,
    /// Snow water equivalent in mm. Only legacy saves may omit this field.
    #[serde(default = "missing_field")]
    pub snow: f32,
    pub wet: f32,
    pub clog: f32,
    pub damage: f32,
    /// Integrated exposure of unmaintained outdoor metal at this site.
    #[serde(default = "missing_field")]
    pub metal: f32,
    pub grass: f32,
    pub scrub: f32,
    pub tree: f32,
    pub age: f32,
    pub seeds: f32,
    pub roots: f32,
    pub litter: f32,
    #[serde(default)]
    pub cohort: Cohort,
}

// Only the matching historical migration accepts a missing field.
fn missing_field() -> f32 {
    -1.
}

impl Cell {
    pub fn init(s: &Site) -> Self {
        let garden = s.surface == Surface::Garden;
        let open = s.surface.soil();
        let tree = if s.surface == Surface::Planter || (garden && sample(s.key ^ 55) < 0.09) {
            0.28 + 0.28 * sample(s.key ^ 6)
        } else {
            0.
        };
        Self {
            soil: if open { 37. } else { 11. },
            wet: if open { 0.42 } else { 0.17 },
            damage: if open {
                0.
            } else {
                0.015 + 0.11 * sample(s.key ^ 7).powi(3)
            },
            grass: if garden {
                0.47
            } else if open {
                0.3
            } else {
                0.
            },
            scrub: if open { 0.08 * sample(s.key) } else { 0. },
            seeds: if open { 0.58 } else { 0.01 },
            roots: tree * 0.6,
            age: tree * INITIAL_AGE_SCALE,
            tree,
            ..Self::default()
        }
    }

    pub fn valid(&self) -> bool {
        (0. ..=SOIL_MM).contains(&self.soil)
            && (0. ..=POOL_MM).contains(&self.pool)
            && (0. ..=crate::AQUIFER_MM).contains(&self.groundwater)
            && (0. ..=SNOW_MM).contains(&self.snow)
            && self.cycle.valid()
            && self.cohort.valid()
            && (0. ..=MAX_AGE_YEARS).contains(&self.age)
            && [
                self.wet,
                self.clog,
                self.damage,
                self.metal,
                self.grass,
                self.scrub,
                self.tree,
                self.seeds,
                self.roots,
                self.litter,
            ]
            .into_iter()
            .all(|v| (0. ..=1.).contains(&v))
    }
}

/// Fast, local five-day changes. The hydrology pass has already committed.
pub fn weathering(s: &Site, c: &mut Cell, met: Forcing) {
    weathering_for(s, c, met, false)
}

pub(crate) fn weathering_for(s: &Site, c: &mut Cell, met: Forcing, coupled: bool) {
    // The exposure index exists even over healthy soil. A lamp or bike
    // next to a tree still weathers without a hard wearing layer to crack.
    let annual = s.salt
        * (0.0023
            + 0.0108 * c.wet
            + 0.0032 * unit(met.rain / 20.)
            + 0.0024 * unit(c.pool / 12.)
            + 0.0018 * c.litter);
    c.metal = unit(c.metal + annual * (1. - 0.43 * c.metal) / 72.);
    if s.surface.soil() {
        return;
    }
    let fatigue = if s.surface == Surface::Tramway {
        0.71
    } else if s.surface == Surface::Pavement {
        0.88
    } else {
        1.
    };
    // Freeze expansion, ponding and roots open up the substrate. Increasing
    // porosity in turn changes how much of the next storm can soak in.
    let stress = 0.0032
        + 0.005 * c.wet
        + 0.044 * c.wet * met.frost
        + 0.022 * c.roots
        + 0.003 * unit(c.pool / 12.)
        + 0.003 * (1. - s.low_point);
    c.damage = unit(c.damage + fatigue * stress / 72.);
    if s.drain && !coupled {
        c.clog = unit(c.clog + (0.024 + 0.065 * c.litter + 0.07 * c.roots) / 72.);
    }
}

pub fn succession(
    sites: &[Site],
    cells: &mut [Cell],
    previous: &mut Vec<Cell>,
    met: Forcing,
    month: u64,
) {
    recruit(sites, cells, previous, met, month, None, Forest::Cohorts);
}

pub(crate) enum Forest {
    Original,
    Cohorts,
    Seasonal([f32; 5]),
    Individual([f32; 5]),
}

pub(crate) fn recruit(
    sites: &[Site],
    cells: &mut [Cell],
    previous: &mut Vec<Cell>,
    met: Forcing,
    month: u64,
    remains: Option<&[crate::Remains]>,
    forest: Forest,
) {
    let modern = !matches!(forest, Forest::Original);
    let seasonal = match forest {
        Forest::Seasonal(cover) | Forest::Individual(cover) => Some(cover),
        _ => None,
    };
    previous.clear();
    previous.extend_from_slice(cells);
    for (i, (s, c)) in sites.iter().zip(cells.iter_mut()).enumerate() {
        let roof = s.surface == Surface::Roof && !c.exposed;
        let old = previous[i];
        let shade_cover = |j: usize| {
            let tree = previous[j].tree;
            if tree > 0.
                && let Some(cover) = seasonal
            {
                tree * (0.16 + 0.84 * cover[previous[j].species(&sites[j]) as usize])
            } else {
                tree
            }
        };
        let mut seed_rain = 0.;
        let mut roots = 0.;
        let mut shade = 0.;
        for n in s.neighbors {
            let adj = previous[n];
            seed_rain += adj.grass * 0.18 + adj.scrub * 0.26 + adj.tree * 0.56;
            if roof == (sites[n].surface == Surface::Roof && !adj.exposed) {
                roots += adj.tree * 0.135;
                shade += shade_cover(n) * 0.085;
            }
        }
        let soil = if s.surface.soil() {
            1.
        } else {
            let barrier = match s.surface {
                Surface::Roof => 0.41,
                Surface::Tramway => 0.28,
                Surface::Pavement => 0.08,
                _ => 0.16,
            } + (sample(s.key ^ 14) - 0.5) * 0.22;
            unit((old.damage - barrier) * 2.25 + old.litter * 0.42 + roots * 0.25)
        };
        let depth = s.depth + remains.map_or(0., |r| r[i].rooting_gain());
        let light = s.light * (1. - shade);
        let water = unit(c.wet * 2.6 + 0.09) * (1. - 0.83 * s.coastal_stress);
        let inundated = unit((c.pool - 25.) / 38.);
        let spring = met.growing * water;
        let key = hash(s.key ^ month.wrapping_mul(1_909_817));
        c.seeds = unit(
            c.seeds * 0.88
                + 0.01 * sample(key)
                + seed_rain * 0.13
                + old.grass * 0.055
                + old.tree * 0.1,
        );
        let opening = (light * (1. - 0.79 * shade_cover(i)) * (1. - 0.76 * c.scrub)).max(0.04);
        let sprout = c.seeds * 0.64 + 0.065 * sample(key ^ 1) + c.grass * 2.;
        let loss =
            (0.04 + 0.16 * c.scrub + 0.17 * c.tree + 0.35 * inundated + 0.055 * (1. - water))
                * c.grass;
        c.grass =
            unit(old.grass + (spring * opening * soil * sprout * (1. - old.grass) - loss) / 12.);
        let bush = (0.42 * old.scrub + 0.21 * old.grass * c.seeds) * (1. - old.scrub);
        let bush_loss = (0.014 + c.tree * 0.094 + 0.18 * inundated) * old.scrub;
        c.scrub = unit(
            old.scrub
                + (spring * soil * light * (1. - 0.78 * shade_cover(i)) * bush - bush_loss) / 12.,
        );

        if modern {
            if !roof {
                forest::advance(
                    c,
                    previous,
                    sites,
                    i,
                    forest::Habitat {
                        calibrated: seasonal.is_some(),
                        wind_handled: matches!(forest, Forest::Individual(_)),
                        key,
                        depth,
                        soil,
                        light,
                        shade,
                        water,
                        flooded: inundated,
                    },
                    met,
                );
            }
        } else if old.tree == 0. {
            // Preserve pre-cohort growth and mortality for older saves.
            let spacing = unit(1. - 4.2 * shade);
            let rate =
                c.seeds * soil * (c.scrub + 0.06 * c.grass) * spring * light * spacing.powi(3);
            if !roof && depth > 0.68 && soil > 0.35 && sample(key ^ 3) < rate * 0.021 {
                c.tree = 0.034;
                c.age = 0.;
            }
        } else {
            c.age += 1. / 12.;
            let ceiling = (0.54 + 0.46 * sample(s.key ^ 5)) * (0.7 + light * 0.3) * depth.min(1.);
            let increment = spring * (0.048 + 0.042 * light) * (1. - c.tree / ceiling);
            c.tree = unit(c.tree + (increment - 0.017 * c.tree * inundated) / 12.);
            let senescence = unit((c.age - 62. - sample(s.key ^ 12) * 68.) / 32.);
            if sample(key ^ 4)
                < (0.0017 + 0.15 * senescence + 0.012 * inundated + 0.008 * (1. - water)) / 12.
            {
                c.litter += 0.46 * c.tree;
                c.age = 0.;
                c.tree = 0.;
            }
        }
        let anchor = if modern && c.tree > 0. {
            c.tree * c.species(s).roots()
        } else {
            c.tree
        };
        c.roots = unit(c.roots * 0.93 + 0.07 * (roots + anchor + c.scrub * 0.34 + c.grass * 0.08));
        // The storm solver has already moved and decomposed leaf litter.
        let trees = if seasonal.is_some() { 0. } else { old.tree };
        c.litter = unit(
            c.litter
                + (trees * 0.07 + old.scrub * 0.046 + old.grass * 0.052
                    - c.litter * (0.055 + 0.11 * c.wet * met.warmth))
                    / 12.,
        );
    }
}
