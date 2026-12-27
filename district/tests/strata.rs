use district::*;

#[test]
fn restore_between_two_five_day_steps_preserves_the_month() {
    for scenario in [Climate::Hourly, Climate::Exposed, Climate::Bellwater] {
        let mut t = Timeline::trial(DEFAULT_SEED, scenario, 12).unwrap();
        let start = 2 * MONTH + 4 * STEP + 23456;
        t.seek(start);
        let point = serde_json::to_vec(&t.now).unwrap();
        let mut loaded = Timeline::load(serde_json::from_slice(&point).unwrap()).unwrap();
        assert!(loaded.now == t.now);
        let target = 11 * MONTH + 599;
        while !loaded.seek_part(target, 3) {}
        t.seek(target);
        assert!(
            t.now == loaded.now,
            "forecast after a partial month, {scenario:?}"
        );
        loaded.seek(2 * STEP);
        loaded.seek(target);
        assert!(t.now == loaded.now, "cold rewind, {scenario:?}");
    }
}

#[test]
fn no_material_can_be_inserted_by_editing_one_cell_in_a_snapshot() {
    let map = District::new(DEFAULT_SEED);
    let mut state = Snapshot::fresh(&map);
    assert!(state.validate(&map).is_ok());
    state.land.bed[41].sand_kg = 61.;
    assert!(state.validate(&map).is_err());
    state.land.bed[41].sand_kg = 0.;
    state.land.bed[25].stand.dbh_cm = f32::NAN;
    assert!(state.validate(&map).is_err());
    assert!(Timeline::trial(1, Climate::Bellwater, TRIALS + 1).is_err());
}

#[test]
fn storm_hydrograph_reaches_connected_backstreets_on_the_real_gauge_peak() {
    let time = 494443080;
    let mut t = Timeline::scenario(1979, Climate::Gauge);
    // Test the actual stage on the initial topography without advancing
    // sixteen years in this small regression.
    let mut flood = 0;
    let stage = Climate::Gauge.sea_level_m(time);
    for (i, b) in t.now.land.bed.iter().enumerate() {
        let base = terrace_m(center(i)[0]) + t.map.sites[i].surface.height();
        if b.inundation(stage, base) > 0. {
            flood += 1;
            assert!(b.sill_m <= stage);
            assert!(t.map.sites[i].lot.is_none());
        }
    }
    assert!(flood > H && flood < CELLS);
    t.seek(STEP);
    let mut other = t.now.clone();
    other.land.bed[1].overwash_h = 721.;
    assert!(other.validate(&t.map).is_err());
}

#[test]
fn reference_climate_and_trial_identity_survive_serialization() {
    let mut seen = Vec::new();
    for n in 0..=TRIALS {
        let p = Parameters::trial(n);
        assert!(!seen.contains(&p));
        seen.push(p);
        let t = Timeline::trial(45, Climate::Hourly, n).unwrap();
        assert_eq!(t.now.trial, n);
        assert_eq!(t.now.climate, Climate::Hourly);
    }
}

#[test]
fn terrace_water_and_visible_surface_agree_on_direction_of_slope() {
    let t = Timeline::new(DEFAULT_SEED);
    let land = &t.now.land;
    assert_eq!(land.elevation(0., 0.), 0.);
    assert_eq!(land.elevation(-HALF_X, 0.), 2.35);
    assert!(land.elevation(-60., 0.) > 1.);
    assert!(Land::default().elevation(-HALF_X, 0.) == 0.);
    for i in 1..=240 {
        let x = i as f32 - HALF_X;
        assert!((0. ..0.032).contains(&(terrace_m(x - 1.) - terrace_m(x))));
    }
}

#[test]
fn overhanging_branches_change_water_storage_on_the_adjacent_street() {
    let map = District::new(DEFAULT_SEED);
    let mut s = Snapshot::fresh(&map);
    let origin = index(0., 0.);
    let n = origin + 1;
    let cell = &mut s.cells[origin];
    cell.tree = 0.84;
    cell.cohort.generation = 1;
    cell.cohort.species = Species::Maple;
    s.land.bed[origin].stand.dbh_cm = 46.;
    s.land.bed[origin].stand.crown = [1.; 4];
    let mut wide = s.clone();
    wide.land.bed[origin].stand.crown = [1., 5., 2., 2.];
    let mut small = Timeline::load(s).unwrap();
    let mut broad = Timeline::load(wide).unwrap();
    let mut differs = false;
    for i in 1..6 {
        small.seek(i * STEP);
        broad.seek(i * STEP);
        let a = small.now.cells[n].cycle;
        let b = broad.now.cells[n].cycle;
        assert_eq!(small.last_budget.rain, broad.last_budget.rain);
        if b.drip_mm > a.drip_mm || b.canopy_mm > a.canopy_mm {
            differs = true;
        }
        assert!(broad.last_budget.intercepted >= small.last_budget.intercepted);
    }
    assert!(differs, "overhang did not reach the next site");
}
