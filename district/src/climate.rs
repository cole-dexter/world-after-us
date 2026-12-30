//! A 360-day calendar keeps month and anniversary boundaries exact at all speeds.
use crate::{sample, unit};

pub const DAY: u64 = 86_400;
pub const MONTH: u64 = DAY * 30;
pub const YEAR: u64 = MONTH * 12;
pub const STEP: u64 = DAY * 5;
pub const MAX_YEAR: u64 = 1_000;
pub const LIMIT: u64 = YEAR * MAX_YEAR;
/// Calendar phase at abandonment. Day 0 of the civil calendar is 1 January.
const START: u64 = MONTH * 4 + 22 * DAY + 16 * 3600 + 24 * 60;
pub const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

#[derive(Clone, Copy, Debug)]
pub struct Weather {
    pub hour: f32,
    pub month: usize,
    pub date: u64,
    pub summer: f32,
    pub cloud: f32,
    pub rain_mm_h: f32,
    /// Expected fraction of precipitation assigned to snow, 0..1.
    pub solid_fraction: f32,
    pub temp_c: f32,
    pub wind_ms: f32,
    pub daylight: f32,
    pub sun_height: f32,
    pub declination: f32,
}

// Parabolic annual and diurnal temperature forcing. The solar path is
// computed separately for the sky and the district's light access cache.
fn peak(t: f32) -> f32 {
    let x = (t + 0.5).rem_euclid(1.) - 0.5;
    if x.abs() < 0.25 {
        1. - 16. * x * x
    } else {
        16. * (0.5 - x.abs()).powi(2) - 1.
    }
}

#[derive(Clone, Copy, Debug)]
struct Day {
    summer: f32,
    mean: f32,
    observed_range: Option<f32>,
    rain: f32,
    onset: f32,
    duration: f32,
    cloud: f32,
    wind: f32,
}

mod archive;
mod station;
pub use station::{GaugeSource, Harbour, Station};
mod normals;
pub use normals::{Climate, PORTLAND};
#[path = "phenology.rs"]
mod phenology;
pub use phenology::*;

fn daily(seed: u64, day: u64) -> Day {
    let key = seed ^ day.wrapping_mul(706_903);
    let summer = 0.5 + 0.5 * peak(((day % 360) as f32 - 190.) / 360.);
    let front = sample(seed ^ (day / 4).wrapping_mul(1_000_003));
    let storm = sample(key ^ 2) * 0.62 + front * 0.38;
    let rain = if storm > 0.56 + 0.08 * summer {
        1. + 20. * sample(key ^ 3).powi(2)
    } else {
        0.
    };
    let cloud = if rain > 0. {
        0.74 + 0.26 * front
    } else {
        (0.05 + 0.9 * storm - 0.16 * summer).clamp(0.05, 0.85)
    };
    let mean = 0.5 + 22. * summer + 6. * (sample(key ^ 4) - 0.5) + 6. * (0.5 - front);
    Day {
        summer,
        mean,
        observed_range: None,
        rain,
        cloud,
        onset: 1. + sample(key ^ 5) * 11.,
        duration: 3. + sample(key ^ 6) * 8.,
        wind: 0.6 + 4. * sample(key ^ 7) + 5. * front * cloud,
    }
}

// Blend the daily mean and cloud together through the morning. This keeps
// the temperature continuous at midnight, including under a changing front.
fn temperature(previous: Day, d: Day, hour: f32) -> f32 {
    if let Some(amplitude) = d.observed_range {
        let shape = peak((hour - 15.) / 24.);
        let value = d.mean + amplitude * shape;
        // Close the curve at midnight, keeping 03:00 and 15:00 fixed.
        if hour < 3. {
            let midnight = previous.mean + previous.observed_range.unwrap_or(0.) * peak(9. / 24.);
            return midnight + (value - midnight) * (hour / 3.);
        }
        return value;
    }
    let blend = (hour / 8.).min(1.);
    let cloud = previous.cloud + (d.cloud - previous.cloud) * blend;
    previous.mean + (d.mean - previous.mean) * blend + (5. - 3. * cloud) * peak((hour - 15.) / 24.)
}

