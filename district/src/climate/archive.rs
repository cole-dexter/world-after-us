//! 360-day records derived by scripts/check_observations.py.
//! Only the NOAA temperature, water and wind records ship in the application.
use super::{Day, daily};

const PORTLAND_DAILY: &[u8; 30 * 360 * 8] = include_bytes!("../../data/portland.bin");

pub(super) fn portland(seed: u64, date: u64) -> Day {
    observation(PORTLAND_DAILY, seed, date % (30 * 360))
}

pub(super) fn observation(data: &[u8], seed: u64, date: u64) -> Day {
    let i = date as usize * 8;
    let val = |k: usize| [data[i + k], data[i + k + 1]];
    let lo = i16::from_le_bytes(val(0)) as f32 * 0.1;
    let hi = i16::from_le_bytes(val(2)) as f32 * 0.1;
    let rain = u16::from_le_bytes(val(4)) as f32 * 0.1;
    let wind = u16::from_le_bytes(val(6)) as f32 * 0.1;
    // Observations have no sub-day timing. Derive onset and duration
    // from the same district key, and cloud from the event and a front.
    let mut day = daily(seed, date);
    day.mean = (hi + lo) * 0.5;
    day.observed_range = Some((hi - lo) * 0.5);
    day.rain = rain;
    day.wind = wind;
    if rain > 0. {
        day.cloud = 0.74 + 0.26 * day.cloud;
    } else {
        day.cloud = day.cloud.min(0.73);
    }
    day
}

#[cfg(test)]
mod tests {
    use super::super::{Climate, DAY, START, YEAR};
    use super::*;
    use crate::{DEFAULT_SEED, STEP, Timeline};

    #[test]
    fn all_historical_precipitation_reaches_the_hourly_solver() {
        let climate = Climate::Historical;
        let mut water = 0_f64;
        for t in (0..30 * YEAR).step_by(STEP as usize) {
            let m = climate.forcing(DEFAULT_SEED, t);
            water += f64::from(m.rain + m.snow.snowfall);
        }
        assert!((water - 36666.6).abs() < 0.02, "{water}");
        for date in 1..360 * 30 {
            let d = portland(DEFAULT_SEED, date);
            let prev = portland(DEFAULT_SEED, date - 1);
            let amp = d.observed_range.unwrap();
            let temp = |hour| super::super::temperature(prev, d, hour);
            assert!((temp(15.) - temp(3.) - 2. * amp).abs() < 1e-4);
            assert!((temp(0.) - super::super::temperature(prev, prev, 24.)).abs() < 1e-4);
        }
        for t in [0, 100 * DAY, YEAR - START, YEAR] {
            let a = climate.weather(DEFAULT_SEED, t);
            let b = climate.weather(DEFAULT_SEED, t + 30 * YEAR);
            assert_eq!(
                (a.temp_c, a.rain_mm_h, a.wind_ms),
                (b.temp_c, b.rain_mm_h, b.wind_ms)
            );
        }
    }

    #[test]
    fn historical_forcing_replays_through_save_and_rewind() {
        let mut a = Timeline::scenario(DEFAULT_SEED, Climate::Historical);
        a.seek(2 * STEP);
        let mut old = a.now.clone();
        old.version = 5;
        assert!(Timeline::load(old).is_err());
        let mut b = Timeline::load(a.now.clone()).unwrap();
        a.seek(STEP * 5);
        b.seek(STEP);
        b.seek(STEP * 5);
        assert_eq!(a.now.cells, b.now.cells);
    }
}
