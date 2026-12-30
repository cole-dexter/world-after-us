//! Tidal meadow. Cover is a fraction of one site, deposition and scour
//! are equivalent bed thicknesses. This open boundary is deliberately
//! separate from the closed ledger for material shed by buildings.
use super::*;

#[derive(Debug, Default, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Marsh {
    pub tall: f32,
    pub short: f32,
    /// Growing-season-weighted fraction of time reached by the tide.
    pub hydroperiod: f32,
    /// Actual connected hours since the last completed month.
    pub hours: f32,
    pub imported_mm: f64,
    pub exported_mm: f64,
    pub sediment_mm: f64,
}

impl Marsh {
    pub fn cover(self) -> f32 {
        self.tall + self.short
    }
    pub fn soil_m(self) -> f32 {
        (self.sediment_mm * 0.001) as f32
    }
    pub fn shelter(self) -> f32 {
        1. - 0.68 * self.tall - 0.37 * self.short
    }
    pub fn empty(&self) -> bool {
        *self == Self::default()
    }

    pub(super) fn valid(self, time: u64) -> bool {
        let elapsed = ((time % MONTH) / STEP) as f32 * 120.;
        let maximum = (time / MONTH) as f64 * 0.51;
        [self.tall, self.short, self.cover(), self.hydroperiod]
            .into_iter()
            .all(|v| (0. ..=1.).contains(&v))
            && (0. ..=elapsed + 0.001).contains(&self.hours)
            && [self.imported_mm, self.exported_mm, self.sediment_mm]
                .into_iter()
                .all(|v| (0. ..=maximum).contains(&v))
            && (self.imported_mm - self.exported_mm - self.sediment_mm).abs() < 1e-7
    }

    fn month(&mut self, env: Exposure, nearby: [f32; 2]) {
        let wet = unit(std::mem::take(&mut self.hours) / 720.);
        let Exposure {
            season,
            wind,
            light,
            bed,
            salt,
            supply,
            reach,
        } = env;
        self.hydroperiod += (wet - self.hydroperiod) * (0.018 + 0.147 * season);
        // Plum Island growing-season observations anchor the centres.
        // The widths, rates and neighbour coefficients are assumptions.
        let h = self.hydroperiod;
        let fit = |peak: f32, limit: f32| {
            let width = if h <= peak { peak } else { limit - peak };
            unit(1. - ((h - peak) / width).powi(2))
        };
        let seed = 0.021 * unit(wet * 8.) * unit(h * 30. - 0.6) * unit(salt * 3.);
        let free = (1. - self.cover()) * season * light * bed;
        let spread = |area: f32, other: f32, q: f32| {
            area * (1. - 0.006 - 0.27 * (1. - q * light).powi(2))
                + free * q * (seed + 0.115 * other + 0.39 * area)
        };
        self.tall = unit(spread(self.tall, nearby[0], fit(0.35, 0.61)));
        self.short = unit(spread(self.short, nearby[1], fit(0.12, 0.265))).min(1. - self.tall);

        // Normalise to 2.8 mm/year for a closed sward at reference
        // flooding and supply. Bed rise then affects the next spill search.
        let trap = 0.085 + 0.915 * self.cover();
        let gain = f64::from((2.8 / 12.) * (wet / 0.16).min(1.15) * trap * supply);
        let scour = wet * (0.023 + 0.34 * unit(wind / 13.)) * (1. - 0.95 * self.cover())
            / (1. + reach * 0.012);
        let loss = self.sediment_mm.min(f64::from(scour));
        self.imported_mm += gain;
        self.exported_mm += loss;
        self.sediment_mm = self.sediment_mm - loss + gain;
    }
}

struct Exposure {
    season: f32,
    wind: f32,
    light: f32,
    bed: f32,
    salt: f32,
    supply: f32,
    reach: f32,
}

