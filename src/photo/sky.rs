//! Sun and sky are separate emitters. The disk is integrated explicitly in
//! direct lighting so a diffuse path never has to find a 0.53° light by luck.
use super::{
    Frozen,
    coatings::{noise, smooth},
};
use crate::{light::extinction, world::surfaces};
use bevy::math::{Vec2, Vec3, Vec3Swizzles, vec2, vec3};
use std::f32::consts::{FRAC_PI_2, TAU};

const WIDTH: usize = 2048;
const HEIGHT: usize = 512;
pub(super) const RADIUS: f32 = 0.00465;

pub(super) struct Sky {
    pub sun: Vec3,
    pub irradiance: Vec3,
    pub base_exposure: f32,
    haze: Vec3,
    glare: Vec3,
    fog: f32,
    values: Vec<Vec3>,
}

struct Clouds {
    pixels: Vec<u8>,
    phase: Vec2,
    cloud: f32,
    eye: Vec3,
}

impl Clouds {
    fn new(still: &Frozen) -> Self {
        let air = still.exposure.air;
        let phase = still.map.seed as u32 as f32 % 47. + ((air.hour - 12.) * TAU / 24.).sin() * 1.2;
        Self {
            pixels: surfaces::jpeg(
                include_bytes!("../../assets/scans/kloofendal.jpg"),
                4096,
                1024,
            ),
            phase: vec2(still.exposure.cloud_x, phase),
            cloud: air.cloud,
            eye: still.camera.translation,
        }
    }
    fn bank(&self, p: Vec2) -> f32 {
        fn layers(mut uv: Vec2) -> f32 {
            let mut sum = 0.;
            let mut scale = 0.52;
            for _ in 0..5 {
                sum += noise(uv) * scale;
                uv = vec2(1.77 * uv.x + 1.13 * uv.y, 1.77 * uv.y - 1.13 * uv.x) + vec2(9.78, 4.25);
                scale *= 0.49;
            }
            sum
        }
        let a = layers(p);
        if self.phase.x > -125. {
            return a;
        }
        a + (layers(p + vec2(138., 0.)) - a) * smooth(125., 138., -self.phase.x)
    }

    // Measured cloud shapes only. A photographed sun would otherwise remain
    // in the wrong place through the winter or even light a night frame.
    fn cover(&self, dir: Vec3) -> (f32, f32, f32, Vec3) {
        let h = dir.y.max(0.);
        let az = dir.xz() / (h + 0.11) * (1. - self.eye.y / 505.) + self.eye.xz() / 505.;
        let bank = self.bank(az * vec2(1.46, 2.4) + self.phase);
        let d = (dir * (1. - self.eye.y / 1480.) + vec3(self.eye.x, 0., self.eye.z) * h / 1480.)
            .normalize();
        let u = d.x.atan2(-d.z) / TAU + 0.27 + self.phase.x / 138.;
        let v = 1. - d.y.clamp(0., 1.).asin() / FRAC_PI_2;
        let k = 3
            * ((v * 1024.).min(1023.) as usize * 4096 + (u.rem_euclid(1.) * 4096.) as usize % 4096);
        let rgb = &self.pixels[k..k + 3];
        let p = vec3(rgb[0] as f32, rgb[1] as f32, rgb[2] as f32) / 255.;
        let photo = p * p * (p * 0.28 + Vec3::splat(0.72));
        let vapour = smooth(0.26, 0.91, photo.x / photo.z.max(0.001));
        let sky = self.cloud;
        let high = vapour * smooth(0.01, 0.23, sky) * (1. - smooth(0.65, 0.99, sky));
        let density = smooth(0.61 - sky * 0.46, 0.83 - sky * 0.42, bank + vapour * 0.10);
        let tau = density * smooth(0.23, 0.89, sky) * 2.85 / h.max(0.40);
        let low = 1. - (-tau).exp();
        (
            (1. - (1. - high) * (1. - low)) * smooth(0., 0.095, h),
            low,
            bank,
            photo,
        )
    }
}

