//! Water budgets with buildings, drainage and rooting held fixed.
use district::*;
fn main() {
    street();
    let map = District::new(DEFAULT_SEED);
    let mut solver = Stormwater::new(&map.sites);
    let years: u64 = std::env::args()
        .nth(1)
        .map_or(1, |v| v.parse().expect("years"));
    assert!((1..=MAX_YEAR).contains(&years));
    for climate in [Climate::Bellwater, Climate::Portland, Climate::Warm] {
        let mut state = Snapshot::fresh(&map);
        let mut max_error: f64 = 0.;
        let mut rain_snow = 0.;
        let mut exported = 0.;
        let mut evap = 0.;
        let t = std::time::Instant::now();
        for when in (0..YEAR * years).step_by(STEP as usize) {
            let before = storage(&state.cells);
            let b = solver.advance(
                &map.sites,
                &mut state.cells,
                &mut state.remains,
                map.seed,
                climate,
                when,
            );
            let residual =
                before + b.rain + b.snowfall - b.evaporated - b.exported - storage(&state.cells);
            max_error = max_error.max(residual.abs() / CELLS as f64);
            rain_snow += b.rain + b.snowfall;
            exported += b.exported;
            evap += b.evaporated;
        }
        let mean = |depth: f64| depth / (CELLS as u64 * years) as f64;
        println!(
            "{climate:?} {} updates, {:.1} mm/yr input, {:.1} mm/yr export, {:.1} mm/yr ET, largest residual {max_error:.8} mm, {:.2?}",
            72 * years,
            mean(rain_snow),
            mean(exported),
            mean(evap),
            t.elapsed()
        );
    }
}

/// Find a reproducible daylight storm in the first forty days.
fn street() {
    let mut district = Timeline::new(DEFAULT_SEED);
    let mut preview = WaterView::new(&district.map, &district.now);
    let mut best = (0., 0);
    for hour in 0..40 * 24 {
        let time = hour * 3600;
        let w = weather(DEFAULT_SEED, time);
        if w.rain_mm_h < 0.5 || w.daylight < 0.5 {
            continue;
        }
        district.seek(time);
        let c = preview.at(&district.map, &district.now, time);
        let score: f32 = c
            .iter()
            .enumerate()
            .filter(|(i, _)| {
                let [x, z] = center(*i);
                x.abs() <= 4. && (-15. ..=18.).contains(&z)
            })
            .map(|(_, cell)| cell.pool.min(12.))
            .sum();
        if score > best.0 {
            best = (score, hour);
        }
    }
    let peak = best.1;
    println!(
        "Tideway --seed {DEFAULT_SEED} --days {} --hours {}",
        peak / 24,
        peak % 24
    );
    println!("offset h / rain mm per h / Tideway wet area m² (>1 mm) / deepest sample mm");
    for delta in [-12_i64, -6, 0, 6, 12, 24] {
        let time = peak.saturating_add_signed(delta) * 3600;
        district.seek(time);
        let c = preview.at(&district.map, &district.now, time);
        let mut depth: f32 = 0.;
        let mut flooded = 0.;
        for (i, cell) in c.iter().enumerate() {
            let [x, z] = center(i);
            if x.abs() > 4. || !(-15. ..=18.).contains(&z) {
                continue;
            }
            let bed = Basin::new(i, &district.map.sites[i]);
            for d in bed.depths(cell, &district.now.remains[i]) {
                if d > 1. {
                    flooded += 0.25;
                }
                depth = depth.max(d);
            }
        }
        println!(
            "{delta:+} / {:.2} / {flooded:.2} / {depth:.2}",
            weather(DEFAULT_SEED, time).rain_mm_h
        );
    }
}
