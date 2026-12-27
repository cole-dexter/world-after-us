//! Long travelling waves displace the harbour mesh. Smaller wind ripples
//! are filtered by the optical footprint in the two renderers.
//! Frequencies obey the deep-water gravity/capillary dispersion relation.
//! The harbour gauge and the catchment model own the mean water level.
use bevy::{math::vec4, prelude::*};
use district::{Climate, Station};
use std::f32::consts::TAU;

mod harbour;
pub(crate) use harbour::*;

pub const COUNT: usize = 10;
// Wavelength (m), angular spread from the downwind direction (rad), relative
// steepness, starting phase (rad). Short opposing ripples break up long runs.
const BANDS: [(f32, f32, f32, f32); COUNT] = [
    (7.65, -0.14, 0.26, 4.5),
    (4.78, 0.22, 0.50, 0.4),
    (3.57, -0.33, 0.36, 2.8),
    (2.04, 0.44, 0.58, 5.6),
    (1.21, 0.09, 0.47, 3.1),
    (0.847, -0.69, 0.54, 0.3),
    (0.568, 0.87, 0.38, 2.4),
    (0.340, -0.13, 0.50, 1.5),
    (0.187, 1.18, 0.42, 4.55),
    (0.092, -1.57, 0.38, 5.4),
];

/// Wave vector, phase at the shutter and signed amplitude (metres).
/// Precomputing the coefficients gives the two render paths identical waves.
pub fn train(climate: Climate, when: u64, speed: f32, motion: f32) -> [Vec4; COUNT] {
    spectrum(bearing(climate, when), speed, motion)
}

fn bearing(climate: Climate, when: u64) -> f32 {
    let bearing = if climate == Climate::Hourly {
        Station::at(when).direction_deg.unwrap_or(254.)
    } else {
        254.
    };
    district::downwind_radians(bearing)
}

fn spectrum(axis: f32, speed: f32, t: f32) -> [Vec4; COUNT] {
    let wind = (speed / 13.).clamp(0., 1.55);
    let power = 0.014 + 0.083 * wind;
    BANDS.map(|(wave, bend, weight, initial)| {
        let k = TAU / wave;
        let omega = (9.81 * k + 0.000073 * k.powi(3)).sqrt();
        let (s, c) = (axis + bend).sin_cos();
        let fetch = (0.6 + 1.26 * wind - 0.057 * wave).clamp(0.16, 1.);
        let angle = (initial - omega * t).rem_euclid(TAU);
        vec4(k * c, k * s, angle, -power * weight * fetch / k)
    })
}

#[inline]
pub fn slope(bands: &[Vec4; COUNT], p: Vec2, width: f32) -> Vec2 {
    let mut offset = Vec2::ZERO;
    for v in bands {
        let k = v.xy();
        // Gaussian filtering of the wave footprint suppresses unresolved glints.
        let blur = k.length_squared() * width * width;
        let response = 1. / (1. + 0.137 * blur + 0.014 * blur * blur);
        offset += k * (v.w * (p.dot(k) + v.z).cos() * response);
    }
    offset
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_slope_is_the_negative_derivative_of_height_at_the_same_time() {
        let train = spectrum(2.4, 10.3, 56.);
        let height = |p: Vec2| {
            train
                .iter()
                .map(|b| -b.w * (b.xy().dot(p) + b.z).sin())
                .sum::<f32>()
        };
        for i in 1..50 {
            let p = Vec2::new(i as f32 * 0.041, 0.15);
            let slope = slope(&train, p, 0.);
            for axis in [Vec2::X, Vec2::Y] {
                let change = (height(p + axis * 0.0003) - height(p - axis * 0.0003)) / 0.0006;
                assert!((slope.dot(axis) + change).abs() < 0.00045);
            }
        }
    }
    #[test]
    fn wind_changes_the_spectrum_and_subpixel_ripples_average_out() {
        let train = spectrum(0.3, 15., 77.);
        let wind = spectrum(0.3, 1., 77.);
        let other = spectrum(1.3, 15., 77.);
        for i in 0..COUNT {
            assert!(train[i].w.abs() > wind[i].w.abs());
            assert!(train[i].xy().perp_dot(other[i].xy()) > 0.);
        }
        assert!(slope(&train, Vec2::Y, 86.).length() < 0.0001);
    }
}
