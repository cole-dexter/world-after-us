//! Monthly exposure and loss of recognizable fabric after initial damage.
//! These are effective depths and area fractions, not a sediment mass balance.
use crate::{Cell, District, Forcing, Site, Snapshot, Surface, sample, unit};
use serde::{Deserialize, Serialize};

const MAX_COVER_MM: f32 = 650.;
const MONTHS_PER_YEAR: f32 = 12.;

#[derive(Clone, Copy, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Remains {
    /// Penetration of one face of reference carbon steel, in millimetres.
    pub loss_mm: f32,
    #[serde(default)]
    pub dose_years: f32,
    /// Fraction of hard wearing course no longer contiguous, after cracking.
    pub breakup: f32,
    /// Local loose cover accumulated above the original substrate, mm.
    pub cover_mm: f32,
    /// Weathering of exposed rubber and seals, zero to one.
    #[serde(default)]
    pub rubber: f32,
    /// Window assembly failure index. Glass shards can outlive their frame.
    #[serde(default)]
    pub glass: f32,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ruin {
    /// Fraction of the collapsed masonry that has lost cohesion.
    pub disintegration: f32,
    /// Effective overburden since the final collapse, mm.
    pub burial_mm: f32,
}

// A square-root patina law with its tangent beyond 20 equivalent wet
// exposure years. Integrating in depth space avoids an extra stored clock.
// 75 micrometres in the first *unprotected reference* year is a coastal
// scenario parameter. This is not an ISO site classification.
const LEGACY_MM: f32 = 0.075;
// Annualized uncoated carbon steel rates at 4 and 8 months, marine
// exposure in Bonassola (Paterlini et al., 2024, table 13). A reference
// only. The instantaneous measurements cannot fit a century-long curve.
const MARINE_MM: f32 = (79.3 + 75.8) / 2_000.;

fn penetrate(depth: f32, years: f32, first_mm: f32) -> f32 {
    const TRANSITION: f32 = 20.;
    let knee = first_mm * TRANSITION.sqrt();
    let slope = knee / (2. * TRANSITION);
    if depth >= knee {
        return depth + years * slope;
    }
    let squared = depth * depth + first_mm * first_mm * years;
    if squared < knee * knee {
        squared.sqrt()
    } else {
        knee + (squared - knee * knee) / (2. * knee)
    }
}

impl Remains {
    pub(crate) fn valid(self) -> bool {
        (0. ..=120.).contains(&self.loss_mm)
            && (0. ..=12_000.).contains(&self.dose_years)
            && (0. ..=1.).contains(&self.breakup)
            && (0. ..=1.).contains(&self.rubber)
            && (0. ..=1.).contains(&self.glass)
            && (0. ..=MAX_COVER_MM).contains(&self.cover_mm)
    }

    /// Additional effective rooting depth, in metres. A fragmented road can
    /// admit roots into the aggregate base as well as the new loose cover.
    pub fn rooting_gain(self) -> f32 {
        self.cover_mm * 0.001 + 0.31 * self.breakup
    }

    /// Oxidation and exposure to sunlight degrade tyres and window seals.
    /// The risk of a missing pane is conditional on frame corrosion, loss of
    /// its gasket and impacts, rather than dissolution of the glass itself.
    fn fittings(&mut self, site: &Site, c: &Cell, climate: Forcing) {
        let light = site.light * (1. - 0.79 * c.tree);
        let rubber_rate = 0.014 + 0.037 * light + 0.015 * climate.warmth;
        self.rubber = unit(self.rubber + (1. - self.rubber) * rubber_rate / MONTHS_PER_YEAR);
        let gasket = unit((self.rubber - 0.28) * 1.6);
        let branches = c.tree * unit((climate.wind - 5.) / 5.).powi(2);
        let risk = 0.0009
            + 0.013 * branches
            + 0.024 * c.metal * gasket
            + gasket * (0.005 + 0.027 * climate.frost * c.wet);
        self.glass = unit(self.glass + (1. - self.glass) * risk / MONTHS_PER_YEAR);
    }

