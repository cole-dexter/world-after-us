//! Audit one year of routed water and dry leaves, keeping the May stand,
//! buildings and topographic input fixed. Exposure and water stores evolve.
use district::*;

fn main() {
    let map = District::new(DEFAULT_SEED);
    let mut solver = Stormwater::new(&map.sites);
    for climate in [
        Climate::Bellwater,
        Climate::Portland,
        Climate::Warm,
        Climate::HighWater,
        Climate::Historical,
    ] {
        let mut state = Snapshot::fresh(&map);
        let mut total = Budget::default();
        let mut water_err = 0_f64;
        let mut mass_err = 0_f64;
        let mut snow_err = 0_f64;
        let mut most = (0., 0, 0);
        let mut deepest = (0., 0, 0);
        let pack = |cells: &[Cell]| {
            cells
                .iter()
                .map(|c| f64::from(c.snow) + f64::from(c.cycle.branch_snow_mm))
                .sum::<f64>()
        };
        for t in (0..YEAR).step_by(STEP as usize) {
            let before = storage(&state.cells);
            let leaves = leaf_storage(&state.cells);
            let snow = pack(&state.cells);
            let b = solver.advance(
                &map.sites,
                &mut state.cells,
                &mut state.remains,
                map.seed,
                climate,
                t,
            );
            let n = CELLS as f64;
            water_err = water_err.max(
                (before + b.rain + b.snowfall - b.evaporated - b.exported - storage(&state.cells))
                    .abs()
                    / n,
            );
            snow_err = snow_err.max((snow + b.snowfall - b.melt - pack(&state.cells)).abs() / n);
            mass_err = mass_err.max(
                (leaves + b.shed_kg - b.exported_kg - b.humified_kg - leaf_storage(&state.cells))
                    .abs(),
            );
            total.intercepted += b.intercepted;
            total.canopy_evaporation += b.canopy_evaporation;
            total.drip += b.drip;
            total.shed_kg += b.shed_kg;
            total.washed_kg += b.washed_kg;
            total.caught_kg += b.caught_kg;
            total.flushed_kg += b.flushed_kg;
            total.humified_kg += b.humified_kg;
            total.exported_kg += b.exported_kg;
            total.basement_inflow += b.basement_inflow;
            total.backflow += b.backflow;
            for (i, c) in state.cells.iter().enumerate() {
                if c.cycle.grate_kg > most.0 {
                    most = (c.cycle.grate_kg, i, (t + STEP) / DAY);
                }
                if c.cycle.basement_mm > deepest.0 {
                    deepest = (c.cycle.basement_mm, i, (t + STEP) / DAY);
                }
            }
        }
        // One mm on one catchment is 16 litres.
        let cubic = |x: f64| x * 0.016;
        println!("{climate:?}");
        println!(
            "m³ intercepted {:.2}, canopy evaporation {:.2}, drip {:.2}, basement input {:.2} of which backflow {:.2}",
            cubic(total.intercepted),
            cubic(total.canopy_evaporation),
            cubic(total.drip),
            cubic(total.basement_inflow),
            cubic(total.backflow)
        );
        println!(
            "kg dry leaves shed {:.3}, decomposed {:.3}, exported {:.3}, retained {:.3}, moved over edges {:.3}, caught {:.3}, flushed {:.3}",
            total.shed_kg,
            total.humified_kg,
            total.exported_kg,
            leaf_storage(&state.cells),
            total.washed_kg,
            total.caught_kg,
            total.flushed_kg
        );
        println!(
            "max residuals per step, mean mm water {water_err:.9}, snow {snow_err:.9}, district kg leaves {mass_err:.8}"
        );
        println!(
            "largest grate load {:.3} kg site {} at {:?} day {}, deepest cellar {:.2} mm site {} at {:?} day {}",
            most.0,
            most.1,
            center(most.1),
            most.2,
            deepest.0,
            deepest.1,
            center(deepest.1),
            deepest.2
        );
    }
}
