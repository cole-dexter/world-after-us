//! Camera paths, explicit disk sampling and a GGX visible-normal sampler.
//! Uses relative scene radiance. The intent is a photographic illustration,
//! not a calibrated illuminance or spectral transport solver.
use super::{
    Engine, Settings,
    bvh::Ray,
    coatings::Response,
    geometry::Surface,
    sample::{Sampler, hemisphere},
    sky::RADIUS,
};
use crate::world::Finish;
use bevy::math::{Vec2, Vec3, vec3};
use std::f32::consts::FRAC_1_PI;

#[derive(Clone, Copy, Default)]
pub(super) struct Estimate {
    pub rgb: Vec3,
    pub albedo: Vec3,
    pub n: Vec3,
    pub inverse_depth: f32,
    pub variance: f32,
}

#[inline]
pub(super) fn y(c: Vec3) -> f32 {
    c.dot(vec3(0.2126, 0.7152, 0.0722))
}

#[inline]
fn fresnel(f0: Vec3, cosine: f32) -> Vec3 {
    f0 + (Vec3::ONE - f0) * (1. - cosine.clamp(0., 1.)).powi(5)
}

#[inline]
fn smith(cosine: f32, a2: f32) -> f32 {
    2. * cosine / (cosine + (a2 + (1. - a2) * cosine * cosine).sqrt()).max(1e-7)
}
#[inline]
fn specular(f0: Vec3, rough: f32, no_v: f32, no_l: f32, no_h: f32, vo_h: f32) -> Vec3 {
    // D * F * G / (4 N.V N.L) multiplied by N.L. Convolve the very
    // narrowest lobes with a small angular footprint of the solar disk.
    let a2 = rough.powi(4) + 0.25 * RADIUS * RADIUS;
    let root = 1. + (a2 - 1.) * no_h * no_h;
    let d = a2 * FRAC_1_PI / (root * root);
    let g = smith(no_v, a2) * smith(no_l, a2);
    fresnel(f0, vo_h) * (0.25 * g * d / no_v.max(1e-4))
}

struct Lobes {
    diffuse: Vec3,
    f0: Vec3,
    coat: f32,
    pass: Vec3,
    rough: f32,
    scatter: f32,
}
impl Lobes {
    fn split(r: Response, view: Vec3) -> Self {
        let f0 = Vec3::splat(r.f0).lerp(r.albedo, r.metal);
        let cos = view.dot(r.normal).max(0.0001);
        let clear = fresnel(Vec3::splat(0.04), cos).x * r.coat;
        let reflected = fresnel(f0, cos);
        let available = (Vec3::ONE - reflected) * (1. - clear);
        let pass = r.through * available;
        let diffuse = (Vec3::ONE - r.through) * r.albedo * available * (1. - r.metal);
        Self {
            diffuse,
            f0,
            pass,
            coat: r.coat,
            rough: r.rough,
            scatter: r.scatter,
        }
    }

    fn direct(&self, n: Vec3, v: Vec3, l: Vec3, back: bool) -> Vec3 {
        let cosine = n.dot(l);
        if back {
            return self.diffuse * (self.scatter * FRAC_1_PI * (-cosine).max(0.));
        }
        if cosine <= 0. {
            return Vec3::ZERO;
        }
        let a = n.dot(v).max(1e-4);
        let h = (v + l).normalize_or(n);
        let b = n.dot(h).clamp(0., 1.);
        let c = v.dot(h).clamp(0., 1.);
        let primary = specular(self.f0, self.rough, a, cosine, b, c);
        let spec = if self.coat > 0. {
            let f = Vec3::splat(0.04);
            primary * (1. - self.coat * fresnel(f, c).x)
                + specular(f, 0.155, a, cosine, b, c) * self.coat
        } else {
            primary
        };
        self.diffuse * ((1. - self.scatter) * cosine * FRAC_1_PI) + spec
    }