    fn advance(&mut self, site: &Site, c: &Cell, climate: Forcing, first_mm: f32) {
        let pond = unit(c.pool / 18.);
        let rain = unit(climate.rain / 120.);
        let moisture = 0.36 + 0.91 * c.wet + 0.31 * rain + 0.17 * pond + 0.1 * c.litter;
        // The existing five-day finish wear opens defects in the coating.
        let open = 0.08 + 0.92 * unit(c.metal / 0.13);
        let dose = site.salt * moisture * open / MONTHS_PER_YEAR;
        self.loss_mm = penetrate(self.loss_mm, dose, first_mm);
        if site.surface == Surface::Roof && !c.exposed {
            return;
        }

        // Damage measures cracks, not missing pavement. Water, thaw and
        // root action free aggregate only once connected cracks develop.
        let course = match site.surface {
            Surface::Asphalt => 1.,
            Surface::Pavement => 0.83,
            Surface::Tramway => 0.74,
            Surface::Roof => 0.71,
            Surface::Planter | Surface::Garden => 0.,
        };
        let joints = unit((c.damage - 0.25) / 0.75);
        let splitting = 0.0014
            + 0.0024 * c.wet
            + 0.018 * c.wet * climate.frost
            + 0.007 * c.roots
            + 0.001 * pond;
        let mix = 0.67 + 0.66 * sample(site.key ^ 0x3ba);
        let loss = mix * course * joints * splitting / MONTHS_PER_YEAR;
        self.breakup = unit(self.breakup + (1. - self.breakup) * loss);

        // Windblown fines and humified litter are trapped in gaps and low
        // points. Bare, freely draining high spots retain much less.
        let capture = if site.surface.soil() {
            1.
        } else {
            self.breakup + 0.12 * joints
        };
        let trap = 0.72 + 0.48 * (1. - site.low_point) + 0.25 * pond;
        let plants = 0.1 * c.grass + 0.13 * c.scrub + 0.17 * c.litter + 0.09 * c.tree;
        let deposition = (0.047 + plants) * capture * trap;
        let erosion = (0.00034 + 0.0014 * rain * site.low_point * (1. - c.scrub)) * self.cover_mm;
        self.cover_mm =
            (self.cover_mm + (deposition - erosion) / MONTHS_PER_YEAR).clamp(0., MAX_COVER_MM);
    }
}

impl Ruin {
    pub(crate) fn valid(self) -> bool {
        (0. ..=1.).contains(&self.disintegration) && (0. ..=MAX_COVER_MM).contains(&self.burial_mm)
    }

    fn advance(&mut self, c: &Cell, ground: Remains, climate: Forcing, susceptibility: f32) {
        let rate = susceptibility
            * (0.0012 + 0.0021 * c.wet + 0.016 * climate.frost * c.wet + 0.004 * c.roots);
        let freed = (1. - self.disintegration) * rate / MONTHS_PER_YEAR;
        self.disintegration = unit(self.disintegration + freed);
        // Small fragments settle among the stonework. Ground cover at the
        // former roof site starts accumulating only when the bay opens.
        self.burial_mm = (ground.cover_mm + 95. * self.disintegration).min(MAX_COVER_MM);
    }
}

