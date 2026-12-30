//! Long travelling waves displace the harbour mesh. Smaller wind ripples
//! are filtered by the optical footprint in the two renderers.
//! Frequencies obey the deep-water gravity/capillary dispersion relation.
//! The harbour gauge and the catchment model own the mean water level.
use bevy::{math::vec4, prelude::*};
use district::{Climate, Station};
use std::f32::consts::TAU;

mod harbour;
mod optics;
pub(crate) use harbour::*;
pub(crate) use optics::*;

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

// Long breaking crests and aerated water around submerged pier piles.
// The dose and contact field affect the optics only. The water ledger
// never counts displaced waves, spray or bubbles as new runoff.
pub(crate) const BERTHS: [(f32, f32, f32); 4] = [
    (-52., 5.4, 31.),
    (-6., 8.4, 51.),
    (28., 5.4, 39.),
    (77., 5.4, 58.),
];

/// z, half width, pitch of pile rows, and surviving deck length, metres.
pub(crate) fn decks(state: &district::Snapshot) -> [Vec4; 4] {
    std::array::from_fn(|i| {
        let (z, width, length) = BERTHS[i];
        let loss = state.remains[district::index(119.8, z)].loss_mm;
        let decay = (loss / (1.41 + i as f32 * 0.22)).min(1.);
        vec4(
            z,
            0.5 * width,
            length / (length / 4.).floor(),
            length * (1. - decay * decay),
        )
    })
}

pub(crate) fn aeration(climate: Climate, when: u64, speed: f32) -> Vec4 {
    let axis = bearing(climate, when);
    vec4(
        climate.sea_level_m(when),
        ((speed - 3.) / 14.).clamp(0., 1.),
        axis.cos(),
        axis.sin(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn slope(bands: &[Vec4; COUNT], p: Vec2, width: f32) -> Vec2 {
        Footprint::new(width, Vec3::Y, Vec3::Y)
            .resolve(bands, p, Vec2::X, Vec2::Y)
            .xy()
    }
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
