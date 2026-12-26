//! Reproduce the seasonal crown diagnostic at the opening viewpoint.
use district::{Climate, DAY, DEFAULT_SEED, MONTHS, Species, YEAR, phenology};

fn half_cover(climate: Climate, year: u64) -> [u64; 5] {
    let mut half = [0; 5];
    // Feb 11 through July 22, counted from the preceding May anniversary.
    for d in 258..=419 {
        let t = year * YEAR + d * DAY;
        for (i, p) in phenology(DEFAULT_SEED, climate, t).iter().enumerate() {
            if i != Species::Pine as usize && p.leaves >= 0.5 && half[i] == 0 {
                half[i] = d;
            }
        }
    }
    half
}

fn paired_springs() {
    println!("spring,species,portland_day,warm_day,days_earlier");
    for year in 0..30 {
        let base = half_cover(Climate::Portland, year);
        let warm = half_cover(Climate::Warm, year);
        for species in [
            Species::Oak,
            Species::Maple,
            Species::Birch,
            Species::Willow,
        ] {
            let i = species as usize;
            let (a, b) = (base[i], warm[i]);
            assert!(
                a > 0 && b > 0,
                "half cover missing for {species:?} in spring {}",
                year + 1
            );
            println!("{},{species:?},{a},{b},{}", year + 1, a as i64 - b as i64);
        }
    }
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--paired") {
        return paired_springs();
    }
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
        let half = half_cover(c, 0);
        println!(
            "{} 50% spring leaf cover by day {half:?} (0 = evergreen)",
            c.label()
        );
    }
}