pub(crate) fn advance(map: &District, now: &mut Snapshot, climate: Forcing, sites: &[Site]) {
    let parameter = crate::Parameters::trial(now.trial);
    for (i, ((ground, c), site)) in now
        .remains
        .iter_mut()
        .zip(&now.cells)
        .zip(sites)
        .enumerate()
    {
        let stratified = now.version >= crate::STRATA;
        let first = if stratified {
            MARINE_MM * parameter.steel
        } else {
            MARINE_MM
        };
        if stratified {
            let bed = &now.land.bed[i];
            // Oxygen limitation beneath dense deposits and exposed salt
            // spray affect section loss independently of the enamel finish.
            let moisture = 0.36
                + 0.91 * c.wet
                + 0.31 * unit(climate.rain / 120.)
                + 0.17 * unit(c.pool / 18.)
                + 0.1 * c.litter;
            let open = 0.08 + 0.92 * unit(c.metal / 0.13);
            let oxygen = 1. - 0.62 * unit(bed.thickness() / 0.45) * bed.packing;
            ground.dose_years += site.salt * moisture * open * oxygen / 12.;
        }
        ground.advance(
            site,
            c,
            climate,
            if now.version >= 6 { first } else { LEGACY_MM },
        );
        if stratified {
            // Finite long-term alternatives bracket the extrapolation
            // beyond the exposure tests. This is material penetration.
            let t = ground.dose_years;
            let knee = t.min(20.);
            let beyond = (t - 20.).max(0.);
            let exponent = if now.trial == 3 {
                0.53
            } else if now.trial == 4 {
                1.0
            } else {
                0.76
            };
            ground.loss_mm = first
                * (knee.sqrt()
                    + 20_f32.sqrt() / (2. * exponent) * ((1. + beyond / 20.).powf(exponent) - 1.));
            if site.surface.road() || site.surface == Surface::Pavement {
                let b = &now.land.bed[i];
                let pressure =
                    unit(b.thickness() / 0.4) + unit(b.sag_m * 2.) + unit(b.heave_m / 0.12);
                ground.breakup =
                    unit(ground.breakup + (1. - ground.breakup) * pressure * c.damage * 0.00048);
            }
        }
        if now.version >= crate::STORM_VERSION {
            ground.fittings(site, c, climate);
        }
    }
    for (id, lot) in map.lots.iter().enumerate() {
        for (k, ruin) in now.ruins[id].iter_mut().enumerate() {
            if now.buildings[id][k].levels == 0 {
                let i = lot.roof[k];
                let mortar = 0.79 + 0.64 * sample(lot.key ^ 0x717 ^ k as u64);
                ruin.advance(&now.cells[i], now.remains[i], climate, mortar);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CELLS, DEFAULT_SEED, index, storage, water};

    #[test]
    fn an_open_sky_weathers_seals_and_corroded_frames_lose_glass() {
        let base = District::new(DEFAULT_SEED).sites[0];
        let run = |light, metal| {
            let mut r = Remains::default();
            for _ in 0..360 {
                r.fittings(
                    &Site { light, ..base },
                    &Cell {
                        metal,
                        ..Default::default()
                    },
                    Forcing::default(),
                );
            }
            r
        };
        let shade = run(0.15, 0.);
        let sun = run(1., 0.);
        let salt = run(1., 0.9);
        assert!(sun.rubber > shade.rubber && sun.glass > shade.glass);
        assert_eq!(sun.rubber, salt.rubber);
        assert!(sun.glass < salt.glass && salt.valid());
    }

    #[test]
    fn marine_reference_matches_field_scale_across_monthly_steps() {
        let after_year = (0..12).fold(0., |d, _| penetrate(d, 1. / 12., MARINE_MM));
        assert!((after_year - 0.07755).abs() < 1e-6);
        let after_century = (0..1200).fold(0., |d, _| penetrate(d, 1. / 12., MARINE_MM));
        assert!((penetrate(0., 100., MARINE_MM) - after_century).abs() < 1e-4);
    }

    #[test]
    fn penetration_preserves_depth_when_partitioning_across_the_knee() {
        let mut depth = 0.;
        for _ in 0..1200 {
            depth = penetrate(depth, 1. / 12., LEGACY_MM);
        }
        let century = penetrate(0., 100., LEGACY_MM);
        assert!((century - depth).abs() < 0.0001);
        assert!((penetrate(0., 1., LEGACY_MM) - 0.075).abs() < 1e-6);
        assert!((penetrate(0., 4., LEGACY_MM) - 0.150).abs() < 1e-6);
        assert!(penetrate(century, 1., LEGACY_MM) - century < 0.01);
    }

    #[test]
    fn mechanisms_respond_independently_to_the_same_elapsed_time() {
        let map = District::new(DEFAULT_SEED);
        let site = map.sites[index(0., 0.)];
        let test = |salt, wet, frost, roots, damage| {
            let mut r = Remains::default();
            let mut ruin = Ruin::default();
            let c = Cell {
                wet,
                roots,
                damage,
                metal: 0.6,
                litter: 0.5,
                ..Default::default()
            };
            let climate = Forcing {
                frost,
                ..Default::default()
            };
            for _ in 0..600 {
                r.advance(&Site { salt, ..site }, &c, climate, MARINE_MM);
                ruin.advance(&c, r, climate, 1.);
            }
            (r, ruin)
        };
        let (dry, _) = test(1., 0., 0., 0., 1.);
        let (wet, masonry) = test(1., 0.8, 0., 0., 1.);
        let (salt, _) = test(1.25, 0.8, 0., 0., 1.);
        let (frozen, spalled) = test(1., 0.8, 0.3, 0., 1.);
        let (rooted, cracked) = test(1., 0.8, 0.3, 0.6, 1.);
        let (intact, _) = test(1., 0.8, 0.3, 0.6, 0.);
        assert!(dry.loss_mm < wet.loss_mm && wet.loss_mm < salt.loss_mm);
        assert_eq!(wet.breakup, salt.breakup);
        assert_eq!(intact.breakup, 0.);
        assert!(dry.breakup < wet.breakup && wet.breakup < frozen.breakup);
        assert!(frozen.breakup < rooted.breakup && frozen.cover_mm < rooted.cover_mm);
        assert!(masonry.disintegration < spalled.disintegration);
        assert!(spalled.burial_mm < cracked.burial_mm);
        assert!(rooted.rooting_gain() > frozen.rooting_gain());
    }

    #[test]
    fn fragmentation_admits_more_water_and_preserves_the_water_budget() {
        let map = District::new(DEFAULT_SEED);
        let i = index(0., 0.);
        let soak = |breakup| {
            let mut state = Snapshot::fresh(&map);
            state.cells[i].damage = 1.;
            state.remains[i].breakup = breakup;
            let before = storage(&state.cells);
            let b = water::route(
                &map.sites,
                &mut state.cells,
                Forcing {
                    rain: 37.,
                    ..Default::default()
                },
                &mut vec![0.; CELLS],
                Some(&state.remains),
            );
            let balance = before + b.rain - b.evaporated - b.exported - storage(&state.cells);
            assert!(balance.abs() / (CELLS as f64) < 1e-5);
            state.cells[i].soil
        };
        assert!(soak(1.) > soak(0.));
    }
}
