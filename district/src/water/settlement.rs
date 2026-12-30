//! Bulk snow settlement for the Hourly coast. The water balance owns
//! SWE. Density only sets depth and cannot add or remove a millimetre.
//! Reduced from the fresh density and first two settling terms of the
//! CLM5 snow technical note §§2.8.1, 2.8.6 (see docs/SNOW.md).
use super::Cell;

impl Cell {
    /// Undrifted thickness before the visual safety cap on the street.
    pub fn snow_depth_mm(&self) -> f32 {
        let density = self.cycle.snow_density_kg_m3;
        if density > 0. {
            self.snow * 1_000. / density
        } else {
            // Preserve the 3:1 conversion for legacy and daily climates.
            self.snow * 3.
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Settlement {
    fresh: f32,
    crush: f32,
    gravity: f32,
}

impl Settlement {
    pub(super) fn at(temp_c: f32, wind_ms: f32) -> Self {
        let x = (temp_c + 15.).clamp(0., 17.);
        let thermal = if temp_c <= -15. {
            -temp_c * (3.833 + 0.0333 * temp_c)
        } else {
            50. + 1.7 * x * x.sqrt()
        };
        let wind = if wind_ms > 0.1 {
            266.861 * (0.5 + 0.5 * (wind_ms / 5.).tanh()).powf(8.8)
        } else {
            0.
        };
        // Mid-event air temperature capped at melting is a proxy for
        // layer temperature. One layer sees half its weight. We keep
        // the dry viscosity (f1=1, f2=4), without liquid retention.
        let t = temp_c.min(0.);
        Self {
            fresh: (thermal + wind).clamp(50., 450.),
            crush: 2.777e-6 * (0.04 * t).exp(),
            gravity: 0.5 * 450. / (4. * 7.62237e6) * (0.1 * t).exp(),
        }
    }

    /// Merge surviving old and new thicknesses. Old snow keeps its
    /// density through mass loss. Assume uniform arrival during a pulse,
    /// and treat branch shedding as new. Ignore drifting and refreezing.
    pub(super) fn apply(self, old_density: f32, old: f32, swe: f32, hours: f32) -> f32 {
        if swe <= 0. {
            return 0.;
        }
        let older = (old / swe).clamp(0., 1.);
        let prior = if old_density > 0. {
            old_density
        } else {
            1_000. / 3.
        };
        let mut rho = 1. / (older / prior + (1. - older) / self.fresh);
        let residence = hours * 0.5 * (1. + older);
        // Positive update at a maximum of six hours between changes
        // of viscosity. Clamp dry seasonal density before the firn range.
        let steps = (residence / 6.).ceil().max(1.) as u32;
        let dt = residence * 3600. / steps as f32;
        for _ in 0..steps {
            let metamorphism = self.crush * (-0.046 * (rho - 175.).max(0.)).exp();
            let load = self.gravity * swe / rho * (-0.023 * rho).exp();
            rho *= 1. + (metamorphism + load) * dt;
            rho = rho.clamp(50., 550.);
        }
        rho
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shallow_snow_and_legacy_conversion_do_not_create_mass() {
        let mut c = Cell {
            snow: 31.,
            ..Default::default()
        };
        assert_eq!(c.snow_depth_mm(), 93.);
        let cold = Settlement::at(-8., 0.);
        let new = cold.apply(0., 0., c.snow, 1.);
        c.cycle.snow_density_kg_m3 = new;
        let h = c.snow_depth_mm();
        assert!(h > 250.);
        c.cycle.snow_density_kg_m3 = cold.apply(new, 31., 31., 48.);
        assert!(c.snow_depth_mm() < h);
        assert_eq!(c.snow, 31.);
        assert_eq!(cold.apply(new, 0., 0., 0.), 0.);
        // At zero time the two layer volumes add, even if their
        // water-equivalent masses differ.
        let mixed = cold.apply(287., 15., 20., 0.);
        assert!((20. / mixed - 15. / 287. - 5. / cold.fresh).abs() < 1e-6);
    }

    #[test]
    fn wind_warmth_and_overburden_densify_the_pack() {
        let calm = Settlement::at(-5., 1.);
        let gust = Settlement::at(-5., 8.);
        let warm = Settlement::at(0., 1.);
        assert!(gust.fresh > calm.fresh && warm.fresh > calm.fresh);
        let thin = calm.apply(145., 15., 15., 72.);
        assert!(warm.apply(145., 15., 15., 72.) > thin);
        assert!(calm.apply(145., 70., 70., 72.) > thin);
        for t in [-70., -20., -15., 0., 60.] {
            for v in [0., 0.1, 10., 100.] {
                let layer = Settlement::at(t, v);
                for swe in [0.00001, 2., 70., 500., crate::SNOW_MM] {
                    let density = layer.apply(0., 0., swe, 120.);
                    assert!((50. ..=550.).contains(&density));
                }
            }
        }
    }
}