/// Fraction of precipitation falling as snow, from all snow at -1°C to
/// all rain at +1°C. Daily climatologies and missing humidity use this rule.
pub fn snow_fraction(temp_c: f32) -> f32 {
    unit(0.5 - 0.5 * temp_c)
}

/// Portland event probability estimated from unambiguous SN and RA codes
/// through June 2010. Treat that expectation as the fraction of the water
/// input. Temperature-only forcing remains the fallback for unreported RH.
pub fn phase_fraction(temp_c: f32, rh: Option<f32>) -> f32 {
    let Some(h) = rh.filter(|r| (0.20..=1.).contains(r)) else {
        return snow_fraction(temp_c);
    };
    let score = -0.20695 - 1.62931 * temp_c + 9.06576 * (1. - h);
    if score >= 4.6 || temp_c <= -6. {
        1.
    } else if score <= -4.6 || temp_c >= 8. {
        0.
    } else {
        1. / (1. + (-score).exp())
    }
}

pub fn weather(seed: u64, seconds: u64) -> Weather {
    Climate::Bellwater.weather(seed, seconds)
}

impl Climate {
    pub fn weather(self, seed: u64, seconds: u64) -> Weather {
        let t = START + seconds;
        let hour = (t % DAY) as f32 / 3600.;
        let day = t / DAY;
        let d = self.day(seed, day);
        let fraction = hour / 24.;
        let previous = self.day(seed, day - 1);
        let blend = (fraction * 3.).min(1.);
        let temp = temperature(previous, d, hour);
        let rain = if hour >= d.onset && hour < d.onset + d.duration {
            d.rain / d.duration
        } else {
            0.
        };
        let declination = crate::declination((day % 360) as f32 + fraction);
        let height = crate::solar_direction(hour, declination)[1];
        let cloud = previous.cloud + (d.cloud - previous.cloud) * blend;
        let wind = previous.wind + (d.wind - previous.wind) * blend;
        let mut humidity = None;
        let (temp, wind, cloud, rain) = if self == Self::Hourly {
            let (station, temp, wind, cloud) = station::interval(t, t % 3600, (temp, wind, cloud));
            humidity = station.humidity;
            (temp, wind, cloud, station.rate_mm_h.unwrap_or(rain))
        } else {
            (temp, wind, cloud, rain)
        };
        Weather {
            hour,
            month: (t % YEAR / MONTH) as usize,
            date: day % 30 + 1,
            summer: d.summer,
            cloud,
            rain_mm_h: rain,
            temp_c: temp,
            solid_fraction: phase_fraction(temp, humidity),
            wind_ms: wind,
            daylight: unit(height * 4. + 0.2),
            sun_height: height,
            declination,
        }
    }
}
#[derive(Default, Clone, Copy, Debug)]
pub struct Forcing {
    /// Liquid precipitation, water-equivalent snowfall and potential ET, mm.
    pub rain: f32,
    pub snow: Snow,
    pub et: f32,
    /// Thaw crossings per day, capped at one.
    pub frost: f32,
    pub growing: f32,
    pub warmth: f32,
    pub wind: f32,
}

// Keep the original arithmetic and operation order for old timelines.
pub(crate) fn legacy_forcing(seed: u64, start_seconds: u64) -> Forcing {
    let start = start_seconds + START;
    let mut acc = Forcing::default();
    // Split storms between the two partial civil days at either end.
    for day in start / DAY..=(start + STEP) / DAY {
        let d = daily(seed, day);
        let a = start.saturating_sub(day * DAY) as f32 / 3600.;
        let b = ((start + STEP - day * DAY) as f32 / 3600.).min(24.);
        let dt = (b - a) / 24.;
        acc.rain += d.rain * (unit((b - d.onset) / d.duration) - unit((a - d.onset) / d.duration));
        acc.et += dt * (0.45 + (0.16 * d.mean).max(0.) * (1.25 - 0.58 * d.cloud));
        acc.frost += dt * f32::from(d.mean.abs() < 3.5) / 5.;
        acc.growing += dt * unit((d.mean - 4.) / 15.) / 5.;
        acc.warmth += dt * unit((d.mean + 6.) / 25.) / 5.;
        acc.wind = acc.wind.max(d.wind);
    }
    acc
}

