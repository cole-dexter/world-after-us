//! A circular orbit in the district's 360-day calendar. Clock time is local
//! apparent solar time. No civil time zones, refraction or equation of time.
use std::f32::consts::TAU;

const LATITUDE: f32 = 44_f32.to_radians();
const OBLIQUITY: f32 = 23.44_f32.to_radians();
const GRID: f32 = 76_f32.to_radians();

pub fn declination(day: f32) -> f32 {
    // Vernal equinox at the start of day 80 (zero based).
    (OBLIQUITY.sin() * ((day - 80.) * TAU / 360.).sin()).asin()
}

/// Unit vector towards the sun in the district's east/up/south grid.
/// Grid north points 76 degrees west of geographic north, along the tracks.
pub fn solar_direction(hour: f32, declination: f32) -> [f32; 3] {
    let (s, c) = ((hour - 12.) * TAU / 24.).sin_cos();
    let (sd, cd) = declination.sin_cos();
    let (sl, cl) = LATITUDE.sin_cos();
    let east = -cd * s;
    let height = sl * sd + cl * cd * c;
    let south = sl * cd * c - cl * sd;
    let (sg, cg) = GRID.sin_cos();
    [cg * east - sg * south, height, sg * east + cg * south]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solar_altitudes_agree_with_latitude_and_tilt() {
        for (day, noon) in [(80., 46.), (170., 69.44), (260., 46.), (350., 22.56)] {
            let dec = declination(day);
            let altitude = |h| solar_direction(h, dec)[1].asin().to_degrees();
            assert!((altitude(12.) - noon).abs() < 0.001);
            assert!((altitude(9.) - altitude(15.)).abs() < 0.001);
            for hour in 0..24 {
                let [x, y, z] = solar_direction(hour as f32, dec);
                assert!((x * x + y * y + z * z - 1.).abs() < 1e-5);
            }
        }
        for h in [6., 18.] {
            assert!(solar_direction(h, declination(80.))[1].abs() < 1e-6);
        }
        assert!(solar_direction(6., declination(170.))[1] > 0.);
        assert!(solar_direction(6., declination(350.))[1] < 0.);
    }
}
