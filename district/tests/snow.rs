use district::*;

#[test]
fn temperature_and_phase_agree_with_displayed_weather() {
    assert_eq!(snow_fraction(-4.), 1.);
    assert_eq!(snow_fraction(0.), 0.5);
    assert_eq!(snow_fraction(7.), 0.);
    let mut winter = false;
    for start in (0..YEAR).step_by(STEP as usize) {
        let met = forcing(DEFAULT_SEED, start);
        // Independent five-minute temperature observations and precipitation
        // quadrature exercise the clock, partial storms and civil midnight.
        let mut previous = weather(DEFAULT_SEED, start);
        let mut crossings = 0_u32;
        let (mut rain, mut snow) = (0., 0.);
        for n in 1..=STEP / 300 {
            let w = weather(DEFAULT_SEED, start + n * 300);
            crossings += u32::from(previous.temp_c <= 0. && w.temp_c > 0.);
            let amount = w.rain_mm_h / 12.;
            let frozen = amount * snow_fraction(w.temp_c);
            rain += amount - frozen;
            snow += frozen;
            previous = w;
        }
        assert_eq!(
            met.frost,
            (crossings.min(5) as f32) / 5.,
            "day {}",
            start / DAY
        );
        assert!((met.rain - rain).abs() < 1.);
        assert!((met.snow.snowfall - snow).abs() < 1.);
        winter |= met.frost > 0. && snow > 0.;
    }
    assert!(winter);
}

#[test]
fn winter_mass_balances_and_melt_varies_with_exposure() {
    let mut t = Timeline::new(DEFAULT_SEED);
    let cells = &mut t.now.cells;
    let mut incoming = vec![0.; CELLS];
    let mut different_depths = false;
    let mut snowfall = 0.;
    let mut melted = 0.;
    for t0 in (0..3 * YEAR).step_by(STEP as usize) {
        let before = storage(cells);
        let snow_before: f64 = cells.iter().map(|c| f64::from(c.snow)).sum();
        let climate = forcing(DEFAULT_SEED, t0);
        let b = water_step(&t.map, cells, climate, &mut incoming);
        let residual = before + b.rain + b.snowfall - b.evaporated - b.exported - storage(cells);
        assert!(residual.abs() / (CELLS as f64) < 0.00002);
        let snow_after: f64 = cells.iter().map(|c| f64::from(c.snow)).sum();
        let residual = snow_before + b.snowfall - b.melt - snow_after;
        assert!(residual.abs() / (CELLS as f64) < 0.00002);
        assert!(cells.iter().all(Cell::valid));
        different_depths |= cells.iter().any(|c| (c.snow - cells[0].snow).abs() > 1.);
        snowfall += b.snowfall;
        melted += b.melt;
    }
    assert!(different_depths && snowfall > 0.);
    assert!(cells.iter().all(|c| c.snow == 0.));
    assert!((snowfall - melted).abs() / (CELLS as f64) < 0.0001);
}

#[test]
fn midwinter_save_rewinds_with_snow_and_rejects_invalid_packs() {
    let mut t = Timeline::new(DEFAULT_SEED);
    let at = DAY * 235 + 913;
    t.seek(at);
    let winter = t.now.clone();
    assert_eq!(winter.version, SNAPSHOT_VERSION);
    assert!(winter.cells.iter().any(|c| c.snow > 0.));
    let mut data = serde_json::to_value(&winter).unwrap();
    let mut cold = Timeline::load(serde_json::from_value(data.clone()).unwrap()).unwrap();
    assert!(cold.now == winter);
    cold.seek(0);
    while !cold.seek_part(at, 3) {}
    assert!(cold.now == winter);
    t.seek(YEAR);
    cold.seek(YEAR);
    assert!(cold.now == t.now);
    cold.seek(at);
    assert!(cold.now == winter);
    data["cells"][0].as_object_mut().unwrap().remove("snow");
    assert!(Timeline::load(serde_json::from_value(data).unwrap()).is_err());
    for bad in [-1., f32::NAN, SNOW_MM + 1.] {
        let mut corrupt = winter.clone();
        corrupt.cells[0].snow = bad;
        assert!(Timeline::load(corrupt).is_err());
    }
}

#[test]
fn old_snapshot_keeps_old_weather_after_cold_rewind_and_resave() {
    let mut initial = Timeline::new(DEFAULT_SEED).now;
    initial.version = 2;
    let mut old = Timeline::load(initial).unwrap();
    let at = YEAR * 13 + DAY * 210 + 61;
    old.seek(at);
    // Values measured with the original v2 engine before migration.
    let road = old.now.cells[index(0., 0.)];
    assert!((road.soil - 51.67148).abs() < 1e-4);
    assert!((road.pool - 5.136225).abs() < 1e-4);
    assert!((road.damage - 0.16380554).abs() < 1e-5);
    let mut data = serde_json::to_value(&old.now).unwrap();
    for entry in data["cells"].as_array_mut().unwrap() {
        entry.as_object_mut().unwrap().remove("snow");
    }
    let mut cold = Timeline::load(serde_json::from_value(data).unwrap()).unwrap();
    assert!(cold.now == old.now);
    cold.seek(DAY * 235);
    assert!(cold.now.cells.iter().all(|c| c.snow == 0.));
    assert_eq!(cold.now.version, 2);
    let bytes = serde_json::to_vec(&cold.now).unwrap();
    let mut resaved = Timeline::load(serde_json::from_slice(&bytes).unwrap()).unwrap();
    while !resaved.seek_part(at, 29) {}
    assert!(resaved.now == old.now);
}