// Temperature-index melt rates in mm of water per positive degree-day.
// Four exposure classes keep the subdaily integration independent of cell count.
const MELT_RATES: [f32; 4] = [1.75, 2.25, 2.75, 3.25];

#[derive(Default, Clone, Copy, Debug)]
struct Pack {
    /// Snow deposited during this step that has survived subsequent melt.
    remaining: f32,
    /// Unused heat can remove snow present at the start but never later snow.
    old_melt: f32,
}

#[derive(Default, Clone, Copy, Debug)]
pub struct Snow {
    pub snowfall: f32,
    classes: [Pack; MELT_RATES.len()],
}

impl Snow {
    // Each interval maps starting storage s to max(0, s + fall - melt).
    // Composing those functions yields max(0, s - old_melt) + remaining.
    // This is equivalent to an hourly sweep for every possible starting pack.
    pub(crate) fn advance(&mut self, fall: f32, degree_days: f32) {
        self.snowfall += fall;
        for (pack, rate) in self.classes.iter_mut().zip(MELT_RATES) {
            let next = pack.remaining + fall - rate * degree_days;
            pack.remaining = next.max(0.);
            pack.old_melt += (-next).max(0.);
        }
    }

    pub(crate) fn melt(&self, initial: &mut f32, light: f32) -> f32 {
        let i = ((unit(light) * MELT_RATES.len() as f32) as usize).min(MELT_RATES.len() - 1);
        let pack = self.classes[i];
        let old = pack.old_melt.min(*initial);
        *initial = (*initial - old) + pack.remaining;
        old + (self.snowfall - pack.remaining)
    }
}

pub fn forcing(seed: u64, start_seconds: u64) -> Forcing {
    Climate::Bellwater.forcing(seed, start_seconds)
}

impl Climate {
    pub fn forcing(self, seed: u64, start_seconds: u64) -> Forcing {
        accumulate(seed, self, start_seconds, STEP, |_, _, _, _, _| {})
    }
}

