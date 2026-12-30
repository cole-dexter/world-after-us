//! One canopy cohort and a bank of five competing seed types per ground cell.
//! All recruitment reads the previous month's forest, including disease pressure.
use super::*;

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum Species {
    #[default]
    Oak,
    Maple,
    Pine,
    Birch,
    Willow,
}

// Ordered like the five instanced crown meshes in the native renderer.
pub const SPECIES: [Species; 5] = [
    Species::Oak,
    Species::Maple,
    Species::Pine,
    Species::Birch,
    Species::Willow,
];

#[derive(Clone, Copy, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cohort {
    pub species: Species,
    /// Zero before the first recruitment update. A germinating successor has
    /// a new identity even when its species is identical to the last one.
    pub generation: u16,
    /// Viable seed supply, normalized independently for each species.
    pub bank: [f32; 5],
    /// Coarse woody debris, distinct from fast-decaying leaf litter.
    pub deadwood: f32,
    pub disease: f32,
}

impl Cohort {
    pub(super) fn valid(self) -> bool {
        self.generation <= 1 + (crate::MAX_YEAR * 6) as u16
            && self
                .bank
                .into_iter()
                .chain([self.deadwood, self.disease])
                .all(|x| (0. ..=1.).contains(&x))
    }
}

impl Cell {
    /// Trees already on the street use the original variety selection. This
    /// preserves the planting plan for older archives without a tree history.
    pub fn species(&self, site: &Site) -> Species {
        if self.cohort.generation == 0 {
            SPECIES[(hash(site.key ^ 113) % SPECIES.len() as u64) as usize]
        } else {
            self.cohort.species
        }
    }
}

#[derive(Clone, Copy)]
struct Traits {
    maturity: f32, // years to the first seed crop
    old_age: f32,  // years to onset of senescence
    growth: f32,
    shade: f32, // shade tolerance
    drought: f32,
    flood: f32, // tolerance of ponding
    depth: f32, // minimum rooting depth, m
    roots: f32,
    flight: f32,    // response to prevailing wind
    viability: f32, // remaining seed fraction per month
}
const TRAITS: [Traits; 5] = [
    Traits {
        maturity: 23.,
        old_age: 193.,
        growth: 0.80,
        shade: 0.51,
        drought: 0.76,
        flood: 0.27,
        depth: 0.74,
        roots: 1.18,
        flight: 0.06,
        viability: 0.80,
    },
    Traits {
        maturity: 14.,
        old_age: 132.,
        growth: 0.95,
        shade: 0.88,
        drought: 0.38,
        flood: 0.39,
        depth: 0.63,
        roots: 0.97,
        flight: 0.67,
        viability: 0.81,
    },
    Traits {
        maturity: 13.,
        old_age: 136.,
        growth: 0.88,
        shade: 0.24,
        drought: 0.90,
        flood: 0.06,
        depth: 0.57,
        roots: 0.88,
        flight: 0.76,
        viability: 0.84,
    },
    Traits {
        maturity: 8.,
        old_age: 65.,
        growth: 1.35,
        shade: 0.12,
        drought: 0.43,
        flood: 0.33,
        depth: 0.47,
        roots: 0.81,
        flight: 0.95,
        viability: 0.89,
    },
    Traits {
        maturity: 7.,
        old_age: 58.,
        growth: 1.54,
        shade: 0.23,
        drought: 0.08,
        flood: 0.96,
        depth: 0.55,
        roots: 1.26,
        flight: 0.98,
        viability: 0.48,
    },
];

// Eastern white pine has a slow establishment stage, then a sharp increase
// in leader extension. See docs/CALIBRATION.md for the reference stand.
fn pine_growth(age: f32) -> f32 {
    let phase = unit((age - 2.) / 10.);
    0.36 + 2.4 * phase.powi(2)
}

impl Species {
    fn traits(self) -> Traits {
        TRAITS[self as usize]
    }
    pub(super) fn roots(self) -> f32 {
        self.traits().roots
    }
}

pub(super) struct Habitat {
    pub calibrated: bool,
    pub wind_handled: bool,
    pub key: u64,
    pub depth: f32,
    pub soil: f32,
    pub light: f32,
    pub shade: f32,
    pub water: f32,
    pub flooded: f32,
}

impl Habitat {
    fn stress(&self, t: Traits) -> f32 {
        let dry = (1. - self.water) * (1. - t.drought);
        let drowned = self.flooded * (1. - t.flood);
        let shaded = (1. - self.light) * (1. - t.shade);
        unit(dry + drowned + shaded * 0.58)
    }

    fn opportunity(&self, t: Traits) -> f32 {
        let room = unit((self.depth - t.depth) * 6.);
        let capture = self.light + t.shade * (1. - self.light);
        room * capture * (1. - self.stress(t)).powi(2)
    }
}