impl Sky {
    pub fn new(still: &Frozen) -> Self {
        let cloud = Clouds::new(still);
        let w = still.exposure.air;
        let day = w.daylight;
        let [x, _, z] = district::solar_direction(w.hour, w.declination);
        let sun = vec3(x, w.sun_height.abs().max(0.028), z).normalize();
        let beam = extinction(w.sun_height) * vec3(1., 0.952, 0.915);
        let air = w.cloud;
        let twilight = 1. - (w.sun_height.abs() * 2.25).min(1.);
        let (cover, low, _, _) = cloud.cover(sun);
        let direct = (1. - 0.984 * air * air) * (1. - cover * (0.58 + 0.38 * low));
        let irradiance = (beam * (4.45 * day) + vec3(0.012, 0.019, 0.034) * (1. - day)) * direct;
        let glow = vec3(1., 0.945, 0.853).lerp(vec3(1., 0.56, 0.23), twilight);
        let zenith = vec3(0.0013, 0.003, 0.008).lerp(
            vec3(0.073, 0.175, 0.363).lerp(vec3(0.247, 0.32, 0.411), air) * (1. - 0.68 * twilight),
            day,
        );
        let dusk = vec3(0.93, 0.91, 0.93).lerp(vec3(1.01, 0.54, 0.29), twilight);
        let horizon =
            vec3(0.013, 0.021, 0.045).lerp(dusk.lerp(vec3(0.52, 0.62, 0.70), air * 0.83), day);
        let mut values = Vec::with_capacity(WIDTH * HEIGHT);
        let angle: Vec<_> = (0..WIDTH)
            .map(|i| ((i as f32 + 0.5) * (TAU / WIDTH as f32)).sin_cos())
            .collect();
        for row in 0..HEIGHT {
            let (y, r) = ((row as f32 + 0.5) * (FRAC_PI_2 / HEIGHT as f32)).sin_cos();
            let haze = (-y * (6.8 - 2.7 * air)).exp();
            let gas = zenith.lerp(horizon, haze);
            let depth = Vec3::ONE - (-vec3(0.118, 0.183, 0.317) / (y + 0.085)).exp();
            for &(sx, cz) in &angle {
                let d = vec3(sx * r, y, -cz * r);
                let mu = d.dot(sun).clamp(-1., 1.);
                let m = mu.max(0.);
                let rayleigh = 0.75 * (1. + mu * mu);
                let g = 0.72;
                let mie = (1. - g * g) / (1. + g * g - 2. * g * mu).powf(1.5);
                let scatter =
                    (vec3(0.105, 0.215, 0.41) * rayleigh + Vec3::splat(0.057 * mie)) * depth;
                let (clouds, low, bank, photo) = cloud.cover(d);
                let back = m.powi(6);
                let body = (0.10 + photo.y * 1.64) * (1. - low)
                    + (0.65 - 0.47 * bank + 0.13 * photo.y + 0.046 * haze) * low;
                let silver = back * (1. - photo.y) * 0.19;
                let light = vec3(0.86, 0.918, 1.)
                    .lerp(vec3(1., 0.97, 0.94), smooth(0.13, 0.48, photo.y))
                    .lerp(glow, back * twilight);
                let cloud_light =
                    light * (body + silver) * (0.012 + day * (0.96 - 0.36 * twilight));
                let aureole = 0.14 * back + 0.59 * m.powi(83) + 3.4 * m.powi(1160);
                let c = (gas + scatter * ((1. - air) * day * beam.x)).lerp(cloud_light, clouds);
                values.push(c + glow * (aureole * direct * day));
            }
        }
        let wet = (w.rain_mm_h * 0.43).min(1.);
        // Koschmieder contrast loss for measured station visibility plus a
        // separate near-ground marine layer. Both are illustrative at this site.
        let obs = still.snapshot.climate == district::Climate::Hourly;
        let measured = obs
            .then(|| district::Station::at(still.when).visibility_km)
            .flatten();
        let fog = measured.map_or(0.00049_f32 + 0.00112 * air * air + 0.0019 * wet, |km| {
            3.912_f32 / (km * 1000.).max(80.) + 0.00016 + 0.00038 * wet
        });
        let base_exposure = 1. / (0.125 + day * (0.57 + 0.43 * direct) * (1. - twilight * 0.63));
        Self {
            sun,
            irradiance,
            base_exposure,
            fog,
            haze: horizon * 0.58,
            glare: glow * direct * (0.012 + 0.36 * day),
            values,
        }
    }

    #[inline]
    pub fn radiance(&self, dir: Vec3, disk: bool) -> Vec3 {
        let x = dir.x.atan2(-dir.z) * (WIDTH as f32 / TAU) - 0.5;
        let y = (dir.y.clamp(0., 1.).asin() * (HEIGHT as f32 / FRAC_PI_2) - 0.5)
            .clamp(0., (HEIGHT - 1) as f32);
        let ix = x.floor() as i32 as usize;
        let u = x - x.floor();
        let v = y - y.floor();
        let read = |j: usize| {
            let a = j * WIDTH;
            self.values[a + (ix & (WIDTH - 1))]
                .lerp(self.values[a + (ix.wrapping_add(1) & (WIDTH - 1))], u)
        };
        let rgb = read(y as usize).lerp(read((y as usize + 1).min(HEIGHT - 1)), v);
        if dir.y < 0. {
            return rgb.lerp(self.haze * 0.21, (-dir.y * 6.).min(1.));
        }
        if disk && dir.dot(self.sun) > 1. - RADIUS * RADIUS * 0.5 {
            // Finite film shoulder, isolated from the illumination estimate.
            rgb + self.irradiance * 18.
        } else {
            rgb
        }
    }

    /// Beer attenuation integrated through a layer with an exponential
    /// vertical profile. The horizontal limit avoids cancellation at grazing.
    #[inline]
    pub fn aerial(&self, eye: Vec3, dir: Vec3, metres: f32) -> (Vec3, f32) {
        let s = metres.min(4000.);
        let dz = dir.y * s * 0.036;
        let amount = if dz.abs() < 0.0002 {
            1. - 0.5 * dz
        } else {
            (1. - (-dz).exp()) / dz
        };
        let density = (-eye.y * 0.036).exp() * amount;
        let tau = self.fog * s * (0.28 + 0.72 * density.min(1.5));
        let trans = (-tau).exp();
        let radiance = self.haze + self.glare * dir.dot(self.sun).max(0.).powi(9);
        (radiance * (1. - trans), trans)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn marine_fog_conserves_its_constant_source_function() {
        let s = Sky {
            sun: Vec3::Y,
            irradiance: Vec3::ONE,
            base_exposure: 1.,
            haze: Vec3::ONE,
            glare: Vec3::ZERO,
            fog: 0.003,
            values: Vec::new(),
        };
        for dir in [Vec3::X, Vec3::Y, Vec3::NEG_Y, vec3(0., 1e-6, 1.)] {
            let (x, t) = s.aerial(Vec3::Y, dir, 200.);
            assert!((x.x + t - 1.).abs() < 1e-5 && (0.0..=1.0).contains(&t));
        }
        let (_, low) = s.aerial(Vec3::Y, Vec3::X, 100.);
        let (_, high) = s.aerial(Vec3::Y * 45., Vec3::X, 100.);
        assert!(low < high);
    }
}