    /// Choose one scattering component. Each estimator includes its
    /// reciprocal selection probability. For a VNDF sample all terms but
    /// Fresnel and the masking of the outgoing ray cancel analytically.
    fn sample(&self, n: Vec3, v: Vec3, rng: &mut Sampler) -> Option<(Vec3, Vec3, f32)> {
        let nv = n.dot(v).max(1e-4);
        let top = fresnel(Vec3::splat(0.04), nv).x * self.coat;
        let p_spec = (y(fresnel(self.f0, nv)) * (1. - top)).max(0.014);
        let p_pass = y(self.pass);
        let p_base = y(self.diffuse);
        let total = p_spec + p_base + p_pass + top;
        let k = rng.draw() * total;
        if k < p_pass {
            return Some((-v, self.pass * (total / p_pass), 0.));
        }
        let disk = rng.disk();
        if k < p_pass + p_base {
            let flip = if self.scatter > 0. && rng.draw() < self.scatter {
                -1.
            } else {
                1.
            };
            return Some((
                hemisphere(disk, n * flip),
                self.diffuse * (total / p_base),
                0.41,
            ));
        }
        let layer = k >= p_pass + p_base + p_spec && top > 0.;
        let (weight, f, rough) = if layer {
            (self.coat * total / top, Vec3::splat(0.04), 0.155)
        } else {
            ((1. - top) * total / p_spec, self.f0, self.rough)
        };
        let a = rough * rough;
        let h = visible_normal(n, v, a, disk);
        let l = 2. * v.dot(h) * h - v;
        let nl = n.dot(l);
        if nl <= 0. {
            return None;
        }
        let scale = weight * smith(nl, a * a);
        Some((l, fresnel(f, h.dot(v)) * scale, 0.53 * a))
    }
}

// Heitz 2018, stretch the hemisphere so its projected visible area is a disk,
// warp the lower half to match the cap, then return to the original frame.
#[inline]
fn visible_normal(n: Vec3, v: Vec3, alpha: f32, disk: Vec2) -> Vec3 {
    let (x, y) = n.any_orthonormal_pair();
    let vh = vec3(v.dot(x) * alpha, v.dot(y) * alpha, v.dot(n)).normalize_or(Vec3::Z);
    let u = Vec3::Z.cross(vh).normalize_or(Vec3::X);
    let b = vh.cross(u);
    let s = 0.5 + 0.5 * vh.z;
    let t = disk.y * s + (1. - s) * (1. - disk.x * disk.x).max(0.).sqrt();
    let p = u * disk.x + b * t + vh * (1. - disk.x * disk.x - t * t).max(0.).sqrt();
    (x * (alpha * p.x) + y * (alpha * p.y) + n * p.z.max(0.)).normalize_or(n)
}

/// Refract a camera ray at the resolved water surface. The normal points
/// back into the incident medium. In a shallow sheet, reject perturbed
/// normals that would send a ray through the wrong side of the triangle.
fn cross_water(d: Vec3, n: Vec3, face: Vec3, submerged: &mut bool) -> Vec3 {
    let ratio = if *submerged { 1.333 } else { 1. / 1.333 };
    let transmit = |normal: Vec3| {
        let c = (-d.dot(normal)).clamp(0., 1.);
        let disc = 1. - ratio * ratio * (1. - c * c);
        (disc >= 0.).then(|| (d * ratio + normal * (ratio * c - disc.sqrt())).normalize_or(d))
    };
    let Some(ray) = transmit(n) else {
        let mirror = d.reflect(n);
        return if mirror.dot(face) > 0. {
            mirror
        } else {
            d.reflect(face)
        };
    };
    if ray.dot(face) < 0. {
        *submerged = !*submerged;
        return ray;
    }
    if let Some(ray) = transmit(face) {
        *submerged = !*submerged;
        return ray;
    }
    d.reflect(face)
}

// Illustrative red, green and blue extinction coefficients per metre of
// brackish water. Scattering approaches the radiance of deep harbour water.
fn visibility_underwater(distance: f32) -> Vec3 {
    (vec3(-1.42, -0.79, -0.68) * distance.max(0.)).exp()
}

#[inline]
fn leave(s: &Surface, dir: Vec3) -> Ray {
    let shift = 0.000135 + 1.5e-6 * s.point.abs().max_element();
    Ray::new(s.point + s.face * shift.copysign(s.face.dot(dir)), dir)
}