pub(super) fn advance(
    c: &mut Cell,
    previous: &[Cell],
    sites: &[Site],
    i: usize,
    h: Habitat,
    met: Forcing,
) {
    let site = &sites[i];
    let old = &previous[i];
    let species = old.species(site);
    let t = species.traits();
    let stand = &mut c.cohort;
    if stand.generation == 0 && old.tree > 0. {
        stand.generation = 1;
        stand.species = species;
    }
    // Dead logs feed finer litter and improve establishment in a gap. A
    // moist, warm log decomposes faster than a dry one.
    let decomposed = stand.deadwood * (0.014 + 0.15 * met.warmth * old.wet) / 12.;
    stand.deadwood -= decomposed;
    c.litter = unit(c.litter + 0.52 * decomposed);

    // Deposit seed downwind of mature crowns. Neighbor order is W,E,N,S
    // in district coordinates. The prevailing wind is assumed to be +X.
    let wind = unit(met.wind / 10.);
    let mut inoculum = 0.;
    let mut same = 0.;
    let mut rain = [0.; 5];
    for (n, orientation) in site.neighbors.into_iter().zip([1., -1., 0., 0.]) {
        if n == i {
            continue;
        }
        let adj = &previous[n];
        if adj.tree <= 0. {
            continue;
        }
        let source = adj.species(&sites[n]);
        if source == species {
            same += 0.25 * adj.tree;
            inoculum += 0.25 * adj.tree * adj.cohort.disease;
        }
        let donor = source.traits();
        if adj.age >= donor.maturity {
            let drift = 1. + 0.85 * donor.flight * wind * orientation;
            rain[source as usize] += drift * adj.tree * (1. - adj.cohort.disease);
        }
    }
    if old.age >= t.maturity {
        rain[species as usize] += 1.6 * old.tree * (1. - stand.disease);
    }
    for (j, bank) in stand.bank.iter_mut().enumerate() {
        // Low background immigration maintains opportunities far from
        // parent trees. Normalize deposition by persistence, not species.
        let influx = 0.038 + 0.47 * rain[j];
        *bank = unit(*bank + (influx - *bank) * (1. - TRAITS[j].viability));
    }

    if old.tree == 0. {
        if h.soil < 0.32 || h.depth < 0.47 || met.growing <= 0. {
            return;
        }
        let gap = unit(1. - 4.2 * h.shade);
        let mut chances = [0.; 5];
        let mut total = 0.;
        for (j, chance) in chances.iter_mut().enumerate() {
            let tr = TRAITS[j];
            let pioneer = tr.growth * (1. - 0.58 * c.scrub) + c.scrub * tr.shade;
            *chance = stand.bank[j] * h.opportunity(tr) * pioneer;
            total += *chance;
        }
        let nurse = c.scrub + 0.064 * c.grass + 0.42 * stand.deadwood;
        let recruitment = c.seeds * h.soil * nurse * met.growing * h.water * gap.powi(3);
        if total > 0. && sample(h.key ^ 3) < 0.041 * recruitment * unit(total * 2.) {
            let mut pick = total * sample(h.key ^ 21);
            for (j, chance) in chances.into_iter().enumerate() {
                if pick < chance {
                    stand.species = SPECIES[j];
                    stand.generation = stand.generation.saturating_add(1);
                    stand.bank[j] *= 0.28;
                    c.tree = 0.034;
                    c.age = 0.;
                    break;
                }
                pick -= chance;
            }
        }
        return;
    }

    c.age += 1. / 12.;
    let stress = h.stress(t);
    let damp = met.warmth * old.wet;
    let infection = (0.002 + 0.87 * inoculum + 0.044 * same) * damp;
    stand.disease = unit(
        stand.disease
            + ((1. - stand.disease) * infection - stand.disease * (0.063 + 0.14 * (1. - damp)))
                / 12.,
    );
    let vigor = (1. - stress) * (1. - 0.74 * stand.disease);
    let individual = hash(site.key ^ (u64::from(stand.generation) * 1_831));
    let ceiling =
        (0.56 + 0.44 * sample(individual ^ 5)) * (0.7 + 0.3 * h.light) * h.depth.clamp(0.2, 1.);
    let growth = if h.calibrated && species == Species::Pine {
        pine_growth(old.age)
    } else {
        t.growth
    };
    let increment = met.growing * (0.048 + 0.042 * h.light) * growth * vigor;
    let dieback = 0.017 * h.flooded * (1. - t.flood) + 0.023 * stand.disease;
    c.tree = unit(c.tree + (increment * (1. - old.tree / ceiling) - dieback * old.tree) / 12.);
    let lifespan = t.old_age * (0.76 + 0.48 * sample(individual ^ 12));
    let senescence = unit((c.age / lifespan - 1.) * 4.);
    let storm = if h.wind_handled {
        0.
    } else {
        unit((met.wind - 6.5) / 3.5)
    };
    let windthrow = 0.032
        * storm.powi(3)
        * old.tree.powi(2)
        * (0.12 + 0.68 * h.flooded + 0.4 * (1. - h.depth.min(1.)));
    let hazard =
        0.0013 + 0.15 * senescence + 0.028 * stress.powi(2) + 0.065 * stand.disease + windthrow;
    if sample(h.key ^ 4) < hazard / 12. {
        stand.deadwood = unit(stand.deadwood + 0.89 * c.tree);
        stand.disease = 0.;
        c.litter = unit(c.litter + 0.18 * c.tree);
        c.age = 0.;
        c.tree = 0.;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CELLS, DEFAULT_SEED, District, index};

    #[test]
    fn pine_height_increment_in_an_open_reference_stand() {
        // Full light and water, no infection or competition, ceiling=1.
        // Nominal unmodified leader height includes the renderer's 1.63 scale.
        use crate::{Climate, MONTH, STEP};
        let mut height = [0.034; 2];
        let mut by_year = [[0.; 2]; 20];
        for month in 0..240 {
            let growing = (0..6)
                .map(|step| {
                    Climate::Historical
                        .forcing(DEFAULT_SEED, month * MONTH + step * STEP)
                        .growing
                })
                .sum::<f32>()
                / 6.;
            let growth = [
                Species::Pine.traits().growth,
                pine_growth(month as f32 / 12.),
            ];
            for j in 0..2 {
                let dh = growing * (0.048 + 0.042) * growth[j] * (1. - height[j]) / 12.;
                height[j] += dh;
                by_year[month as usize / 12][j] += dh * 10.2 * 1.63;
            }
        }
        let window = |a: usize, b: usize| {
            [0, 1].map(|i| by_year[a..b].iter().map(|h| h[i]).sum::<f32>() / (b - a) as f32)
        };
        println!(
            "Leader growth m/yr [legacy, revised] years 0–3 {:?}, 10–15 {:?}, peak {:?}",
            window(0, 3),
            window(10, 15),
            [0, 1].map(|i| by_year.iter().map(|h| h[i]).fold(0., f32::max))
        );
        assert!(window(0, 3)[1] < window(10, 15)[1]);
        assert!((window(10, 15)[1] - 1.).abs() < 0.1);
    }

    fn sunny() -> Habitat {
        Habitat {
            calibrated: true,
            wind_handled: false,
            key: 1,
            depth: 1.,
            soil: 1.,
            light: 1.,
            shade: 0.,
            water: 1.,
            flooded: 0.,
        }
    }

    #[test]
    fn moisture_and_shadow_change_competitive_ranking() {
        let pine = Species::Pine.traits();
        let willow = Species::Willow.traits();
        let dry = Habitat {
            water: 0.22,
            ..sunny()
        };
        let pond = Habitat {
            flooded: 1.,
            ..sunny()
        };
        let shade = Habitat {
            light: 0.23,
            ..sunny()
        };
        assert!(dry.opportunity(pine) > dry.opportunity(willow));
        assert!(pond.opportunity(pine) < pond.opportunity(willow));
        assert!(
            shade.opportunity(Species::Maple.traits()) > shade.opportunity(Species::Birch.traits())
        );
    }

    #[test]
    fn mature_seed_arrives_downwind_and_disease_is_host_specific() {
        let map = District::new(DEFAULT_SEED);
        let mut old = vec![Cell::default(); CELLS];
        let source = index(0., 0.);
        let donor = &mut old[source];
        donor.tree = 0.9;
        donor.age = 21.;
        donor.cohort.species = Species::Birch;
        donor.cohort.generation = 1;
        donor.cohort.disease = 0.55;
        let receive = |i: usize, species| {
            let mut trees = old.clone();
            let mut c = trees[i];
            c.tree = 0.7;
            c.wet = 1.;
            c.cohort.species = species;
            c.cohort.generation = 1;
            trees[i] = c;
            advance(
                &mut c,
                &trees,
                &map.sites,
                i,
                sunny(),
                Forcing {
                    wind: 9.,
                    warmth: 1.,
                    ..Default::default()
                },
            );
            c.cohort
        };
        let west = receive(source - 1, Species::Birch);
        let east = receive(source + 1, Species::Birch);
        let other = receive(source + 1, Species::Pine);
        assert!(east.bank[Species::Birch as usize] > west.bank[Species::Birch as usize]);
        assert!(east.disease > other.disease);
    }

    #[test]
    fn deadwood_decays_to_litter_and_new_tree_inherits_the_site_not_its_identity() {
        let map = District::new(DEFAULT_SEED);
        let i = index(0., 0.);
        let mut old = vec![Cell::default(); CELLS];
        let c = &mut old[i];
        c.seeds = 1.;
        c.scrub = 1.;
        c.wet = 0.8;
        c.cohort.generation = 3;
        c.cohort.deadwood = 0.7;
        c.cohort.bank[Species::Maple as usize] = 1.;
        let mut current = old[i];
        let seed = (0..3000).find(|k| sample(k ^ 3) < 0.01).unwrap();
        advance(
            &mut current,
            &old,
            &map.sites,
            i,
            Habitat {
                key: seed,
                ..sunny()
            },
            Forcing {
                growing: 1.,
                warmth: 1.,
                ..Default::default()
            },
        );
        assert!(current.cohort.deadwood < 0.7 && current.litter > 0.);
        assert!(current.tree > 0. && current.cohort.generation == 4);
        assert!(current.valid());
        current.cohort.bank[1] = f32::NAN;
        assert!(!current.valid());
    }
}
