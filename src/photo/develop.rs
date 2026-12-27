//! Noise-aware edge-stopping à trous reconstruction and a filmic display
//! transform. No neural model, replacement imagery or external postprocess.
use super::{
    Settings,
    sample::hash,
    transport::{Estimate, y},
};
use bevy::math::Vec3;
use std::sync::atomic::{AtomicBool, Ordering};

/// Demodulate some of the albedo so mortar, wood grain and type remain
/// legible in indirect light. A floor keeps dark speculars well conditioned.
#[inline]
fn modulation(p: Estimate) -> Vec3 {
    p.albedo + Vec3::splat(0.097)
}

fn reconstruct(
    pixels: &[Estimate],
    s: &Settings,
    stop: &AtomicBool,
    workers: usize,
) -> Option<Vec<Vec3>> {
    let w = s.width as usize;
    let h = s.height as usize;
    let mut source: Vec<Vec3> = pixels.iter().map(|p| p.rgb / modulation(*p)).collect();
    let mut target = vec![Vec3::ZERO; w * h];
    let samples = s.samples as f32;
    let inv = samples.sqrt().recip();
    let group = h.div_ceil(workers);
    for step in [1, 2, 4] {
        if stop.load(Ordering::Relaxed) {
            return None;
        }
        std::thread::scope(|thread| {
            let source = &source;
            for (segment, rows) in target.chunks_mut(group * w).enumerate() {
                thread.spawn(move || {
                    let start = segment * group;
                    for (offset, row) in rows.chunks_exact_mut(w).enumerate() {
                        if stop.load(Ordering::Relaxed) {
                            return;
                        }
                        let j = start + offset;
                        for (i, out) in row.iter_mut().enumerate() {
                            let k = j * w + i;
                            let p = pixels[k];
                            let a = source[k];
                            let mut sum = a;
                            let mut weight = 1.;
                            let l = y(a);
                            let sigma = (p.variance.max(0.)).sqrt() / y(modulation(p));
                            let range = (0.006 + 0.90 * l.max(0.107) * inv + 1.80 * sigma)
                                / (step as f32).sqrt();
                            let depth = (0.00041 + 0.052 * p.inverse_depth) * step as f32;
                            for dv in [-step, 0, step] {
                                let v = j as i32 + dv;
                                if v < 0 || v >= h as i32 {
                                    continue;
                                }
                                for du in [-step, 0, step] {
                                    let u = i as i32 + du;
                                    if u < 0 || u >= w as i32 || (du == 0 && dv == 0) {
                                        continue;
                                    }
                                    let index = v as usize * w + u as usize;
                                    let q = pixels[index];
                                    let z = (p.inverse_depth - q.inverse_depth).abs() / depth;
                                    if z > 3. {
                                        continue;
                                    }
                                    let gradient = (p.n - q.n).length_squared() * 5.9
                                        + (p.albedo - q.albedo).length_squared() * 14.;
                                    if gradient > 5. {
                                        continue;
                                    }
                                    let b = source[index];
                                    let diff = (l - y(b)).abs() / range;
                                    let filter = if du == 0 || dv == 0 { 0.66 } else { 0.42 };
                                    let f = filter * (-gradient - z * z - 0.5 * diff * diff).exp();
                                    sum += b * f;
                                    weight += f;
                                }
                            }
                            *out = sum / weight;
                        }
                    }
                });
            }
        });
        std::mem::swap(&mut source, &mut target);
    }
    let keep = (0.035 + 0.010 * samples.sqrt()).min(0.55);
    for (value, p) in source.iter_mut().zip(pixels) {
        let filtered = *value * modulation(*p);
        let noise = p.variance.sqrt() / (0.001 + y(p.rgb));
        *value = filtered.lerp(p.rgb, keep / (1. + noise * 2.4));
    }
    Some(source)
}