#[derive(Clone, Copy)]
pub(super) struct Lens {
    origin: Vec3,
    center: Vec3,
    right: Vec3,
    down: Vec3,
    pub unit: f32,
    focus: f32,
    pupil: f32,
    middle: Vec2,
}
impl Lens {
    pub fn new(t: bevy::prelude::Transform, settings: &Settings) -> Self {
        let tangent = (0.5 * crate::light::FIELD_OF_VIEW.to_radians()).tan();
        let focus = settings.focus.unwrap_or(1.);
        // Full-frame 24 mm vertical gate, thin lens at f/2.8 when requested.
        let pupil = if settings.focus.is_some() {
            0.006 / tangent / 2.8
        } else {
            0.
        };
        Self {
            origin: t.translation,
            center: t.rotation * Vec3::NEG_Z,
            right: t.rotation * Vec3::X,
            down: t.rotation * Vec3::NEG_Y,
            unit: 2. * tangent / settings.height as f32,
            focus,
            pupil,
            middle: Vec2::new(settings.width as f32, settings.height as f32) * 0.5,
        }
    }
    /// Unjittered first surface for material and depth inspection.
    pub(super) fn chief(&self, x: u32, y: u32) -> Ray {
        let q = (Vec2::new(x as f32 + 0.5, y as f32 + 0.5) - self.middle) * self.unit;
        Ray::new(
            self.origin,
            (self.center + self.right * q.x + self.down * q.y).normalize(),
        )
    }

    #[inline]
    fn ray(&self, p: Vec2, rng: &mut Sampler) -> Ray {
        let q = (p + rng.pair() - self.middle) * self.unit;
        let dir = self.center + self.right * q.x + self.down * q.y;
        if self.pupil == 0. {
            return Ray::new(self.origin, dir.normalize());
        }
        let p = rng.disk() * self.pupil;
        let offset = self.right * p.x + self.down * p.y;
        Ray::new(
            self.origin + offset,
            (dir * self.focus - offset).normalize(),
        )
    }
}

impl Engine {
    fn path(&self, r: Ray, rng: &mut Sampler, guide: &mut Estimate) -> Vec3 {
        self.scatter(r, rng, guide, Vec3::ONE, 0., self.lens.unit * 0.53, true)
    }

