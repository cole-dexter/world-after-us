//! Resolution check, not field calibration. Resample the public weather API
//! independently of the climate integrator over a reproducible century.
use district::{DEFAULT_SEED, STEP, YEAR, forcing, snow_fraction, weather};

fn main() {
    let mut max_error = [0_f64; 2];
    let mut absolute_error = [0_f64; 2];
    let mut reference = [0_f64; 2];
    let mut integrated = [0_f64; 2];
    let mut different = 0_u64;
    let steps = 100 * YEAR / STEP;
    let seed = DEFAULT_SEED;
    for i in 0..steps {
        let start = i * STEP;
        let f = forcing(seed, start);
        let mut t = start;
        let mut sampled = [0_f64; 2];
        let mut crossings = 0;
        let mut frozen = weather(seed, t).temp_c <= 0.;
        while t < start + STEP {
            let air = weather(seed, t + 150);
            let amount = f64::from(air.rain_mm_h) / 12.;
            let solid = amount * f64::from(snow_fraction(air.temp_c));
            sampled[0] += amount - solid;
            sampled[1] += solid;
            t += 300;
            let cold = weather(seed, t).temp_c <= 0.;
            crossings += u32::from(frozen && !cold);
            frozen = cold;
        }
        different += u64::from(f.frost != crossings.min(5) as f32 / 5.);
        for (k, mm) in [f.rain, f.snow.snowfall].into_iter().enumerate() {
            reference[k] += sampled[k];
            integrated[k] += f64::from(mm);
            let delta = (sampled[k] - f64::from(mm)).abs();
            max_error[k] = max_error[k].max(delta);
            absolute_error[k] += delta;
        }
    }
    println!("Seed {seed}, {steps} five-day intervals, five-minute reference");
    for (k, name) in ["Rain", "Snow water"].into_iter().enumerate() {
        println!(
            "{} (mm)  model {:.3}  reference {:.3}  mean absolute error {:.5}  maximum {:.5}",
            name,
            integrated[k],
            reference[k],
            absolute_error[k] / steps as f64,
            max_error[k]
        );
    }
    println!("Thaw index differed in {different} intervals");
}