// Emit hourly intervals split at storm edges. The water solver folds adjacent
// intervals into events without a second, inconsistent weather generator.
pub(crate) fn accumulate(
    seed: u64,
    climate: Climate,
    start_seconds: u64,
    duration: u64,
    mut interval: impl FnMut(f32, f32, f32, f32, f32),
) -> Forcing {
    let start = start_seconds + START;
    let end = start + duration;
    let mut acc = Forcing::default();
    let mut crossings = 0;
    let mut previous = climate.day(seed, start / DAY - 1);
    for day in start / DAY..=(end - 1) / DAY {
        let d = climate.day(seed, day);
        let mut a = start.saturating_sub(day * DAY) as f32 / 3600.;
        let last = (end - day * DAY).min(DAY) as f32 / 3600.;
        if climate != Climate::Hourly {
            acc.wind = acc.wind.max(d.wind);
        }
        let mut temp = temperature(previous, d, a);
        if climate == Climate::Hourly {
            let sec = (a * 3600.).round() as u64;
            temp = station::interval(day * DAY + sec, sec % 3600, (temp, d.wind, d.cloud)).1;
        }
        while a < last {
            // At most one hour. Split exactly at the storm edges so that
            // a partial hour contributes only the precipitation it receives.
            let mut b = (a.floor() + 1.).min(last);
            for edge in [d.onset, d.onset + d.duration] {
                if edge > a {
                    b = b.min(edge);
                }
            }
            let mut next = temperature(previous, d, b);
            let mid = (a + b) * 0.5;
            let mut t = temperature(previous, d, mid);
            let dt = (b - a) / 24.;
            let mut precipitation = if a >= d.onset && a < d.onset + d.duration {
                d.rain * ((b - a) / d.duration)
            } else {
                0.
            };
            let cloud = previous.cloud + (d.cloud - previous.cloud) * (mid / 8.).min(1.);
            let mut et = dt * (0.45 + (0.16 * t).max(0.) * (1.25 - 0.58 * cloud));
            let mut humidity = None;
            if climate == Climate::Hourly {
                let base = day * DAY + a.floor() as u64 * 3600;
                let (station, temp, wind, sky) = station::interval(
                    base,
                    ((mid - a.floor()) * 3600.).round() as u64,
                    (t, d.wind, cloud),
                );
                humidity = station.humidity;
                t = temp;
                next = station::interval(
                    base,
                    ((b - a.floor()) * 3600.).round() as u64,
                    (next, d.wind, cloud),
                )
                .1;
                if let Some(rate) = station.rate_mm_h {
                    precipitation = rate * (b - a);
                }
                let decl = crate::declination((day % 360) as f32 + mid / 24.);
                let sun = crate::solar_direction(mid, decl)[1];
                et = station.demand(t, wind, sun, sky).map_or_else(
                    || dt * (0.45 + (0.16 * t).max(0.) * (1.25 - 0.58 * sky)),
                    |rate| rate * (b - a),
                );
                acc.wind = acc.wind.max(wind);
            }
            crossings += u32::from(temp <= 0. && next > 0.);
            let snow = phase_fraction(t, humidity) * precipitation;
            acc.rain += precipitation - snow;
            // Selected against 250 paired positive water-equivalent and
            // depth reports through June 2010. Heating is one melt dose
            // shared by the pack, channels and branch interception.
            let melt = dt * t.max(0.) * if climate == Climate::Hourly { 0.8 } else { 1. };
            acc.snow.advance(snow, melt);
            interval(b - a, precipitation - snow, snow, melt, et);
            acc.et += et;
            acc.growing += dt * unit((t - 4.) / 15.) / 5.;
            acc.warmth += dt * unit((t + 6.) / 25.) / 5.;
            temp = next;
            a = b;
        }
        previous = d;
    }
    acc.frost = unit(crossings as f32 / 5.);
    acc
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unused_melt_cannot_remove_later_snowfall() {
        let mut early_thaw = Snow::default();
        early_thaw.advance(0., 5.);
        early_thaw.advance(6., 0.);
        let mut late_thaw = Snow::default();
        late_thaw.advance(6., 0.);
        late_thaw.advance(0., 5.);
        let (mut first, mut second) = (2., 2.);
        assert_eq!(early_thaw.melt(&mut first, 0.5), 2.);
        assert_eq!(late_thaw.melt(&mut second, 0.5), 8.);
        assert_eq!(first, 6.);
        assert_eq!(second, 0.);
    }

    #[test]
    fn compact_thaw_matches_explicit_interval_replay() {
        let series = [
            (1., 0.2),
            (0., 1.3),
            (8., 0.),
            (2., 0.25),
            (0., 3.),
            (5., 0.1),
        ];
        let mut summary = Snow::default();
        for (fall, heat) in series {
            summary.advance(fall, heat);
        }
        for (i, rate) in MELT_RATES.iter().enumerate() {
            for initial in [0., 1., 8., 10., 100.] {
                let mut expected = initial;
                for (fall, heat) in series {
                    expected = (expected + fall - rate * heat).max(0.);
                }
                let mut actual = initial;
                let melted = summary.melt(&mut actual, (i as f32 + 0.5) / MELT_RATES.len() as f32);
                assert!((actual - expected).abs() < 1e-5);
                assert!((initial + summary.snowfall - actual - melted).abs() < 1e-5);
            }
        }
    }

    #[test]
    fn splitting_storm_phases_preserves_total_input() {
        for seed in [0, crate::DEFAULT_SEED, u64::MAX] {
            for start in (0..YEAR).step_by(STEP as usize) {
                let current = forcing(seed, start);
                let original = legacy_forcing(seed, start);
                let error = current.rain + current.snow.snowfall - original.rain;
                assert!(error.abs() < 0.0001);
            }
        }
    }
}
