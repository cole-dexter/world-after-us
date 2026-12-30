use district::*;

#[test]
fn legacy_strata_stays_dry_in_the_new_ledger_and_rejects_future_data() {
    let mut snap = Timeline::scenario(1979, Climate::Gauge).now;
    snap.version = STRATA;
    let mut legacy = Timeline::load(snap).unwrap();
    legacy.seek(YEAR);
    assert_eq!(legacy.now.land.meadow(), [0.; 5]);
    let data = serde_json::to_string(&legacy.now).unwrap();
    assert!(!data.contains("marsh"));
    let mut saved: Snapshot = serde_json::from_str(&data).unwrap();
    assert_eq!(saved.version, STRATA);
    saved.trial = 17;
    assert!(saved.validate(&legacy.map).is_err());
    saved.trial = 0;
    saved.land.bed[25].marsh.hydroperiod = 0.2;
    assert!(saved.validate(&legacy.map).is_err());
}

#[test]
fn tidal_history_survives_a_midmonth_save_and_cold_replay() {
    let mut run = Timeline::trial(1979, Climate::Gauge, 18).unwrap();
    let t = (1..=144)
        .map(|n| n * STEP + 77)
        .find(|&s| {
            run.seek(s);
            run.now.land.bed.iter().any(|b| b.marsh.hours > 0.)
        })
        .expect("expected at least one overtopping");
    let point = serde_json::to_vec(&run.now).unwrap();
    let mut copy = Timeline::load(serde_json::from_slice(&point).unwrap()).unwrap();
    let end = t + 2 * YEAR;
    run.seek(end);
    while !copy.seek_part(end, 11) {}
    assert!(run.now == copy.now);
    copy.seek(0);
    copy.seek(end);
    assert!(run.now == copy.now);
    let [_, _, gain, loss, store] = run.now.land.meadow();
    assert!(gain > 0. && (gain - loss - store).abs() < 1e-7);
    let mut bad = run.now.clone();
    bad.land.bed[0].marsh.sediment_mm += 0.001;
    assert!(bad.validate(&run.map).is_err());
    bad = run.now.clone();
    bad.land.bed[17].marsh.hours = 718.;
    assert!(bad.validate(&run.map).is_err());
}
