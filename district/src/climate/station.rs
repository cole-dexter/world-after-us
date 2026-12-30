//! NOAA Jetport hours and Portland gauge. The gauge clock maps month
//! boundaries exactly. Temperature samples are instantaneous and precipitation
//! belongs to the hour *ending* at the report, never to the following one.
use super::*;
use crate::{MEAN_SEA_M, hash};

const HOURS: &[u8; 30 * 360 * 24 * 16] = include_bytes!("../../data/portland-hours.bin");
const TIDES: &[u8; 10958 * 24 * 2] = include_bytes!("../../data/portland-tides.bin");
const RECORD: u64 = 30 * YEAR;
const HOUR: u64 = 3600;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GaugeSource {
    SixMinutes,
    Hourly,
    Gap,
    Synthetic,
}

#[derive(Debug, Clone, Copy)]
pub struct Harbour {
    /// Relative to the fictional street datum, not MSL.
    pub water_m: f32,
    pub source: GaugeSource,
    pub year: u16,
    pub month: u8,
    pub date: u8,
    pub minute: u16,
}

#[derive(Debug, Clone, Copy)]
pub struct Station {
    pub temp_c: Option<f32>,
    pub wind_ms: Option<f32>,
    pub gust_ms: Option<f32>,
    pub direction_deg: Option<f32>,
    pub pressure_kpa: Option<f32>,
    pub humidity: Option<f32>,
    pub sky: Option<f32>,
    pub visibility_km: Option<f32>,
    pub rate_mm_h: Option<f32>,
    pub estimated_rain: bool,
}

fn word(data: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([data[i], data[i + 1]])
}

fn read_air(t: u64) -> Station {
    let i = (t % RECORD / HOUR) as usize * 16;
    let u = |k| word(HOURS, i + k);
    let val = |k, scale| (u(k) != u16::MAX).then_some(u(k) as f32 * scale);
    let rain = u(2);
    Station {
        temp_c: (u(0) != i16::MAX as u16).then_some((u(0) as i16) as f32 * 0.1),
        wind_ms: val(4, 0.1),
        humidity: (HOURS[i + 6] <= 100).then_some(f32::from(HOURS[i + 6]) * 0.01),
        sky: (HOURS[i + 7] <= 8).then_some(f32::from(HOURS[i + 7]) / 8.),
        direction_deg: val(8, 1.),
        visibility_km: val(10, 0.01),
        pressure_kpa: val(12, 0.1),
        gust_ms: val(14, 0.1),
        rate_mm_h: (rain & 0x8000 == 0).then_some((rain & 0x3fff) as f32 * 0.01),
        estimated_rain: rain & 0xc000 != 0,
    }
}
impl Station {
    pub fn at(seconds: u64) -> Self {
        read_air(START + seconds.min(LIMIT))
    }

    /// Hourly grass reference demand in mm/hour. FAO-56 Penman-Monteith
    /// with synthetic shortwave transmission and longwave net loss. Returns
    /// None when humidity is missing so we can apply the older temperature rule.
    pub fn demand(self, t: f32, wind: f32, sun: f32, cloud: f32) -> Option<f32> {
        let rh = self.humidity?;
        let pressure = self.pressure_kpa.unwrap_or(101.1);
        let saturation = 0.6108 * (17.27 * t / (t + 237.3)).exp();
        let slope = 4098. * saturation / (t + 237.3).powi(2);
        let gamma = 0.000665 * pressure;
        let wind_2m = wind * 0.748;
        let radiation =
            0.77 * 3.6 * sun.max(0.) * (1. - 0.72 * cloud.powi(3)) - 0.18 * (1. - 0.8 * cloud);
        let available = radiation * if sun > 0. { 0.9 } else { 0.5 };
        let a = 0.408 * slope * available;
        let b = gamma * 37. / (t + 273.) * wind_2m * saturation * (1. - rh);
        Some(((a + b) / (slope + gamma * (1. + 0.34 * wind_2m))).max(0.))
    }
}

// Each resampled block is three contiguous source years with a fixed origin.
// Both alternative coasts use identical draws for a given seed.
pub(super) fn block_date(seed: u64, date: u64) -> u64 {
    let chunk = 3 * 360;
    (hash(seed ^ (date / chunk).wrapping_mul(23993) ^ 0x6fe9) % 28) * 360 + date % chunk
}

fn fine_month(year: u16, month: u8) -> Option<&'static [u8]> {
    match (year, month) {
        (2007, 4) => Some(include_bytes!("../../data/fine-200704.bin")),
        (2018, 1) => Some(include_bytes!("../../data/fine-201801.bin")),
        (2018, 3) => Some(include_bytes!("../../data/fine-201803.bin")),
        _ => None,
    }
}

