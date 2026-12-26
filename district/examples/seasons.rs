//! Reproduce the seasonal crown diagnostic at the opening viewpoint.
use district::{Climate, DAY, DEFAULT_SEED, MONTHS, Species, phenology};
fn main() {
    println!(
        "Model day / calendar / °C / cloud | oak, maple, pine, birch, willow. Each triple = leaves / colour / recent fall (%)"
    );
    for d in [
        0, 65, 115, 125, 130, 135, 140, 145, 150, 155, 160, 170, 180, 210, 239, 290, 312, 324, 335,
        345, 360,
    ] {
        let t = d * DAY;
        let w = Climate::Bellwater.weather(DEFAULT_SEED, t);
        print!(
            "{d:3} {} {:02} {:4.1}°C cloud {:.2} |",
            MONTHS[w.month], w.date, w.temp_c, w.cloud
        );
        for p in phenology(DEFAULT_SEED, Climate::Bellwater, t) {
            print!(
                " {:2.0}/{:2.0}/{:2.0}",
                100. * p.leaves,
                100. * p.colour,
                100. * p.fall
            );
        }
        println!();
    }
    for c in [Climate::Bellwater, Climate::Portland, Climate::Warm] {
        let mut half = [0u64; 5];
        for d in 260..420 {
            for (i, p) in phenology(DEFAULT_SEED, c, d * DAY).iter().enumerate() {
                if i != Species::Pine as usize && p.leaves >= 0.5 && half[i] == 0 {
                    half[i] = d;
                }
            }
        }
        println!(
            "{} 50% spring leaf cover by day {half:?} (0 = evergreen)",
            c.label()
        );
    }
}