    fn scatter(
        &self,
        mut r: Ray,
        rng: &mut Sampler,
        guide: &mut Estimate,
        mut incoming: Vec3,
        mut radius: f32,
        mut spread: f32,
        from_lens: bool,
    ) -> Vec3 {
        let mut sum = Vec3::ZERO;
        let mut distance = 0.;
        let mut primary = from_lens;
        let mut submerged = false;
        let mut diffuse = 0;
        for step in 0..10 {
            let Some(hit) = self.district.hit(&self.library, r) else {
                if submerged {
                    sum += incoming * self.library.deep;
                    break;
                }
                let sky = self.sky.radiance(r.d, primary);
                sum += incoming * sky;
                if primary {
                    guide.n += r.d;
                    guide.albedo += sky.min(Vec3::ONE);
                }
                break;
            };
            radius += spread * hit.d;
            distance += hit.d;
            let surface = self.district.surface(r, hit);
            let mut mat = self.library.evaluate(&surface, r.d, radius);
            // Once a diffuse event has widened the incoming ray cone, the
            // solar disk cannot resolve a pin-sharp higher-order caustic.
            if diffuse > 0 {
                mat.rough = mat.rough.max(0.33);
                mat.coat *= 0.58;
            }
            if submerged {
                let trans = visibility_underwater(hit.d);
                sum += incoming * self.library.deep * (Vec3::ONE - trans);
                incoming *= trans;
                if incoming.max_element() < 0.0001 {
                    break;
                }
            } else if primary || hit.d > 18. {
                let (air, t) = self.sky.aerial(r.o, r.d, hit.d);
                sum += incoming * air;
                incoming *= t;
            }
            let n = mat.normal;
            let v = -r.d;
            let mut bsdf = Lobes::split(mat, v);
            let sea = surface.kind == Finish::Water;
            if primary && (sea || mat.through == Vec3::ZERO || step >= 4) {
                guide.n += n;
                guide.albedo += mat.albedo;
                guide.inverse_depth += 1. / distance.max(0.02);
                primary = false;
            }
            let disk = rng.disk() * RADIUS;
            let (x, z) = self.sky.sun.any_orthonormal_pair();
            let l = (self.sky.sun + x * disk.x + z * disk.y).normalize();
            let back = surface.face.dot(l) < 0.;
            if (!back || mat.scatter > 0.) && ((n.dot(l) < 0.) == back) {
                let direct = bsdf.direct(n, v, l, back);
                if direct.max_element() > 0.000015 {
                    let shadow = self.district.sun(&self.library, leave(&surface, l));
                    if shadow > 0. {
                        let mut term = incoming * self.sky.irradiance * direct * shadow;
                        // Suppress isolated fireflies from higher-order caustics.
                        // Preserve the sun's primary highlight on glass and metal.
                        if step > 0 {
                            let peak = if diffuse > 0 { 0.41_f32 } else { 4. };
                            term *= peak / y(term).max(peak);
                        }
                        sum += term;
                    }
                }
            }
            // Resolve *both* components at the first window or pool. A
            // Bernoulli draw can otherwise miss bright reflected sky entirely
            // in a small sample budget, leaving salt-and-pepper windscreens.
            // Secondary paths revert to single-component sampling.
            // A second pane straight through the first can still be in
            // the camera path. Never recursively split reflected paths.
            let sheet = bsdf.pass.max_element() > 0.;
            let coated = mat.coat > 0.22 && mat.rough < 0.46;
            let polished = mat.rough < 0.31 && (mat.metal > 0. || mat.f0 > 0.053);
            if from_lens
                && ((step == 0 && (coated || polished || sheet))
                    || (step == 1 && primary && sheet && !submerged))
            {
                let pass = bsdf.pass;
                bsdf.pass = Vec3::ZERO;
                if pass.max_element() > 0. {
                    if let Some((d, k, angle)) = bsdf.sample(n, v, rng)
                        && d.dot(surface.face) > 0.
                    {
                        sum += self.scatter(
                            leave(&surface, d),
                            rng,
                            &mut Estimate::default(),
                            incoming * k,
                            radius,
                            spread.max(angle),
                            false,
                        );
                    }
                    incoming *= pass;
                    let dir = if sea {
                        cross_water(r.d, n, surface.face, &mut submerged)
                    } else {
                        r.d
                    };
                    r = leave(&surface, dir);
                    continue;
                }
                // For dark opaque glazing trace the gloss independently of
                // the diffuse term. No contribution is counted twice.
                let base = bsdf.diffuse;
                bsdf.diffuse = Vec3::ZERO;
                if let Some((d, k, angle)) = bsdf.sample(n, v, rng)
                    && d.dot(surface.face) > 0.
                {
                    sum += self.scatter(
                        leave(&surface, d),
                        rng,
                        &mut Estimate::default(),
                        incoming * k,
                        radius,
                        spread.max(angle),
                        false,
                    );
                }
                if base.max_element() < 0.0001 {
                    break;
                }
                let d = hemisphere(rng.disk(), n);
                if d.dot(surface.face) <= 0. {
                    break;
                }
                incoming *= base;
                r = leave(&surface, d);
                spread = 0.41;
                diffuse = 1;
                primary = false;
                continue;
            }
            let Some((mut d, scale, angle)) = bsdf.sample(n, v, rng) else {
                break;
            };
            if (d.dot(n) < 0.) != (d.dot(surface.face) < 0.) {
                break;
            }
            if sea && angle == 0. && d.dot(surface.face) < 0. {
                d = cross_water(d, n, surface.face, &mut submerged);
            }
            if angle > 0. {
                primary = false;
                spread = spread.max(angle);
                if angle >= 0.40 {
                    diffuse += 1;
                }
            }
            incoming *= scale;
            let strength = incoming.max_element();
            if strength < 0.0001 || diffuse >= 4 {
                break;
            }
            if step >= 2 || diffuse >= 2 {
                let p = strength.clamp(0.09, 0.95);
                if rng.draw() >= p {
                    break;
                }
                incoming /= p;
            }
            r = leave(&surface, d);
        }
        sum
    }

