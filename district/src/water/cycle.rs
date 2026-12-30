//! Water, sediment and loose litter are separate inventories. A water depth
//! (mm) is averaged over one 4 × 4 m site, including the vertical stores.
use super::*;
use crate::{Climate, Phenology, Species, YEAR, phenology};

const BASEMENT_MM: f32 = 400.;
const LOOSE_KG: f32 = 80.;
const GRATE_KG: f32 = 2.;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cycle {
    pub canopy_mm: f32,
    pub branch_snow_mm: f32,
    /// Bulk density for the hourly pack only. Zero means no settled layer.
    #[serde(default, skip_serializing_if = "empty_layer")]
    pub snow_density_kg_m3: f32,
    /// Liquid released to the ground since the last step began. A flux, not a store.
    pub drip_mm: f32,
    pub leaves_kg: f32,
    pub grate_kg: f32,
    /// Water below the footprint, indexed by the roof cell above it.
    pub basement_mm: f32,
}

fn empty_layer(density: &f32) -> bool {
    *density == 0.
}

impl Cycle {
    pub(crate) fn missing() -> Self {
        Self {
            canopy_mm: -1.,
            ..Self::default()
        }
    }
    pub(crate) fn valid(self) -> bool {
        (0. ..=2.).contains(&self.canopy_mm)
            && (0. ..=5.).contains(&self.branch_snow_mm)
            && (self.snow_density_kg_m3 == 0. || (50. ..=550.).contains(&self.snow_density_kg_m3))
            && (0. ..=1024.).contains(&self.drip_mm)
            && (0. ..=LOOSE_KG).contains(&self.leaves_kg)
            && (0. ..=GRATE_KG).contains(&self.grate_kg)
            && (0. ..=BASEMENT_MM).contains(&self.basement_mm)
    }

    // Water can drip after the rain stops. A capillary film resists
    // gravity, a mobile layer drains with a ~3 h time scale. Melt from
    // older branch snow joins the same store. Newly falling snow has
    // already seen the current event's thaw in Snow::melt. Intercept
    // only the surviving new pack to avoid melting the same mass twice.
    #[inline]
    pub(super) fn intercept(
        &mut self,
        cover: f32,
        event: &storm::Event,
        fresh: f32,
        snow: &mut f32,
        et: &mut f32,
        b: &mut Budget,
    ) -> f32 {
        let mut melt = 0.;
        if self.branch_snow_mm > 0. || fresh > 0. {
            melt = self.branch_snow_mm.min(event.heat * 3.1);
            self.branch_snow_mm -= melt;
            b.melt += f64::from(melt);
            let captured = fresh * (0.71 * cover);
            self.branch_snow_mm += captured;
            b.intercepted += f64::from(captured);
            let kept = self.branch_snow_mm.min(4.8 * cover) * event.retention;
            *snow += self.branch_snow_mm - kept - captured;
            *snow = snow.max(0.);
            self.branch_snow_mm = kept;
        }
        let caught = event.rain * cover * 0.86;
        b.intercepted += f64::from(caught);
        let liquid = self.canopy_mm + caught + melt;
        let evaporation = liquid.min(*et * cover);
        b.canopy_evaporation += f64::from(evaporation);
        b.evaporated += f64::from(evaporation);
        *et -= evaporation;
        let remaining = liquid - evaporation;
        let held = remaining.min(1.85 * cover);
        self.canopy_mm = held - (held - 0.54 * cover).max(0.) * event.drain;
        let drip = remaining - self.canopy_mm;
        self.drip_mm += drip;
        b.drip += f64::from(drip);
        event.rain - caught + drip
    }

    pub(super) fn seep(&mut self, recharge: f32, damage: f32, fraction: f32, b: &mut Budget) {
        // Roof leakage into the cellar bypasses the downspout. The old
        // cellar continues to drain after the building is gone.
        let loss = self.basement_mm * (0.21 * fraction);
        self.basement_mm -= loss;
        let seep = (BASEMENT_MM - self.basement_mm).min(recharge * 0.38 * damage);
        self.basement_mm += seep;
        b.basement_inflow += f64::from(seep);
        b.exported += f64::from(loss + recharge - seep);
    }
}

pub fn leaf_storage(cells: &[Cell]) -> f64 {
    cells
        .iter()
        .map(|c| f64::from(c.cycle.leaves_kg) + f64::from(c.cycle.grate_kg))
        .sum()
}

// Cache one endpoint. Sequential ticks need one reconstruction per five
// days. A cold jump or a change of seed uses exactly the same evaluation.
#[derive(Default)]
pub(super) struct Season {
    last: Option<(u64, Climate, u64, [Phenology; 5])>,
    pub cover: [f32; 5],
    shed: [f32; 5],
    drift: f32,
    decay: f32,
}

