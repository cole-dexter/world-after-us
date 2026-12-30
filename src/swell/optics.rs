//! Water optics shared in equations and units with surface.wesl. Wave
//! displacement, aeration and rain rings never modify catchment storage.
use super::COUNT;
use bevy::{
    math::{vec2, vec3},
    prelude::*,
};
use std::f32::consts::TAU;

#[inline]
fn smooth(lo: f32, hi: f32, x: f32) -> f32 {
    let a = ((x - lo) / (hi - lo)).clamp(0., 1.);
    a * a * (3. - 2. * a)
}

/// A ray cone projected onto the tangent plane. Preserve waves across
/// the field of view at low angles even when those along the line of
/// sight span many cycles per pixel.
pub(crate) struct Footprint {
    diameter: f32,
    normal: Vec3,
    sight: Vec2,
    span: f32,
}

impl Footprint {
    pub(crate) fn new(diameter: f32, normal: Vec3, view: Vec3) -> Self {
        let cosine = normal.dot(view).max(0.045);
        Self {
            diameter,
            normal,
            sight: view.xz() / cosine,
            span: diameter / cosine.sqrt(),
        }
    }

    /// Return the resolved normal offset and mean-square slope left
    /// below the footprint. The latter feeds the microfacet lobe.
    pub(super) fn resolve(&self, bands: &[Vec4; COUNT], p: Vec2, du: Vec2, dv: Vec2) -> Vec3 {
        let mut slope = Vec2::ZERO;
        let mut variance = 0.;
        for v in bands {
            // Transform the spatial frequency by the transpose Jacobian
            // of the crest distortion *before* integrating the footprint.
            let k = du * v.x + dv * v.y;
            let projected = vec3(k.x, 0., k.y) - self.normal * k.dot(self.sight);
            let blur = projected.length_squared() * self.diameter * self.diameter;
            let response = 1. / (1. + 0.137 * blur + 0.014 * blur * blur);
            slope += k * (v.w * (p.dot(v.xy()) + v.z).cos() * response);
            variance += 0.5 * v.w * v.w * k.length_squared() * (1. - response * response);
        }
        slope.extend(variance)
    }

    pub(crate) fn chop(&self, bands: &[Vec4; COUNT], p: Vec2, t: f32) -> Vec3 {
        let a = vec2(0.87, 1.08);
        let b = vec2(1.39, -0.62);
        let (s, c) = (a.dot(p) + t * (TAU / 16.)).sin_cos();
        let (u, v) = (b.dot(p) - t * (TAU / 24.)).sin_cos();
        let wave = self.resolve(
            bands,
            p + vec2(s, v) * 0.21,
            Vec2::X + 0.21 * c * a,
            Vec2::Y - 0.21 * u * b,
        );
        // Sheltered, connected backwaters have much shorter fetch.
        // Taper continuously from the open boundary onto flooded blocks.
        let shore = p.abs() - vec2(district::HALF_X, district::HALF_Z);
        let reach = 0.13 + 0.87 * smooth(-10., 0., shore.max_element());
        wave * vec3(reach, reach, reach * reach)
    }

    pub(crate) fn drops(&self, p: Vec2, t: f32, noise: impl Fn(Vec2) -> f32) -> Vec2 {
        // Front widths are about three centimetres. Do not alias the
        // random rings at distance or on nearly edge-on ponds.
        let gain = 1. - smooth(0.006, 0.034, self.span);
        if gain <= 0. {
            return Vec2::ZERO;
        }
        let ring = |p: Vec2, t: f32| {
            let cell = p.floor();
            let seed = noise(cell);
            let phase = (t + seed).fract();
            let delta =
                p - cell - vec2(seed, noise(cell + vec2(7., -3.))) * 0.32 - Vec2::splat(0.34);
            let r = delta.length();
            let front = r - phase * 0.32;
            let slope = (103. * front).sin() * (1. - smooth(0., 0.078, front.abs()));
            delta / r.max(0.02) * slope * (1. - phase) * smooth(0., 0.2, phase)
        };
        (ring(p * 1.8, t * 1.8) + ring(p * 2.47 + Vec2::splat(0.3), t * 1.41)) * (0.14 * gain)
    }

