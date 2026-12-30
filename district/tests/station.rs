use district::*;

#[test]
fn station_conserves_all_thirty_years_of_precipitation() {
    let water = |scenario: Climate| {
        (0..30 * YEAR)
            .step_by(STEP as usize)
            .map(|t| {
                let met = scenario.forcing(1979, t);
                assert!(met.rain >= 0. && met.et >= 0. && met.et < 80.);
                assert!(met.frost >= 0. && met.frost <= 1.);
                f64::from(met.rain) + f64::from(met.snow.snowfall)
            })
            .sum::<f64>()
    };
    let archived = water(Climate::Historical);
    let detailed = water(Climate::Hourly);
    assert!((archived - 36666.6).abs() < 0.02);
    assert!((detailed - archived).abs() < 0.02, "{detailed} {archived}");
}

#[test]
fn storm_depths_and_gauge_share_the_observation_clock() {
    let t = 494443080;
    let (a, b) = (Climate::Gauge, Climate::Hourly);
    assert_eq!(a.sea_level_m(t), b.sea_level_m(t));
    let mut sum = 0.;
    let midnight = t - 582 * 60;
    for sec in (0..DAY).step_by(60) {
        let w = b.weather(1979, midnight + sec);
        sum += w.rain_mm_h / 60.;
        assert!((0.0..=1.0).contains(&w.cloud) && w.wind_ms.is_finite());
    }
    assert!((sum - 78.5).abs() < 0.05, "integrated {sum} mm");
    assert!((b.harbour(t).water_m - 0.781).abs() < 0.001);
}

#[test]
fn control_and_stress_coasts_share_the_weather() {
    for t in (0..LIMIT).step_by((11 * MONTH) as usize) {
        let a = Climate::Sheltered.weather(173, t);
        let b = Climate::Exposed.weather(173, t);
        assert_eq!(
            (a.wind_ms, a.temp_c, a.rain_mm_h),
            (b.wind_ms, b.temp_c, b.rain_mm_h)
        );
        assert!(Climate::Sheltered.sea_level_m(t) < Climate::Exposed.sea_level_m(t));
    }
}

#[test]
fn humidity_helps_dry_air_retain_snowfall_and_preserves_daily_fallbacks() {
    assert!(phase_fraction(0., Some(0.78)) > phase_fraction(0., Some(0.98)));
    assert!((phase_fraction(0., Some(1.)) - 0.44845).abs() < 0.001);
    for rh in [None, Some(0.), Some(0.56), Some(0.9), Some(1.)] {
        let mut prev = 1.;
        for temp in -600..700 {
            let t = temp as f32 * 0.1;
            let p = phase_fraction(t, rh);
            assert!((0. ..=prev).contains(&p));
            prev = p;
            if rh.unwrap_or(0.) < 0.2 {
                assert_eq!(p, snow_fraction(t));
            }
        }
    }
    for t in (0..3 * YEAR).step_by(9494) {
        let a = Climate::Hourly.weather(DEFAULT_SEED, t);
        assert_eq!(
            a.solid_fraction,
            phase_fraction(a.temp_c, Station::at(t).humidity)
        );
        let b = Climate::Gauge.weather(DEFAULT_SEED, t);
        assert_eq!(b.solid_fraction, snow_fraction(b.temp_c));
    }
}

#[test]
fn settled_pack_survives_seeks_snapshots_and_melts_without_changing_the_past() {
    let mut t = Timeline::scenario(DEFAULT_SEED, Climate::Hourly);
    let snow = 57_272_935;
    let thaw = 57_607_386;
    t.seek(snow);
    let saved = serde_json::to_vec(&t.now).unwrap();
    let mut other = Timeline::load(serde_json::from_slice(&saved).unwrap()).unwrap();
    let mut view = WaterView::new(&t.map, &t.now);
    let check = |cells: &[Cell]| {
        let mut height = 0.;
        for c in cells {
            assert!(c.valid());
            assert_eq!(c.snow > 0., c.cycle.snow_density_kg_m3 > 0.);
            height += c.snow_depth_mm() / cells.len() as f32;
        }
        height
    };
    let before = check(view.at(&t.map, &t.now, snow));
    assert!(before > 175.);
    assert_eq!(saved, serde_json::to_vec(&t.now).unwrap());
    t.seek(thaw);
    while !other.seek_part(thaw, 1) {}
    let after = check(view.at(&t.map, &t.now, thaw));
    assert!(after > 0. && after < 0.55 * before);
    assert_eq!(
        serde_json::to_vec(&t.now).unwrap(),
        serde_json::to_vec(&other.now).unwrap()
    );
    t.seek(snow);
    assert_eq!(saved, serde_json::to_vec(&t.now).unwrap());
    let mut broken = t.now;
    broken.cells[0].cycle.snow_density_kg_m3 = 30.;
    assert!(broken.validate(&t.map).is_err());
}
