//! A 360-day calendar keeps month and anniversary boundaries exact at all speeds.
use crate::{sample, unit};

pub const DAY: u64 = 86_400;
pub const MONTH: u64 = DAY * 30;
pub const YEAR: u64 = MONTH * 12;
pub const STEP: u64 = DAY * 5;
pub const LIMIT: u64 = YEAR * 500;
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
    pub temp_c: f32,
    pub wind_ms: f32,
    pub daylight: f32,
    pub sun_height: f32,
}

// Parabolic approximation for annual and diurnal forcing. Only presentation
// code uses trigonometry, so the discrete simulation avoids platform libm drift.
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
    rain: f32,
    onset: f32,
    duration: f32,
    cloud: f32,
    wind: f32,
}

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
        rain,
        cloud,
        onset: 1. + sample(key ^ 5) * 11.,
        duration: 3. + sample(key ^ 6) * 8.,
        wind: 0.6 + 4. * sample(key ^ 7) + 5. * front * cloud,
    }
}

pub fn weather(seed: u64, seconds: u64) -> Weather {
    let t = START + seconds;
    let hour = (t % DAY) as f32 / 3600.;
    let day = t / DAY;
    let d = daily(seed, day);
    let fraction = hour / 24.;
    let previous = daily(seed, day - 1);
    let blend = (fraction * 3.).min(1.);
    let temp = previous.mean
        + (d.mean - previous.mean) * blend
        + (5. - 3. * d.cloud) * peak((hour - 15.) / 24.);
    let rain = if hour >= d.onset && hour < d.onset + d.duration {
        d.rain / d.duration
    } else {
        0.
    };
    let height = peak((hour - 12.) / 24.) * 0.66 + (d.summer - 0.5) * 0.46;
    let cloud = previous.cloud + (d.cloud - previous.cloud) * blend;
    Weather {
        hour,
        month: (t % YEAR / MONTH) as usize,
        date: day % 30 + 1,
        summer: d.summer,
        cloud,
        rain_mm_h: rain,
        temp_c: temp,
        wind_ms: previous.wind + (d.wind - previous.wind) * blend,
        daylight: unit(height * 4. + 0.2),
        sun_height: height,
    }
}

#[derive(Default, Clone, Copy, Debug)]
pub struct Forcing {
    /// Five-day totals, in mm, and fraction of days with a freeze/thaw.
    pub rain: f32,
    pub et: f32,
    pub frost: f32,
    pub growing: f32,
    pub warmth: f32,
    pub wind: f32,
}

pub fn forcing(seed: u64, start_seconds: u64) -> Forcing {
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