    pub fn integrate(&self, x: u32, row: u32, range: std::ops::Range<u32>) -> Estimate {
        let mut pixel = Estimate::default();
        let mut avg = 0.;
        let start = range.start;
        let k = 1. / range.len() as f32;
        let p = Vec2::new(x as f32, row as f32);
        // The alternate randomisation changes no geometry, weather or pose.
        let id = (row * self.settings.width + x) ^ super::sample::hash(self.settings.scramble);
        for i in range {
            let mut rng = Sampler::new(id, i);
            let r = self.lens.ray(p, &mut rng);
            let a = self.path(r, &mut rng, &mut pixel);
            let radiance = if a.is_finite() {
                a.max(Vec3::ZERO)
            } else {
                Vec3::ZERO
            };
            let l = y(radiance);
            let delta = l - avg;
            avg += delta / (i - start + 1) as f32;
            pixel.variance += delta * (l - avg);
            pixel.rgb += radiance;
        }
        pixel.rgb *= k;
        pixel.albedo *= k;
        pixel.n *= k;
        pixel.inverse_depth *= k;
        // Variance of the mean from the running sum of squared deviations.
        pixel.variance *= k / (k.recip() - 1.).max(1.);
        pixel
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn water_bends_light_to_the_normal_and_back_and_total_internal_reflection_stays_below() {
        let mut inside = false;
        let d = vec3(0.6, -0.8, 0.);
        let entered = cross_water(d, Vec3::Y, Vec3::Y, &mut inside);
        assert!(inside && entered.y < -0.8);
        assert!((entered.x * 1.333 - 0.6).abs() < 1e-6);
        let exit = cross_water(-entered, Vec3::NEG_Y, Vec3::NEG_Y, &mut inside);
        assert!(!inside && exit.distance(-d) < 1e-5);
        inside = true;
        let tir = cross_water(vec3(0.8, 0.6, 0.), Vec3::NEG_Y, Vec3::NEG_Y, &mut inside);
        assert!(inside && tir.y < 0.);
        let a = visibility_underwater(1.);
        let b = visibility_underwater(2.);
        assert_eq!(visibility_underwater(0.), Vec3::ONE);
        assert!(a.x < a.y && a.y < a.z && b.cmplt(a).all());
        assert!(b.distance(a * a) < 1e-6);
    }

    #[test]
    fn thin_sheet_paths_dont_manufacture_energy_at_normal_incidence() {
        let sheet = Lobes::split(
            Response {
                albedo: Vec3::splat(0.025),
                normal: Vec3::Y,
                rough: 0.08,
                metal: 0.,
                f0: 0.078,
                scatter: 0.,
                through: vec3(0.78, 0.86, 0.87),
                coat: 0.,
            },
            Vec3::Y,
        );
        let mut integral = Vec3::ZERO;
        let mut passing = 0;
        for i in 0..16000 {
            if let Some((dir, weight, _)) = sheet.sample(Vec3::Y, Vec3::Y, &mut Sampler::new(11, i))
            {
                assert!((dir.length() - 1.).abs() < 0.0001);
                integral += weight;
                passing += usize::from(dir.y < 0.);
            }
        }
        assert!(passing > 12000 && passing < 15600);
        integral /= 16000.;
        assert!(integral.min_element() > 0.72 && integral.max_element() < 0.97);
    }
    #[test]
    fn glossy_lobe_is_finite_at_grazing_angles() {
        for i in 0..500 {
            let v = vec3(0.1, i as f32 * 0.000002, 0.99).normalize();
            let h = visible_normal(Vec3::Y, v, 0.004, Sampler::new(51, i).disk());
            assert!(h.dot(v) >= -1e-6 && h.is_finite());
        }
    }
}
