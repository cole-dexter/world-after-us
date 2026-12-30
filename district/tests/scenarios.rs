use district::*;

#[test]
fn portland_climate_uses_observed_monthly_totals_and_paired_storms() {
    let mut t = Timeline::scenario(DEFAULT_SEED, Climate::Portland);
    let mut warm = Timeline::scenario(DEFAULT_SEED, Climate::Warm);
    let mut water = 0.;
    for s in (0..(30 * YEAR)).step_by(STEP as usize) {
        let p = Climate::Portland.weather(DEFAULT_SEED, s);
        let w = Climate::Warm.weather(DEFAULT_SEED, s);
        assert!((p.temp_c + 3. - w.temp_c).abs() < 1e-4);
        assert_eq!(p.rain_mm_h, w.rain_mm_h);
        let f = Climate::Portland.forcing(DEFAULT_SEED, s);
        water += f.rain + f.snow.snowfall;
    }
    let expected = PORTLAND.iter().map(|m| m[1] * 25.4).sum::<f32>();
    assert!((water / 30. - expected).abs() < expected * 0.07);
    t.seek(2 * YEAR + 9 * DAY + 94);
    warm.seek(t.now.seconds);
    assert_ne!(t.now.cells, warm.now.cells);
    let mut restored =
        Timeline::load(serde_json::from_slice(&serde_json::to_vec(&t.now).unwrap()).unwrap())
            .unwrap();
    restored.seek(1);
    while !restored.seek_part(4 * YEAR + 17, 9) {}
    t.seek(4 * YEAR + 17);
    assert_eq!(restored.now, t.now);
}

#[test]
fn v4_replay_survives_a_cold_load_and_has_no_scenario_override() {
    let mut start = Timeline::new(DEFAULT_SEED).now;
    start.version = 4;
    let mut history = Timeline::load(start).unwrap();
    history.seek(2 * YEAR + DAY);
    let mut data = serde_json::to_value(&history.now).unwrap();
    let fields = data.as_object_mut().unwrap();
    fields.remove("climate");
    for c in fields["cells"].as_array_mut().unwrap() {
        for name in ["cohort", "groundwater"] {
            c.as_object_mut().unwrap().remove(name);
        }
    }
    for r in fields["remains"].as_array_mut().unwrap() {
        for name in ["glass", "rubber"] {
            r.as_object_mut().unwrap().remove(name);
        }
    }
    for lot in fields["buildings"].as_array_mut().unwrap() {
        for bay in lot.as_array_mut().unwrap() {
            bay.as_object_mut().unwrap().remove("weathering");
        }
    }
    let mut copy = Timeline::load(serde_json::from_value(data).unwrap()).unwrap();
    copy.seek(0);
    copy.seek(history.now.seconds);
    assert_eq!(history.now, copy.now);
    copy.now.climate = Climate::Warm;
    assert!(Timeline::load(copy.now).is_err());
}