fn water(data: &[u8], sec: u64, stride: u64, wrap: bool) -> Option<f32> {
    let i = (sec / stride) as usize;
    let lo = word(data, i * 2) as i16;
    if lo == i16::MIN {
        return None;
    }
    if sec.is_multiple_of(stride) {
        return Some(f32::from(lo) * 0.001);
    }
    let j = if (i + 1) * 2 < data.len() {
        i + 1
    } else if wrap {
        0
    } else {
        return None;
    };
    let hi = word(data, j * 2) as i16;
    if hi == i16::MIN {
        return None;
    }
    let f = (sec % stride) as f32 / stride as f32;
    Some((f32::from(lo) + f * f32::from(hi - lo)) * 0.001)
}

impl Climate {
    pub fn has_gauge(self) -> bool {
        matches!(self, Self::Gauge | Self::Hourly)
    }
    pub fn archived(self) -> bool {
        matches!(
            self,
            Self::Historical | Self::Gauge | Self::Hourly | Self::Sheltered | Self::Exposed
        )
    }

    pub fn harbour(self, sec: u64) -> Harbour {
        // Gregorian source years 1991–2020. 2000 is a leap year.
        let t = (START + sec % RECORD) % RECORD;
        let year = 1991 + (t / YEAR) as u16;
        let month = 1 + (t % YEAR / MONTH) as u8;
        let leap = year.is_multiple_of(4);
        let n_days = match month {
            2 => {
                if leap {
                    29
                } else {
                    28
                }
            }
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        };
        let local = (t % MONTH) * n_days / 30;
        let first = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334][usize::from(month - 1)];
        let start_days = u64::from(year - 1991) * 365
            + u64::from((year - 1989) / 4)
            + first
            + u64::from(month > 2 && leap);
        let mut result = Harbour {
            year,
            month,
            date: 1 + (local / DAY) as u8,
            minute: (local % DAY / 60) as u16,
            water_m: 0.,
            source: GaugeSource::Synthetic,
        };
        if self.has_gauge() {
            if let Some(v) = fine_month(year, month).and_then(|d| water(d, local, 360, false)) {
                result.water_m = MEAN_SEA_M + v;
                result.source = GaugeSource::SixMinutes;
                return result;
            }
            if let Some(v) = water(TIDES, start_days * DAY + local, HOUR, true) {
                result.water_m = MEAN_SEA_M + v;
                result.source = GaugeSource::Hourly;
                return result;
            }
            result.source = GaugeSource::Gap;
        }
        result.water_m = self.harmonic_m(sec);
        result
    }
}

// Two independent fallbacks. Missing instantaneous fields use the daily
// curve. Missing storm timing uses the seeded profile only when the *entire*
// wet day had no usable positive station amount.
pub(super) fn interval(
    t: u64,
    sec_in_hour: u64,
    fallback: (f32, f32, f32),
) -> (Station, f32, f32, f32) {
    let a = read_air(t);
    let b = read_air(t + HOUR);
    let lerp = |x: Option<f32>, y: Option<f32>, f: f32| {
        let x = x.or(y).unwrap_or(f);
        x + (y.unwrap_or(x) - x) * (sec_in_hour as f32 / 3600.)
    };
    (
        a,
        lerp(a.temp_c, b.temp_c, fallback.0),
        lerp(a.wind_ms, b.wind_ms, fallback.1),
        lerp(a.sky, b.sky, fallback.2),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn six_minute_peak_and_ebb_match_station_relative_to_msl() {
        let a = Climate::Gauge.harbour(494443080);
        let b = Climate::Hourly.harbour(494465400);
        assert_eq!((a.year, a.month, a.date, a.minute), (2007, 4, 16, 582));
        assert_eq!(b.minute, 954);
        assert_eq!(a.source, GaugeSource::SixMinutes);
        assert!((a.water_m - MEAN_SEA_M - 2.541).abs() < 1e-5);
        assert!((a.water_m - b.water_m - 3.762).abs() < 1e-5);
        assert!((Climate::Gauge.sea_level_m(494443080 + 30 * YEAR) - a.water_m).abs() < 1e-6);
        assert!(Station::at(494443080).estimated_rain);
    }

    #[test]
    fn archive_hourly_bounds_and_month_clock() {
        let mut air = 0;
        let mut obs = 0;
        for t in (0..RECORD).step_by(3600) {
            let h = Climate::Gauge.harbour(t);
            assert!((-6.8..3.4).contains(&h.water_m));
            if h.source != GaugeSource::Gap {
                obs += 1;
            }
            let s = Station::at(t);
            if let Some(v) = s.temp_c {
                assert!((-70.1..60.1).contains(&v));
                air += 1;
            }
            assert!(s.rate_mm_h.is_none_or(|r| (0.0..164.0).contains(&r)));
        }
        assert!(obs > 230_000 && air > 235_000);
    }

    #[test]
    fn coherent_resampling_and_wind_dependent_demand() {
        for date in [0, 1, 45, 477, 1078, 1080, 18123, 355000] {
            assert_eq!(block_date(17, date) % 360, date % 360);
            assert!(block_date(17, date) < 30 * 360);
        }
        let mut s = Station::at(0);
        s.humidity = Some(0.4);
        let e = |v| s.demand(20., v, 0.8, 0.2).unwrap();
        assert!(e(4.) > e(1.) && e(4.) < 2.);
    }
}
