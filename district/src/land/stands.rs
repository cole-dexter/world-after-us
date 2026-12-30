//! One leading tree per site. The seed bank and ground cover still compete
//! on the common 4 m grid. Diameters and dead logs have a separate lifetime.
use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Cause {
    #[default]
    None,
    Wind,
    Decline,
    Salt,
    Drowning,
    Impact,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stand {
    /// Diameter at 1.3 m above the ground, centimetres.
    pub dbh_cm: f32,
    /// Radius toward west, east, north and south competitors, metres.
    pub crown: [f32; 4],
    pub injury: f32,
    pub anoxia: f32,
    pub thermal: f32,
    /// Month of the most recent death, independent of its successor.
    pub died: u32,
    pub cause: Cause,
    pub log_species: Species,
    pub log_heading: f32,
    pub log_dbh_cm: f32,
    pub log_m: f32,
    pub upright: bool,
    pub wood_kg: f32,
    pub initial_kg: f32,
    pub chips_kg: f32,
}

/// Mean radial reach before directional competition. Diameters in cm,
/// distances in metres. For the first three taxa see scripts/crown_fit.py.
/// The maple radius retained its prior relation. Species without a field fit
/// use the same generic relation. Small stems approach zero continuously.
fn crown_radius(sp: Species, dbh: f32) -> f32 {
    match sp {
        Species::Oak => 9. * (1. - (-0.015 * dbh).exp()),
        Species::Pine => 8.8405 * (1. - (-0.008 * dbh).exp()),
        _ => (0.17 + 0.11 * dbh).min(5.6) * unit(dbh / 2.5),
    }
}

/// Median crown base height / leader height in the same plot sample.
/// Birch and willow have insufficient matching records and use proxies.
pub fn crown_base(sp: Species) -> f32 {
    [0.5205, 0.4885, 0.6557, 0.47, 0.38][sp as usize]
}

impl Stand {
    pub(crate) fn from_cell(c: &Cell, sp: Species) -> Self {
        let dbh_cm = c.tree * 36.;
        Self {
            dbh_cm,
            crown: [crown_radius(sp, dbh_cm) * 1.18; 4],
            thermal: 0.54,
            ..Self::default()
        }
    }
    pub fn valid(&self, seconds: u64) -> bool {
        (0.0..=200.).contains(&self.dbh_cm)
            && self.crown.iter().all(|x| (0.0..=16.).contains(x))
            && [self.injury, self.anoxia, self.thermal]
                .iter()
                .all(|x| (0.0..=1.).contains(x))
            && u64::from(self.died) <= seconds / MONTH
            && (-7.0..=7.).contains(&self.log_heading)
            && (0.0..=200.).contains(&self.log_dbh_cm)
            && (0.0..=80.).contains(&self.log_m)
            && (0.0..=80000.).contains(&self.initial_kg)
            && (0.0..=self.initial_kg).contains(&self.wood_kg)
            && (0.0..=400000.).contains(&self.chips_kg)
    }
    pub fn basal_area_m2(&self) -> f32 {
        std::f32::consts::PI * (self.dbh_cm * 0.005).powi(2)
    }
    pub fn height_m(&self, sp: Species) -> f32 {
        // Plot-held-out errors supported replacing the maple and pine
        // curves. The prior oak height did equally well on HF339.
        let (a, k) = match sp {
            Species::Oak => (29., 0.039),
            Species::Maple => (25.195, 0.060),
            Species::Pine => (29.4392, 0.0365),
            Species::Birch => (23., 0.039),
            Species::Willow => (21., 0.039),
        };
        if self.dbh_cm <= 0. {
            0.
        } else {
            1.3 + a * (1. - (-k * self.dbh_cm).exp())
        }
    }

    /// Jenkins et al. broad US group regression for aboveground dry kg.
    /// Small stems taper continuously from its 2.5 cm lower threshold.
    pub fn biomass_kg(&self, sp: Species) -> f32 {
        let (a, b) = [
            (-2.0127, 2.4342),
            (-1.9123, 2.3651),
            (-2.5356, 2.4349),
            (-1.9123, 2.3651),
            (-2.2094, 2.3867),
        ][sp as usize];
        (a + b * self.dbh_cm.max(2.5).ln()).exp() * unit(self.dbh_cm / 2.5).powi(2)
    }
    pub fn injury(&mut self, joules: f32) {
        let toughness = 1200. + 18. * self.dbh_cm.powi(2);
        self.injury = unit(self.injury + joules.max(0.) / toughness);
    }
    fn die(&mut self, sp: Species, cause: Cause, key: u64, month: u32, bearing: Option<f32>) {
        self.died = month;
        self.cause = cause;
        self.chips_kg += self.wood_kg;
        self.initial_kg = self.biomass_kg(sp) * 0.82;
        self.wood_kg = self.initial_kg;
        self.log_species = sp;
        self.log_m = self.height_m(sp) * 0.84;
        self.log_dbh_cm = self.dbh_cm;
        self.log_heading = if let Some(deg) = bearing {
            crate::downwind_radians(deg) + (sample(key ^ 84) - 0.5) * 0.46
        } else {
            (sample(key ^ 84) - 0.5) * std::f32::consts::TAU
        };
        self.log_heading = self.log_heading.sin().atan2(self.log_heading.cos());
        self.upright = cause != Cause::Wind && cause != Cause::Impact && sample(key ^ 683) < 0.66;
        self.dbh_cm = 0.;
        self.crown = [0.; 4];
        self.injury = 0.;
    }
}

impl Bed {
    fn decompose(&mut self, c: &mut Cell, met: Forcing, modifier: f32, key: u64) {
        let s = &mut self.stand;
        let rain = unit(met.rain / 115.);
        s.thermal += (met.warmth - s.thermal) * 0.34;
        let moisture = unit(c.wet * 1.45 + rain * 0.27) * (1. - 0.69 * s.anoxia);
        let oxygen = 1. - 0.68 * s.anoxia;
        let warmth = 2_f32.powf((s.thermal - 0.58) * 2.1);
        self.fungi = unit(
            self.fungi
                + (unit(1.4 * moisture * warmth) * (1. - 0.54 * self.brine) - self.fungi) * 0.09,
        );
        let respiration = (0.11 + 0.89 * self.fungi) * oxygen * warmth * modifier;
        if s.upright && sample(key ^ 893) < (0.024 + 0.14 * self.fungi + 0.008 * met.wind) / 12. {
            s.upright = false;
        }
        let standing = if s.upright { 0.37 } else { 1. };
        let log = s.wood_kg * unit(0.069 * respiration * standing / 12.);
        let small = s.chips_kg * unit(0.18 * respiration / 12.);
        s.wood_kg -= log;
        s.chips_kg -= small;
        // Some of the carbon leaves the model as respired CO2. Foliar
        // litter and root inputs are proxies, not closed carbon accounts.
        let deposited = 0.032 * c.grass + 0.037 * c.scrub + 0.043 * c.tree + 0.024 * c.roots;
        self.detritus = (self.detritus
            + deposited
            + 0.046 * self.marsh.cover()
            + 0.44 * (log + small) / AREA_M2)
            .min(140.);
        let fragment = self.detritus * unit(0.83 * respiration / 12.);
        self.detritus -= fragment;
        let respired = self.humus * unit(0.024 * respiration / 12.);
        self.humus = (self.humus - respired + 0.26 * fragment).min(90.);
        let demand = (c.tree * 0.42 + c.scrub * 0.16 + c.grass * 0.14 + self.marsh.cover() * 0.15)
            * met.growing;
        let leach = 0.003 + 0.018 * rain + 0.01 * s.anoxia;
        let available = self.nitrogen * (1. - leach) + 0.038 + 4.9 * fragment + 2.7 * respired;
        self.nitrogen = (available - demand).clamp(0., 160.);
        c.litter = unit(c.litter + fragment * 0.14);
    }
}

/// Stand loss in a monthly extreme, not an hourly or annual rate.
/// Approximate wind pressure from squared speed. Apply a smooth tail above
/// ordinary gusts. A wet root plate or an existing wound lowers resistance.
fn wind_risk(gust: f32, dbh: f32, standing: f32, injury: f32) -> f32 {
    let onset = 22. - 3. * standing - 3. * injury;
    let gust_load = unit((gust * gust - onset * onset) / (37. * 37. - onset * onset));
    0.13 * gust_load.powi(2) * unit(dbh / 28.) * (1. + 0.8 * standing + injury)
}

pub(crate) fn forest_month(
    map: &District,
    state: &mut Snapshot,
    old: &[Cell],
    met: Forcing,
    p: Parameters,
) {
    let month = (state.seconds / MONTH) as u32;
    let mut gust = (met.wind * 1.55, None);
    if state.climate == Climate::Hourly {
        // A 1.55 factor on a maximum observed sustained wind would invent
        // gusts larger than any station report, month after month.
        gust.0 = met.wind;
        for t in (state.seconds - MONTH..state.seconds).step_by(3600) {
            let obs = Station::at(t);
            let speed = obs.gust_ms.or(obs.wind_ms).unwrap_or_default();
            if speed >= gust.0 {
                gust = (speed, obs.direction_deg);
            }
        }
    }
    let mut impacts = Vec::new();
    for (i, site) in map.sites.iter().enumerate() {
        let c = &mut state.cells[i];
        if site.lot.is_some() && !c.exposed {
            continue;
        }
        let key = hash(site.key ^ u64::from(month).wrapping_mul(13_044_713));
        let bed = &mut state.land.bed[i];
        bed.decompose(c, met, p.rot, key);
        let sp = old[i].species(site);
        let soil = unit(c.groundwater / AQUIFER_MM);
        let standing = unit(0.66 * unit(c.pool / 20.) + bed.sea_hours / 56. + 0.40 * soil);
        let s = &mut bed.stand;
        s.anoxia = unit(s.anoxia + (standing - s.anoxia) * 0.23);
        let salt = bed.brine;
        if salt > 0.02 || s.anoxia > 0.45 {
            c.scrub *= 1. - 0.14 * salt - 0.032 * s.anoxia;
            c.grass *= 1. - 0.055 * salt - 0.016 * s.anoxia;
            c.seeds *= 1. - 0.11 * salt;
        }
        if old[i].tree == 0. {
            if c.tree > 0. {
                if salt > 0.24 || s.anoxia > 0.86 || bed.nitrogen < 0.02 {
                    c.tree = 0.;
                    c.age = 0.;
                } else {
                    s.dbh_cm = 0.25;
                    s.crown = [0.14; 4];
                }
            }
            continue;
        }
        let tolerance = [0.27, 0.40, 0.19, 0.34, 0.78][sp as usize];
        let flood = unit((s.anoxia - tolerance) * 1.65);
        let hazard = wind_risk(gust.0, s.dbh_cm, standing, s.injury);
        let cause = if s.injury > 0.86 || sample(key ^ 381) < s.injury.powi(2) * 0.18 {
            Cause::Impact
        } else if sample(key ^ 303) < salt.powi(2) * 0.28 {
            Cause::Salt
        } else if sample(key ^ 517) < flood.powi(2) * 0.048 {
            Cause::Drowning
        } else if sample(key ^ 258) < hazard {
            Cause::Wind
        } else if c.tree <= 0. {
            Cause::Decline
        } else {
            Cause::None
        };
        if cause != Cause::None {
            if c.tree > 0. {
                c.cohort.deadwood = unit(c.cohort.deadwood + 0.85 * c.tree);
                c.litter = unit(c.litter + 0.17 * c.tree);
                c.cohort.disease = 0.;
                c.tree = 0.;
                c.age = 0.;
            }
            s.die(
                sp,
                cause,
                key,
                month,
                if cause == Cause::Wind { gust.1 } else { None },
            );
            if !s.upright && s.log_m > 4. && s.wood_kg > 20. {
                let [x, z] = center(i);
                let travel = (s.log_m * 0.65).min(12.);
                let target = index(
                    x + travel * s.log_heading.cos(),
                    z + travel * s.log_heading.sin(),
                );
                if target != i {
                    impacts.push((target, s.wood_kg * 9.81 * s.log_m * 0.13));
                }
            }
            continue;
        }
        let mut competition = 0.;
        let radial = crown_radius(sp, s.dbh_cm);
        let potential = 0.51 + 0.40 * unit(bed.nitrogen / 7.) + 0.09 * unit(bed.humus / 2.);
        for (dir, &n) in site.neighbors.iter().enumerate() {
            let next = if n == i { 0. } else { old[n].tree };
            let wall = map.sites[n].lot.is_some() && !old[n].exposed;
            let shade = if wall { 0.93 } else { unit(next * 1.2) };
            competition += shade * 0.25;
            // The fit represents forest-grown trees. Release into an
            // opening and compression against a neighbour are scenarios.
            let target = radial * (1.24 - 0.54 * shade) * (1. - 0.37 * s.injury);
            s.crown[dir] += (target - s.crown[dir]) * 0.105;
        }
        let health = unit(
            (1. - 0.82 * salt)
                * (1. - 0.75 * flood)
                * (1. - s.injury)
                * potential
                * (1. - 0.65 * c.cohort.disease),
        );
        let species_rate = [0.65, 0.68, 0.79, 0.77, 0.97][sp as usize];
        let max = [111., 89., 89., 49., 76.][sp as usize];
        let increment = species_rate
            * met.growing
            * health
            * unit(c.wet * 2.9 + 0.16)
            * (1. - 0.53 * competition)
            * unit(1. - s.dbh_cm / max)
            * p.crown;
        // Potential is per *year*. The temperature envelope already
        // removes dormant months. Express an average season in equivalent
        // months at full growth, avoiding a second winter discount.
        s.dbh_cm += increment / 4.8;
        s.injury *= 0.967;
        let gain = (c.tree - old[i].tree).max(0.);
        c.tree = unit(c.tree - gain * (1. - health) - 0.006 * c.tree * (flood + salt + s.injury));
        if c.tree == 0. {
            s.die(sp, Cause::Decline, key, month, None);
        }
    }
    for (i, joules) in impacts {
        if state.cells[i].tree > 0. {
            state.land.bed[i].stand.injury(joules);
        }
        state.cells[i].damage = unit(state.cells[i].damage + 0.015 * unit(joules / 6400.));
        state.remains[i].glass = unit(state.remains[i].glass + 0.22 * unit(joules / 8700.));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn storm_loading_distinguishes_speed_size_and_root_support() {
        assert_eq!(wind_risk(15., 34., 1., 0.), 0.);
        assert!(wind_risk(29., 34., 0., 0.) > wind_risk(21., 34., 0., 0.));
        assert!(wind_risk(26., 12., 1., 0.) > wind_risk(26., 12., 0., 0.));
        assert!(wind_risk(32., 6., 0., 0.) < wind_risk(32., 42., 0., 0.));
        assert!(wind_risk(42., 44., 1., 1.) < 1.);
    }

    #[test]
    fn plot_curves_use_centimetres_and_retain_plausible_asymptotes() {
        for (sp, height, radius) in [
            (Species::Oak, 21.299, 3.261),
            (Species::Maple, 22.330, 3.47),
            (Species::Pine, 20.885, 1.886),
        ] {
            let s = Stand {
                dbh_cm: 30.,
                ..Default::default()
            };
            assert!(
                (s.height_m(sp) - height).abs() < 0.02,
                "{sp:?} {}",
                s.height_m(sp)
            );
            assert!((crown_radius(sp, s.dbh_cm) - radius).abs() < 0.01);
            assert_eq!(crown_radius(sp, 0.), 0.);
            assert!(crown_radius(sp, 160.) < 9.);
        }
    }
    #[test]
    fn biomass_and_basal_area_have_physical_units() {
        let mut s = Stand {
            dbh_cm: 30.,
            ..Stand::default()
        };
        assert!((s.basal_area_m2() - 0.070686).abs() < 0.00001);
        let mass = s.biomass_kg(Species::Oak);
        assert!((400.0..750.).contains(&mass));
        s.dbh_cm *= 2.;
        assert!(s.biomass_kg(Species::Oak) > mass * 4.);
    }
    #[test]
    fn a_struck_tree_records_wood_mass_and_successors_do_not_reset_it() {
        let map = District::new(DEFAULT_SEED);
        let mut now = Snapshot::fresh(&map);
        let i = now.cells.iter().position(|c| c.tree > 0.).unwrap();
        let before = now.cells.clone();
        now.land.bed[i].stand.injury(1.0e6);
        now.seconds = MONTH;
        forest_month(
            &map,
            &mut now,
            &before,
            Forcing::default(),
            Parameters::trial(0),
        );
        let s = now.land.bed[i].stand;
        assert_eq!(s.cause, Cause::Impact);
        assert!(s.wood_kg > 0. && now.cells[i].tree == 0.);
        let old = now.cells.clone();
        now.cells[i].tree = 0.08;
        now.seconds += MONTH;
        forest_month(
            &map,
            &mut now,
            &old,
            Forcing::default(),
            Parameters::trial(0),
        );
        assert!(now.land.bed[i].stand.wood_kg < s.wood_kg);
        assert_eq!(now.land.bed[i].stand.died, 1);
    }
}
