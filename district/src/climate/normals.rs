//! NOAA U.S. 1991–2020 monthly normals, Portland International Jetport,
//! Maine (USW00014764). The last two columns are withheld for evaluation.
use super::{Day, daily, sample};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Climate {
    #[default]
    Bellwater,
    Portland,
    Warm,
    HighWater,
    Historical,
    Sheltered,
    Exposed,
    Gauge,
    Hourly,
}

/// Mean °F, precipitation in inches, days with >= .01 inch, >= 1 inch,
/// days with minimum temperature <= 32 °F. Calendar totals are preserved.
pub const PORTLAND: [[f32; 5]; 12] = [
    [24.0, 3.50, 11.2, 0.8, 29.3],
    [26.2, 3.54, 10.2, 0.9, 26.1],
    [34.1, 4.08, 11.3, 0.8, 24.5],
    [44.6, 4.41, 11.1, 1.2, 11.9],
    [54.9, 3.67, 12.5, 0.7, 0.7],
    [64.3, 4.15, 11.7, 1.0, 0.0],
    [70.4, 3.43, 10.8, 0.7, 0.0],
    [69.2, 3.57, 9.4, 0.9, 0.0],
    [61.6, 3.77, 9.3, 1.0, 0.1],
    [50.3, 5.25, 10.9, 1.4, 6.3],
    [40.0, 4.25, 10.7, 1.2, 18.3],
    [30.3, 4.50, 12.3, 1.3, 26.7],
];

impl Climate {
    pub fn label(self) -> &'static str {
        match self {
            Self::Bellwater => "Bellwater",
            Self::Portland => "Portland normals",
            Self::Warm => "Portland +3°C",
            Self::HighWater => "High water +0.8 m",
            Self::Historical => "Portland 1991-2020",
            Self::Sheltered => "Sheltered coast",
            Self::Exposed => "Exposed coast",
            Self::Gauge => "Portland tide record",
            Self::Hourly => "Portland hourly",
        }
    }

    pub(super) fn day(self, seed: u64, day: u64) -> Day {
        if matches!(self, Self::Sheltered | Self::Exposed) {
            let resampled = super::station::block_date(seed, day);
            return super::archive::portland(seed, resampled);
        }
        if self.archived() {
            return super::archive::portland(seed, day);
        }
        let mut d = daily(seed, day);
        if self == Self::Bellwater {
            return d;
        }
        let m = (day % 360 / 30) as usize;
        let [normal, inches, wet, ..] = PORTLAND[m];
        // A centred daily slope leaves the mean of each 30-day month unchanged.
        let slope = (PORTLAND[(m + 1) % 12][0] - PORTLAND[(m + 11) % 12][0]) / 60.;
        let t = (normal + slope * ((day % 30) as f32 - 14.5) - 32.) / 1.8;
        let key = seed ^ day.wrapping_mul(706_903);
        let front = sample(seed ^ (day / 4).wrapping_mul(1_000_003));
        // Upper tail of the weighted pair of uniforms. Preserve clustered
        // four-day fronts at a known wet-day frequency.
        let storm = sample(key ^ 2) * 0.62 + front * 0.38;
        let prob = if storm > 0.62 {
            (1. - storm).powi(2) / (2. * 0.62 * 0.38)
        } else if storm > 0.38 {
            (0.81 - storm) / 0.62
        } else {
            1. - storm.powi(2) / (2. * 0.62 * 0.38)
        };
        // A shifted, skewed wet-day distribution. E[u² (−ln v)] = 1/3.
        let depth = 3. * sample(key ^ 3).powi(2) * -(1. - sample(key ^ 83)).ln();
        d.rain = if prob < wet / 30. {
            0.254 + depth * (25.4 * inches / wet - 0.254)
        } else {
            0.
        };
        d.cloud = if d.rain > 0. {
            0.74 + 0.26 * front
        } else {
            (0.05 + 0.9 * storm - 0.16 * d.summer).clamp(0.05, 0.85)
        };
        d.wind = 0.6 + 4. * sample(key ^ 7) + 5. * front * d.cloud;
        d.mean = t
            + (sample(key ^ 4) - front) * (12. - 5. * d.summer)
            + if self == Self::Warm { 3. } else { 0. };
        d
    }
}
