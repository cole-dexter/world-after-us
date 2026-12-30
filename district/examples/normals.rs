//! Compare calendar-month weather totals with a coastal reference station.
//! Sample independent of the five-day water integrator.
use district::{Climate, DAY, DEFAULT_SEED, PORTLAND, YEAR};
fn main() {
    // Start at the first complete January. The clock starts on May 23, 16:24.
    let first = YEAR - (142 * DAY + 16 * 3600 + 24 * 60);
    let years = 100;
    for c in [Climate::Bellwater, Climate::Portland, Climate::Warm] {
        let mut months = [[0_f64; 5]; 12];
        for d in 0..360 * years {
            let mut temp = 0.;
            let mut min = f64::INFINITY;
            let mut total = 0.;
            for i in 0..96 {
                let w = c.weather(DEFAULT_SEED, first + d * DAY + i * 900 + 450);
                temp += w.temp_c as f64 / 96.;
                min = min.min(w.temp_c as f64);
                total += w.rain_mm_h as f64 * 0.25;
            }
            for (k, v) in [
                temp / 30.,
                total,
                f64::from(total >= 0.254),
                f64::from(total >= 25.4),
                f64::from(min <= 0.),
            ]
            .into_iter()
            .enumerate()
            {
                months[(d % 360 / 30) as usize][k] += v / years as f64;
            }
        }
        let mut measured = [0.; 5];
        let mut reference = [0.; 5];
        let mut mae = [0.; 5];
        println!(
            "{}   C / precipitation (mm) / wet days / 25.4 mm days / freezing lows",
            c.label()
        );
        for (i, (row, n)) in months.into_iter().zip(PORTLAND).enumerate() {
            let expected = [(n[0] - 32.) / 1.8, n[1] * 25.4, n[2], n[3], n[4]];
            println!("{:02}  {:.2?}", i + 1, row);
            for k in 0..5 {
                let divisor = if k == 0 { 12. } else { 1. };
                reference[k] += expected[k] as f64 / divisor;
                measured[k] += row[k] / divisor;
                mae[k] += (row[k] - expected[k] as f64).abs() / 12.;
            }
        }
        println!(
            "Monthly MAE {:.3?}\nAnnual model {:.3?}\nAnnual NOAA {:.3?}",
            mae, measured, reference
        );
    }
}
