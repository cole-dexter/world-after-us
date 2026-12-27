mod cycle;
mod settlement;
pub use cycle::{Cycle, leaf_storage};
mod storm;
pub use storm::*;

use crate::{Cell, District, Forcing, Site, Surface, unit};
use serde::{Deserialize, Serialize};

pub const SOIL_MM: f32 = 85.;
/// Specific yield of 0.15 over a 0.8 m perched layer.
pub const AQUIFER_MM: f32 = 120.;
pub const POOL_MM: f32 = 64.;
/// Defensive store ceiling far above this district's modeled winter accumulations.
pub const SNOW_MM: f32 = 4096.;

#[derive(Default, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Budget {
    /// External inputs in mm summed across sites.
    pub rain: f64,
    /// Marine transfer into active inland stores, summed site mm.
    #[serde(default)]
    pub marine_in: f64,
    pub snowfall: f64,
    /// Internal transfer from the snow store to liquid water.
    pub melt: f64,
    pub evaporated: f64,
    pub exported: f64,
    /// Dry fines exported past the storage ceiling, equivalent mm.
    pub sediment_exported: f64,
    /// Internal transfers and components of evaporation, summed site mm.
    pub intercepted: f64,
    pub canopy_evaporation: f64,
    pub drip: f64,
    pub basement_inflow: f64,
    /// Part of basement inflow caused by surcharged inlets.
    pub backflow: f64,
    /// Dry weight in kg district-wide. Shed is the source, humified and
    /// exported are sinks. Washed, caught and flushed are diagnostic flows.
    pub shed_kg: f64,
    pub humified_kg: f64,
    pub exported_kg: f64,
    pub washed_kg: f64,
    pub caught_kg: f64,
    pub flushed_kg: f64,
}

pub fn storage(cells: &[Cell]) -> f64 {
    cells
        .iter()
        .map(|c| {
            f64::from(c.soil)
                + f64::from(c.pool)
                + f64::from(c.snow)
                + f64::from(c.groundwater)
                + f64::from(c.cycle.canopy_mm)
                + f64::from(c.cycle.branch_snow_mm)
                + f64::from(c.cycle.basement_mm)
        })
        .sum()
}

/// Equal-area cells. A transfer enters the recipient only after every donor has
/// been evaluated. This avoids a direction-dependent cascade in a single tick.
pub fn water_step(
    district: &District,
    cells: &mut [Cell],
    met: Forcing,
    incoming: &mut [f32],
) -> Budget {
    route(&district.sites, cells, met, incoming, None)
}

pub(crate) fn route(
    sites: &[Site],
    cells: &mut [Cell],
    met: Forcing,
    incoming: &mut [f32],
    remains: Option<&[crate::Remains]>,
) -> Budget {
    let mut b = Budget {
        rain: f64::from(met.rain) * cells.len() as f64,
        snowfall: f64::from(met.snow.snowfall) * cells.len() as f64,
        ..Budget::default()
    };
    incoming.fill(0.);
    for (i, (s, c)) in sites.iter().zip(cells.iter_mut()).enumerate() {
        let dirt = s.surface.soil();
        let roof = s.surface == Surface::Roof && !c.exposed;
        let porosity = if dirt {
            1.
        } else if roof {
            0.035 + c.damage * 0.4
        } else {
            let cracked = 0.12 + c.damage * 0.62 + c.roots * 0.19;
            // As the bound surface is lost, infiltration approaches that of
            // open soil. Actual intake is still limited by available storage.
            let open = remains.map_or(0., |r| r[i].breakup);
            cracked + (1. - cracked) * open
        };
        let mut water = c.pool + met.rain;
        if c.snow > 0. || met.snow.snowfall > 0. {
            let light = s.light * (1. - 0.35 * c.tree);
            let melt = met.snow.melt(&mut c.snow, light);
            water += melt;
            b.melt += f64::from(melt);
            if c.snow > SNOW_MM {
                b.exported += f64::from(c.snow - SNOW_MM);
                c.snow = SNOW_MM;
            }
        }
        let infiltrated = water.min(porosity * 27.).min(SOIL_MM - c.soil);
        c.soil += infiltrated;
        water -= infiltrated;
        let et = met.et * (0.4 + 0.6 * s.light) * (1. - 0.3 * c.tree);
        let surface_evap = water.min(et * 0.55);
        let transpiration = c
            .soil
            .min((et - surface_evap) * (0.42 + c.grass * 0.44 + c.tree * 0.58 + c.scrub * 0.34));
        c.soil -= transpiration;
        water -= surface_evap;
        b.evaporated += f64::from(surface_evap + transpiration);
        let leach = (c.soil - 45.).max(0.) * 0.29 + c.soil * 0.018;
        c.soil -= leach;
        let drain = if s.drain {
            water.min(80. * (1. - c.clog))
        } else {
            0.
        };
        b.exported += f64::from(drain + leach);
        water -= drain;
        let trap = if roof {
            0.3
        } else {
            1.2 + (1. - s.low_point) * 3. + c.damage * 7.
        };
        let runoff = if s.outlet == i || c.exposed {
            0.
        } else {
            (water - trap).max(0.) * 0.93
        };
        incoming[s.outlet] += runoff;
        c.pool = water - runoff;
    }
    for (c, inflow) in cells.iter_mut().zip(incoming.iter()) {
        c.pool += inflow;
        b.exported += f64::from((c.pool - POOL_MM).max(0.));
        c.pool = c.pool.min(POOL_MM);
        c.wet = c.wet * 0.74 + unit(c.soil / SOIL_MM + c.pool / 23.) * 0.26;
    }
    b
}
