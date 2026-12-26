use super::*;
use crate::{CELLS, DAY, DEFAULT_SEED, MONTH, Species, Timeline, YEAR, buildings_step};

fn rain(hours: f32, mm: f32) -> Event {
    Event {
        hours,
        rain: mm,
        fraction: 1.,
        drain: hours / (3. + hours),
        retention: 1.,
        ..Default::default()
    }
}

#[test]
fn branches_remember_a_shower_after_it_stops_and_spend_available_heat_once() {
    let mut b = Budget::default();
    let mut snow = 0.;
    let mut bare = Cycle::default();
    let mut leafy = bare;
    let drop = rain(1., 2.);
    let through = leafy.intercept(1., &drop, 0., &mut snow, &mut 0., &mut b);
    let dry = bare.intercept(0.12, &drop, 0., &mut snow, &mut 0., &mut Budget::default());
    assert!(dry > through && leafy.canopy_mm > bare.canopy_mm);
    let mut energy = 0.1;
    let after = leafy.intercept(1., &rain(2., 0.), 0., &mut snow, &mut energy, &mut b);
    assert!(after > 0. && energy == 0.);
    assert!((through + after + leafy.canopy_mm + b.evaporated as f32 - 2.).abs() < 1e-5);

    let mut branches = Cycle::default();
    let mut pack = 9.;
    let mut b = Budget::default();
    let fall = rain(1., 0.);
    branches.intercept(1., &fall, 9., &mut pack, &mut 0., &mut b);
    assert!(branches.branch_snow_mm > 4. && pack < 5.);
    let prior = pack;
    let wind = Event {
        retention: 0.5,
        ..fall
    };
    branches.intercept(1., &wind, 0., &mut pack, &mut 0., &mut b);
    assert!(pack > prior);
    let thaw = Event { heat: 2., ..fall };
    let runoff = branches.intercept(1., &thaw, 0., &mut pack, &mut 0., &mut b);
    assert_eq!(branches.branch_snow_mm, 0.);
    assert!(runoff > 0.);
    assert!((pack + branches.canopy_mm + runoff - 9.).abs() < 1e-5);
    assert!((9. - pack - b.melt as f32).abs() < 1e-5);
}

#[test]
fn same_pulse_with_a_leaf_mat_reaches_the_cellar_and_the_lowest_deck() {
    let map = District::new(DEFAULT_SEED);
    let mut storm = Stormwater::new(&map.sites);
    let (i, lot, k) = storm
        .inlets
        .iter()
        .find_map(|&i| {
            map.lots.iter().enumerate().find_map(|(id, l)| {
                l.roof
                    .iter()
                    .position(|j| storm.links[i].receiver.contains(j))
                    .map(|k| (i, id, k))
            })
        })
        .unwrap();
    let roof = map.lots[lot].roof[k];
    let mut compare = |leaves| {
        let mut state = Snapshot::fresh(&map);
        state.cells[i].pool = 35.;
        state.cells[i].cycle.leaves_kg = leaves;
        // A pulse at the inlet, without unrelated upstream runoff.
        let mut b = storm.solve_for(
            &map.sites,
            &mut state.cells,
            &mut state.remains,
            &[rain(4., 0.)],
            true,
        );
        let first = state.cells[i];
        let basement = state.cells[roof].cycle.basement_mm;
        buildings_step(
            &map,
            &mut state.cells,
            &mut state.buildings,
            &mut Vec::new(),
            Default::default(),
            MONTH,
        );
        let structure = state.buildings[lot][k];
        let mut c = first;
        cycle::trap(&mut c, 90., 1., &mut b);
        assert!(c.clog <= first.clog);
        assert!(first.cycle.grate_kg == 0. || b.flushed_kg > 0.);
        (first.clog, basement, structure)
    };
    let clean = compare(0.);
    let blocked = compare(1.8);
    assert!(blocked.0 > clean.0 && blocked.1 > clean.1);
    assert!(blocked.2.damp > clean.2.damp);
    assert!(blocked.2.weathering.decks[0].damp > clean.2.weathering.decks[0].damp);
    assert!(blocked.2.weathering.foundation > clean.2.weathering.foundation);
}