pub(crate) fn marsh_month(
    sites: &[Site],
    now: &mut Snapshot,
    met: Forcing,
    p: Parameters,
    prior: &mut [[f64; 3]],
) {
    // Reuse the transport buffer before the mineral pass clears it.
    for (dest, b) in prior.iter_mut().zip(&now.land.bed) {
        *dest = [f64::from(b.marsh.tall), f64::from(b.marsh.short), 0.];
    }
    for (i, b) in now.land.bed.iter_mut().enumerate() {
        if b.marsh.hours == 0. && b.marsh.hydroperiod == 0. && b.marsh.cover() == 0. {
            continue;
        }
        let s = &sites[i];
        let c = &now.cells[i];
        let r = &now.remains[i];
        let mut near = [0.; 2];
        for n in s.neighbors {
            near[0] += 0.25 * prior[n][0] as f32;
            near[1] += 0.25 * prior[n][1] as f32;
        }
        let bed = if s.surface.soil() {
            1.
        } else {
            unit(
                0.61 * r.breakup
                    + 0.23 * c.damage
                    + (r.cover_mm + b.marsh.sediment_mm as f32) / 95.,
            )
        };
        let gaps = s
            .canopy
            .iter()
            .fold(1., |open, cover| open * (1. - 0.8 * cover));
        let env = Exposure {
            season: unit(met.growing),
            wind: met.wind,
            light: unit(s.light * gaps * (1. - 0.57 * c.scrub)),
            bed,
            salt: b.brine,
            supply: p.supply * (0.74 + 0.52 * sample(s.key ^ 0xa67d)),
            reach: HALF_X - center(i)[0],
        };
        b.marsh.month(env, near);
    }
}

impl Land {
    /// Tall and short grass in m², tidal input, export and net bed volume in m³.
    pub fn meadow(&self) -> [f64; 5] {
        let mut sums = [0.; 5];
        for b in &self.bed {
            let m = b.marsh;
            let a = f64::from(AREA_M2);
            sums[0] += f64::from(m.tall) * a;
            sums[1] += f64::from(m.short) * a;
            sums[2] += m.imported_mm * a * 0.001;
            sums[3] += m.exported_mm * a * 0.001;
            sums[4] += m.sediment_mm * a * 0.001;
        }
        sums
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn run(m: &mut Marsh, fraction: f32, months: u64, supply: f32) {
        for _ in 0..months {
            m.hours = fraction * 720.;
            m.month(
                Exposure {
                    season: 0.62,
                    wind: 5.,
                    light: 1.,
                    bed: 1.,
                    salt: 0.89,
                    supply,
                    reach: 16.,
                },
                [m.tall, m.short],
            );
        }
    }

    #[test]
    fn a_surge_does_not_make_a_meadow_and_prolonged_drowning_kills_it() {
        let mut m = Marsh::default();
        run(&mut m, 0.12, 1, 1.);
        run(&mut m, 0., 36, 1.);
        assert_eq!(m.cover(), 0.);
        run(&mut m, 0.35, 180, 1.);
        assert!(m.tall > 0.86 && m.short < 0.01 && m.shelter() < 0.45);
        let soil = m.soil_m();
        run(&mut m, 0.96, 120, 1.);
        assert!(m.cover() < 0.001 && m.soil_m() < soil);
        assert!(m.valid(30 * YEAR));
        let mut high = Marsh::default();
        run(&mut high, 0.12, 180, 1.);
        assert!(high.short > 0.83 && high.short > high.tall * 10.);
        run(&mut high, 0., 120, 1.);
        assert!(high.cover() < 0.001);
    }

    #[test]
    fn reference_marker_horizon_and_bracketed_supply() {
        // Controlled 17-year reference plot, independent of evolving elevation.
        let rates = [0.5, 1., 1.5].map(|s| {
            let mut m = Marsh::default();
            run(&mut m, 0.35, 120, s);
            let initial = m.sediment_mm;
            run(&mut m, 0.35, 17 * 12, s);
            assert!(m.valid(27 * YEAR));
            (m.sediment_mm - initial) / 17.
        });
        eprintln!("17-year plot, low / reference / high mm per year {rates:?}");
        assert!(rates[0] < rates[1] && rates[1] < rates[2]);
        assert!((1.4..=4.2).contains(&rates[1]));
    }
}
