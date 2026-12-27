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

/// Bend the short crests across the fetch. Transform the sampled slope
/// back with the transpose Jacobian of the same distortion.
pub(crate) fn chop(bands: &[Vec4; COUNT], p: Vec2, width: f32, t: f32) -> Vec2 {
    let a = Vec2::new(0.87, 1.08);
    let b = Vec2::new(1.39, -0.62);
    let (s, c) = (a.dot(p) + t * (TAU / 16.)).sin_cos();
    let (u, v) = (b.dot(p) - t * (TAU / 24.)).sin_cos();
    let n = slope(bands, p + Vec2::new(s, v) * 0.21, width);
    n + 0.21 * (n.x * c * a - n.y * u * b)
}

pub(crate) fn wash(
    p: Vec3,
    docks: &[Vec4; 4],
    tide: Vec4,
    t: f32,
    noise: impl Fn(Vec2) -> f32,
) -> f32 {
    let x = p.x - 119.8;
    if x < -1.6 || x > 87. || p.z.abs() > 124. {
        return 0.;
    }
    let along = tide.zw();
    let gust = tide.y;
    let frame = Vec2::new(p.xz().dot(along), p.xz().dot(along.perp()));
    let q = frame - Vec2::X * (t * (0.095 + 0.32 * gust));
    let stream = noise(q * Vec2::new(0.87, 2.98));
    let broken = noise(q * 5.1 + Vec2::splat(stream * 0.83));
    let froth = 0.48 * stream + 0.34 * broken + 0.18 * noise(q * 23.1);
    let smooth = |lo: f32, hi: f32, x: f32| {
        let a = ((x - lo) / (hi - lo)).clamp(0., 1.);
        a * a * (3. - 2. * a)
    };
    let mut contact: f32 = 0.;
    if x < 62. {
        for h in docks {
            if h.w < 0.5 || x > h.w + 2.5 {
                continue;
            }
            let y = (p.z - h.x).abs() - h.y;
            if y.abs() > 3.3 {
                continue;
            }
            let dx = x - h.z * (x / h.z).round().max(0.);
            let r = Vec2::new(dx, y).length();
            let swirl = 1. - smooth(0.21, 1.41, r + 0.41 * (broken - 0.5));
            let rail = (1. - smooth(0.05, 1.83, y.abs())) * (1. - smooth(0.16, 1.24, p.y.abs()));
            contact = contact.max((swirl + rail * 0.57) * (1. - smooth(h.w, h.w + 1.5, x)));
        }
    }
    let whitecap = smooth(0.029, 0.118, p.y - tide.x) * smooth(0.19, 0.88, gust);
    let strength = whitecap.max(contact * (0.43 + 0.61 * gust));
    let lather = smooth(0.79, 1.135, froth + 0.52 * strength);
    (lather * strength * (0.68 + 0.32 * broken)).min(1.)
}

#[cfg(test)]
mod wash_tests {
    use super::*;
    #[test]
    fn crests_and_piles_entrain_air_only_when_present() {
        let foam = |x: f32, z, level, wind, deck| {
            let mut docks = [Vec4::ZERO; 4];
            docks[1] = vec4(-6., 4.2, 4.25, deck);
            wash(
                Vec3::new(119.8 + x, level, z),
                &docks,
                vec4(0., wind, 1., 0.),
                0.,
                |_| 0.56,
            )
        };
        assert!(foam(8.5, -1.8, 0., 1., 51.) > 0.5);
        assert_eq!(foam(8.5, -1.8, 0., 1., 0.), 0.);
        assert_eq!(foam(8.5, -1.8, 0., 1., 5.), 0.);
        assert!(foam(29., 4., 0.18, 1., 0.) > 0.3);
        assert_eq!(foam(29., 4., 0.18, 0., 0.), 0.);
        assert_eq!(foam(29., 4., 0., 1., 0.), 0.);
    }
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