fn meter(samples: &[Estimate], base: f32) -> f32 {
    let mut sum = 0f64;
    let mut total = 0f64;
    let mut close = 0.;
    for p in samples.iter().step_by(5) {
        let weight = if p.inverse_depth > 0. { 1. } else { 0.14 };
        sum += (0.002 + y(p.rgb).min(1.8) as f64).ln() * weight;
        total += weight;
        // A room may face an entire row of bright windows. Let the
        // near-field occupy more of the meter without lifting open nights.
        if p.inverse_depth > 0.25 && y(p.rgb) < 0.079 {
            close += 1.;
        }
    }
    let room = (close / total.max(1.) as f32 - 0.16).clamp(0., 0.48) / 0.48;
    let keyed = (0.105 + 0.028 * room) / (sum / total.max(1e-8)).exp() as f32;
    (base * 0.18 + keyed * 0.82).clamp(0.45 * base, (3.1 + 12. * room) * base)
}

#[inline]
fn display(rgb: Vec3) -> Vec3 {
    // Per-channel shoulder and a slight desaturation towards paper white.
    let x = rgb.max(Vec3::ZERO);
    let mapped = (x * (x * 2.51 + Vec3::splat(0.03)))
        / (x * (x * 2.43 + Vec3::splat(0.59)) + Vec3::splat(0.14));
    let c = mapped.lerp(Vec3::splat(y(mapped)), 0.08 + 0.12 * y(mapped));
    c.clamp(Vec3::ZERO, Vec3::ONE)
}
#[inline]
fn encode(v: f32, grain: f32) -> u8 {
    let srgb = if v <= 0.0031308 {
        v * 12.92
    } else {
        1.055 * v.powf(1. / 2.4) - 0.055
    };
    (srgb * 255. + grain + 0.5) as u8
}

pub(super) fn film(
    pixels: &[Estimate],
    s: &Settings,
    base: f32,
    stop: &AtomicBool,
    workers: usize,
) -> Option<(image::RgbImage, f32)> {
    let exposure = s.ev.map_or_else(|| meter(pixels, base), f32::exp2);
    let rgb = if s.filter && s.samples < 1024 {
        reconstruct(pixels, s, stop, workers)?
    } else {
        pixels.iter().map(|v| v.rgb).collect()
    };
    let mut film = image::RgbImage::new(s.width, s.height);
    let center = bevy::math::Vec2::new(s.width as f32, s.height as f32) * 0.5;
    for (i, (p, c)) in film.pixels_mut().zip(rgb).enumerate() {
        let xy =
            bevy::math::Vec2::new((i % s.width as usize) as f32, (i / s.width as usize) as f32);
        let aperture = 1. - 0.15 * (xy - center).length_squared() / center.length_squared();
        let encoded = display(c * (aperture * exposure));
        let dither = (hash(i as u32) as f32 / 4294967296. - 0.5) * 0.96;
        *p = image::Rgb(encoded.to_array().map(|x| encode(x, dither)));
    }
    Some((film, exposure.log2()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn filter_reduces_noise_but_preserves_depth_edges() {
        let s = Settings {
            width: 56,
            height: 15,
            samples: 8,
            ..Default::default()
        };
        let mut p = Vec::new();
        for k in 0..s.width * s.height {
            let left = k % s.width < 28;
            p.push(Estimate {
                rgb: Vec3::splat(
                    (if left { 0.11 } else { 0.28 })
                        + 0.026 * ((hash(k) as f32 / 2147483648.) - 1.),
                ),
                n: Vec3::Y,
                albedo: Vec3::splat(0.5),
                inverse_depth: if left { 0.1 } else { 1. },
                variance: 0.0003,
            });
        }
        let clean = reconstruct(&p, &s, &AtomicBool::new(false), 3).unwrap();
        let mse = |values: &[Vec3]| {
            values
                .iter()
                .enumerate()
                .map(|(i, c)| (c.x - if i % 56 < 28 { 0.11 } else { 0.28 }).powi(2))
                .sum::<f32>()
        };
        let original = p.iter().map(|a| a.rgb).collect::<Vec<_>>();
        assert!(mse(&clean) < 0.3 * mse(&original));
        assert!(clean[27].x < 0.14 && clean[28].x > 0.25);
    }

    #[test]
    fn display_is_finite_and_monotone() {
        let mut last = 0.;
        for n in 0..10000 {
            let x = display(Vec3::splat(n as f32 * 0.01)).x;
            assert!(x.is_finite() && x >= last - 1e-6);
            last = x;
        }
    }
}
