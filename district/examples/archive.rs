//! Advance one complete historical cycle, then replay its final year from disk format.
use district::{Climate, DEFAULT_SEED, STEP, Timeline, YEAR};
fn main() {
    let mut world = Timeline::scenario(DEFAULT_SEED, Climate::Historical);
    let mut point = Vec::new();
    let mut peaks = [0_f32; 5];
    let mut water = 0_f64;
    for time in (0..30 * YEAR).step_by(STEP as usize) {
        let met = Climate::Historical.forcing(DEFAULT_SEED, time);
        water += f64::from(met.rain + met.snow.snowfall);
        world.seek(time + STEP);
        for site in &world.now.cells {
            let c = site.cycle;
            for (peak, x) in peaks.iter_mut().zip([
                c.canopy_mm,
                c.branch_snow_mm,
                c.drip_mm,
                c.grate_kg,
                c.basement_mm,
            ]) {
                *peak = peak.max(x);
            }
        }
        if world.now.seconds.is_multiple_of(YEAR) {
            world.now.validate(&world.map).unwrap();
        }
        if world.now.seconds == 29 * YEAR {
            point = serde_json::to_vec(&world.now).unwrap();
        }
    }
    println!("{water:.2} mm rain + snow equivalent over 30 years");
    println!(
        "Site maxima at five-day boundaries [canopy mm, branch snow mm, five-day drip mm, grate kg, basement mm] {peaks:?}"
    );
    let mut replay = Timeline::load(serde_json::from_slice(&point).unwrap()).unwrap();
    replay.seek(30 * YEAR);
    assert_eq!(world.now, replay.now);
    println!("Exact state after restoring year 29 and advancing to 30");
}
