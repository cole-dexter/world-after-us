//! Daily cross-check against a withheld NOAA variable. No observation of
//! snow depth enters the programme below or the simulation.
use district::{Climate, DAY, DEFAULT_SEED, MONTH, Surface, Timeline, WaterView, YEAR};

fn main() {
    let climate = Climate::Hourly;
    let mut t = Timeline::scenario(DEFAULT_SEED, climate);
    let mut view = WaterView::new(&t.map, &t.now);
    // Same civil origin as climate.rs. Read one *model* noon per day,
    // matching the midpoint mapping used by station_pack.py.
    let epoch = 4 * MONTH + 22 * DAY + 16 * 3600 + 24 * 60;
    println!(
        "model_day,date,seconds,temp_c,district_mm,streets_mm,gardens_mm,roofs_mm,open_mm,n_open"
    );
    for day in (epoch / DAY + 1)..30 * 360 {
        let s = day * DAY + DAY / 2 - epoch;
        t.seek(s);
        let stamp = climate.harbour(s);
        assert_eq!(stamp.year as u64, 1991 + day / 360);
        assert_eq!(stamp.month as u64, 1 + day % 360 / 30);
        assert!(s - t.now.seconds < district::STEP);
        let air = climate.weather(DEFAULT_SEED, s);
        let cells = view.at(&t.map, &t.now, s);
        let mut counts = [0; 5];
        let mut swe = [0.; 5];
        for (i, c) in cells.iter().enumerate() {
            let site = &t.map.sites[i];
            for (k, include) in [
                true,
                site.surface.road(),
                site.surface == Surface::Garden,
                site.surface == Surface::Roof,
                site.surface.soil() && c.tree < 0.025 && c.scrub < 0.12,
            ]
            .into_iter()
            .enumerate()
            {
                if include {
                    counts[k] += 1;
                    swe[k] += f64::from(c.snow);
                }
            }
        }
        assert!(counts.iter().all(|&n| n > 0));
        print!(
            "{day},{:04}-{:02}-{:02},{s},{:.3}",
            stamp.year, stamp.month, stamp.date, air.temp_c
        );
        for (n, total) in counts.into_iter().zip(swe) {
            print!(",{:.6}", total / n as f64);
        }
        println!(",{}", counts[4]);
    }
    assert_eq!(t.now.seconds / (YEAR * 30), 0);
}