impl Season {
    pub(super) fn sample(&mut self, seed: u64, climate: Climate, start: u64, duration: u64) {
        let before = match self.last {
            Some((s, c, t, p)) if (s, c, t) == (seed, climate, start) => p,
            _ => phenology(seed, climate, start),
        };
        let after = phenology(seed, climate, start + duration);
        self.last = Some((seed, climate, start + duration, after));
        let weather = climate.weather(seed, start + duration / 2);
        self.drift = 0.13 + 0.34 * unit(weather.wind_ms / 9.);
        self.decay = (duration as f32 / YEAR as f32) * (0.38 + 1.08 * unit(weather.temp_c / 20.));
        for (i, (a, z)) in before.iter().zip(after).enumerate() {
            self.cover[i] = (a.leaves + z.leaves) * 0.5;
            // 350 g dry broadleaf litter per m² on a fully occupied site.
            // Pine needles turn over throughout the year.
            self.shed[i] = if i == Species::Pine as usize {
                2.8 * (duration as f32 / YEAR as f32)
            } else {
                5.6 * (a.leaves - z.leaves).max(0.)
            };
        }
    }

    pub(super) fn drop_leaves(
        &self,
        sites: &[Site],
        cells: &[Cell],
        fluxes: &mut [storm::State],
        b: &mut Budget,
    ) {
        for (i, s) in sites.iter().enumerate() {
            let c = &cells[i];
            if c.tree <= 0. {
                continue;
            }
            let total = self.shed[c.species(s) as usize] * c.tree;
            if total <= 0. {
                continue;
            }
            let east = s.neighbors[1];
            let j = if sites[east].lot.is_none() || cells[east].exposed {
                east
            } else {
                i
            };
            let drifting = total * self.drift;
            fluxes[i].fall += total - drifting;
            fluxes[j].fall += drifting;
            b.shed_kg += f64::from(total);
        }
    }

    pub(super) fn decay(&self, c: &mut Cell, b: &mut Budget) {
        let rate = self.decay * (0.27 + 0.73 * c.wet);
        let floor = c.cycle.leaves_kg * rate;
        let lodged = c.cycle.grate_kg * (rate * 1.7);
        c.cycle.leaves_kg -= floor;
        c.cycle.grate_kg -= lodged;
        // The litter index is a habitat proxy, outside the dry-leaf
        // inventory. One annual full crown adds at most 0.07.
        c.litter = unit(c.litter + (floor + lodged) / 80.);
        b.humified_kg += f64::from(floor + lodged);
        if c.cycle.leaves_kg > LOOSE_KG {
            b.exported_kg += f64::from(c.cycle.leaves_kg - LOOSE_KG);
            c.cycle.leaves_kg = LOOSE_KG;
        }
    }
}

pub(super) fn trap(c: &mut Cell, water: f32, hours: f32, b: &mut Budget) {
    let q = &mut c.cycle;
    let captured = (q.leaves_kg * 0.74 * unit(water / 3.)).min(GRATE_KG - q.grate_kg);
    q.grate_kg += captured;
    q.leaves_kg -= captured;
    b.caught_kg += f64::from(captured);
    // Heavy flow can tear out the mat and carry it through the bars.
    let shear = unit((water / hours.max(0.25) - 14.) / 42.);
    let cleared = q.grate_kg * shear * 0.74 * unit(water / 10.);
    q.grate_kg -= cleared;
    b.flushed_kg += f64::from(cleared);
    b.exported_kg += f64::from(cleared);
    obstruction(c);
}

pub(super) fn obstruction(c: &mut Cell) {
    let q = &c.cycle;
    let obstruction = unit(0.055 * c.litter + 0.33 * c.roots + 0.72 * c.damage);
    let mat = q.grate_kg / (0.14 + q.grate_kg);
    c.clog = 1. - (1. - obstruction) * (1. - mat);
}

// A backflow connection links a street inlet to nearby parcels. Indexing
// by roof allows each bay to flood independently. Water crossing the sill
// is debited from the inlet before runoff, then credited after routing.
pub(super) struct Link {
    pub receiver: Vec<usize>,
    pub count: usize,
    pub volume: f32,
}

impl Link {
    pub(super) fn new(i: usize, sites: &[Site]) -> Self {
        let mut receiver = Vec::new();
        if sites[i].drain {
            let [x, z] = crate::center(i);
            for (j, s) in sites.iter().enumerate() {
                if s.lot.is_none() {
                    continue;
                }
                let [a, b] = crate::center(s.outlet);
                if (x - a).powi(2) + (z - b).powi(2) <= 8.1_f32.powi(2) {
                    receiver.push(j);
                }
            }
        }
        Self {
            receiver,
            count: 0,
            volume: 0.,
        }
    }
    pub(super) fn divert(&mut self, c: &Cell, hours: f32, water: f32) -> f32 {
        if self.count == 0 {
            return 0.;
        }
        let pressure = (water - 8.).max(0.);
        let transfer = (pressure * (0.09 + 0.29 * c.clog)).min(hours * 2.1);
        self.volume += transfer;
        transfer
    }
    pub(super) fn deliver(&mut self, cells: &mut [Cell], b: &mut Budget) {
        if self.volume <= 0. {
            return;
        }
        let each = self.volume / self.count as f32;
        self.volume = 0.;
        for &j in &self.receiver {
            if !cells[j].exposed {
                let storage = &mut cells[j].cycle.basement_mm;
                let credit = each.min(BASEMENT_MM - *storage);
                *storage += credit;
                b.basement_inflow += f64::from(credit);
                b.backflow += f64::from(credit);
                b.exported += f64::from(each - credit);
            }
        }
    }
}
