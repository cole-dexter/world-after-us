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