    pub(crate) fn wash(
        &self,
        p: Vec3,
        docks: &[Vec4; 4],
        tide: Vec4,
        t: f32,
        noise: impl Fn(Vec2) -> f32,
    ) -> f32 {
        let x = p.x - 119.8;
        if !(-1.6..=87.).contains(&x) || p.z.abs() > 124. {
            return 0.;
        }
        let along = tide.zw();
        let gust = tide.y;
        let frame = |v: Vec2| vec2(v.dot(along), v.dot(along.perp()));
        let q = frame(p.xz()) - Vec2::X * (t * (0.095 + 0.32 * gust));
        // Filter the centimetre-scale bubble texture separately from
        // metre-scale streaks. Averaged samples approach their mean.
        let grain = |uv, scale| {
            let a = 1. - smooth(0.26, 1.1, self.span * scale);
            0.5 + (noise(uv) - 0.5) * a
        };
        let stream = grain(q * vec2(0.87, 2.98), 2.98);
        let broken = grain(q * 5.1 + Vec2::splat(stream * 0.83), 5.1);
        // Interleaved streaks of bubbles and clear water. Use the same
        // footprint to fade the holes as they become smaller than a pixel.
        let bubbles = grain(q * vec2(10.8, 18.2) + vec2(stream, broken) * 1.7, 18.2);
        let froth = 0.39 * stream + 0.32 * broken + 0.29 * bubbles;
        let mut contact: f32 = 0.;
        for h in docks {
            if h.w < 0.5 || x > h.w + 2. || (p.z - h.x).abs() > h.y + 2. {
                continue;
            }
            let y = p.z - h.x - h.y * (p.z - h.x).signum();
            let row = (x / h.z).round().clamp(0., (h.w / h.z + 0.00001).floor());
            let d = frame(vec2(x - row * h.z, y));
            // A narrow bow collar on the upstream face, separating
            // into two irregular shear streaks in the lee of the pile.
            let fringe = 0.18 * (broken - 0.5);
            let collar = 1. - smooth(0.24, 0.60, d.length() + fringe);
            let side = (d.y + fringe).abs() - (0.21 + 0.18 * d.x);
            let eddy = (1. - smooth(0.018, 0.19 + 0.08 * d.x.max(0.), side.abs()))
                * smooth(0., 0.32, d.x)
                * (1. - smooth(0.33, 1.79, d.x));
            contact = contact.max(collar.max(eddy * 0.95));
        }
        // Long waves only entrain foam in sufficiently strong wind.
        // Break up the whitecap contour instead of tracing an isoline.
        let crest = p.y - tide.x + (stream - 0.5) * 0.085;
        let whitecap = smooth(0.058, 0.159, crest) * smooth(0.19, 0.88, gust);
        let strength = whitecap.max(contact * (0.39 + 0.61 * gust));
        let lather = smooth(0.79, 1.135, froth + 0.52 * strength);
        let holes = smooth(0.245, 0.53, bubbles + 0.23 * (broken - 0.5));
        lather * strength * (0.19 + 0.81 * holes) * (0.68 + 0.32 * broken)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::math::vec4;

    #[test]
    fn glancing_footprint_retains_crosswise_ripples_and_transfers_lost_slope_to_roughness() {
        let fp = Footprint::new(0.02, Vec3::Y, vec3(1., 0.06, 0.).normalize());
        let mut waves = [Vec4::ZERO; COUNT];
        waves[0] = vec4(24., 0., 0., -0.004);
        waves[1] = vec4(0., 24., 0., -0.004);
        let v = fp.resolve(&waves, Vec2::ZERO, Vec2::X, Vec2::Y);
        assert!(v.x.abs() < 0.003 && v.y.abs() > 0.09);
        let expected = 0.096 * 0.096;
        assert!((v.z + 0.5 * v.xy().length_squared() - expected).abs() < 1e-6);
    }

    #[test]
    fn rain_rings_vanish_below_the_pixel_footprint() {
        let near = Footprint::new(0.001, Vec3::Y, Vec3::Y);
        let far = Footprint::new(0.05, Vec3::Y, Vec3::Y);
        let p = vec2(0.342, 0.278);
        assert!(near.drops(p, 0., |_| 0.5).length() > 0.001);
        assert_eq!(far.drops(p, 0., |_| 0.5), Vec2::ZERO);
    }

    #[test]
    fn crests_and_piles_entrain_air_only_when_present() {
        let foam = |x: f32, z, level, wind, deck| {
            let mut docks = [Vec4::ZERO; 4];
            docks[1] = vec4(-6., 4.2, 4.25, deck);
            Footprint::new(0.002, Vec3::Y, Vec3::Y).wash(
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
        // No phantom pile where the broken deck stops just short of a row.
        assert_eq!(foam(8.5, -1.8, 0., 1., 8.4), 0.);
    }

    #[test]
    fn lee_streaks_reverse_with_the_wind_on_both_sides_of_the_pier() {
        let mut docks = [Vec4::ZERO; 4];
        docks[1] = vec4(-6., 4.2, 4.25, 51.);
        for sign in [-1., 1.] {
            for z in [-1.8, -10.2] {
                let p = vec3(119.8 + 8.5 + sign * 0.58, 0., z + 0.30);
                let foam = |dir| {
                    Footprint::new(0.002, Vec3::Y, Vec3::Y).wash(
                        p,
                        &docks,
                        vec4(0., 1., dir, 0.),
                        0.,
                        |_| 0.56,
                    )
                };
                assert!(foam(sign) > 0.18);
                assert_eq!(foam(-sign), 0.);
            }
        }
    }
}