#[test]
fn seasonal_losses_wash_to_drains_and_close_both_inventories() {
    let map = District::new(DEFAULT_SEED);
    let mut storm = Stormwater::new(&map.sites);
    for scenario in [
        Climate::Portland,
        Climate::Warm,
        Climate::Bellwater,
        Climate::HighWater,
        Climate::Historical,
    ] {
        let mut world = Snapshot::fresh(&map);
        let mut totals = Budget::default();
        let snow = |cells: &[Cell]| {
            cells
                .iter()
                .map(|c| f64::from(c.snow) + f64::from(c.cycle.branch_snow_mm))
                .sum::<f64>()
        };
        for time in (0..YEAR).step_by(STEP as usize) {
            let initial = storage(&world.cells);
            let prior = leaf_storage(&world.cells);
            let pack = snow(&world.cells);
            let b = storm.advance(
                &map.sites,
                &mut world.cells,
                &mut world.remains,
                map.seed,
                scenario,
                time,
            );
            let water =
                initial + b.snowfall + b.rain - b.exported - b.evaporated - storage(&world.cells);
            let dry =
                prior + b.shed_kg - b.humified_kg - b.exported_kg - leaf_storage(&world.cells);
            let frozen = pack + b.snowfall - b.melt - snow(&world.cells);
            assert!(water.abs() / (CELLS as f64) < 0.00002);
            assert!(frozen.abs() / (CELLS as f64) < 0.00002);
            assert!(dry.abs() < 0.0001);
            totals.shed_kg += b.shed_kg;
            totals.washed_kg += b.washed_kg;
            totals.caught_kg += b.caught_kg;
            totals.flushed_kg += b.flushed_kg;
            totals.backflow += b.backflow;
            totals.intercepted += b.intercepted;
            totals.drip += b.drip;
            totals.canopy_evaporation += b.canopy_evaporation;
        }
        assert!(totals.intercepted > totals.drip && totals.canopy_evaporation > 0.);
        assert!(totals.shed_kg > totals.caught_kg && totals.washed_kg > 0.);
        assert!(totals.caught_kg > 0. && totals.flushed_kg > 0. && totals.backflow > 0.);
    }
}

#[test]
fn seasonal_source_tracks_local_species_and_bounds_annual_leaf_fall() {
    let map = District::new(DEFAULT_SEED);
    let mut world = Snapshot::fresh(&map);
    for c in &mut world.cells {
        c.tree = 0.;
    }
    let i = map.sites.iter().position(|s| s.surface.soil()).unwrap();
    let mut storm = Stormwater::new(&map.sites);
    let mut simulate = |species, time| {
        let mut state = world.clone();
        state.cells[i].tree = 1.;
        state.cells[i].cohort.generation = 1;
        state.cells[i].cohort.species = species;
        storm
            .advance(
                &map.sites,
                &mut state.cells,
                &mut state.remains,
                map.seed,
                Climate::Bellwater,
                time,
            )
            .shed_kg
    };
    assert_eq!(simulate(Species::Maple, 15 * DAY), 0.);
    assert!(simulate(Species::Pine, 15 * DAY) > 0.);
    let total = (0..YEAR)
        .step_by(STEP as usize)
        .map(|t| simulate(Species::Maple, t))
        .sum::<f64>();
    assert!((total - 5.6).abs() < 0.0001);
}

#[test]
fn new_saves_require_complete_cycle_stores_and_replay_a_partial_step() {
    let mut t = Timeline::new(DEFAULT_SEED);
    let target = 155 * DAY + 721;
    t.seek(target);
    let mut preview = WaterView::new(&t.map, &t.now);
    let partial = preview.at(&t.map, &t.now, target).to_vec();
    let mut data = serde_json::to_value(&t.now).unwrap();
    let mut loaded = Timeline::load(serde_json::from_value(data.clone()).unwrap()).unwrap();
    loaded.seek(0);
    while !loaded.seek_part(target, 3) {}
    assert!(preview.at(&loaded.map, &loaded.now, target) == partial);
    data["cells"][0].as_object_mut().unwrap().remove("cycle");
    assert!(Timeline::load(serde_json::from_value(data).unwrap()).is_err());
    t.now.cells[0].cycle.basement_mm = f32::INFINITY;
    assert!(Timeline::load(t.now).is_err());
}

#[test]
fn v5_rewind_keeps_the_original_engine_and_accepts_omitted_cycles() {
    let mut start = Timeline::scenario(DEFAULT_SEED, Climate::Portland).now;
    start.version = 5;
    let mut baseline = Timeline::load(start).unwrap();
    let target = 3 * YEAR + 157 * DAY + 181;
    baseline.seek(target);
    // Reference built locally from commit b6e1261, seed 1979, Portland.
    assert!((baseline.now.cells[640].pool - 1.237981).abs() < 1e-5);
    assert!((baseline.now.buildings[0][0].damp - 0.29373634).abs() < 1e-5);
    assert!((baseline.now.remains[180].glass - 0.0030703922).abs() < 1e-6);
    assert!(
        baseline
            .now
            .cells
            .iter()
            .all(|c| c.cycle == Cycle::default())
    );
    let mut data = serde_json::to_value(&baseline.now).unwrap();
    for c in data["cells"].as_array_mut().unwrap() {
        c.as_object_mut().unwrap().remove("cycle");
    }
    let mut restored = Timeline::load(serde_json::from_value(data).unwrap()).unwrap();
    restored.seek(0);
    restored.seek(target);
    assert!(restored.now == baseline.now);
}
