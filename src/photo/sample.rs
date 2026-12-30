//! Prefix-stable, scrambled Sobol pairs. Pixel address, path number and draw
//! dimension completely determine the ray, even if the worker count changes.
use bevy::math::{Vec2, Vec3, vec2};
use std::f32::consts::TAU;

#[inline]
pub(super) fn hash(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846ca68b);
    x ^ (x >> 16)
}

// Reverse the bits, then scramble each digit conditioned on the higher
// ones. The odd multiplication and triangular xors are permutations.
#[inline]
fn scramble(mut x: u32, seed: u32) -> f32 {
    x = x.wrapping_add(seed);
    x ^= x.wrapping_mul(0x6c50b47c);
    x ^= x.wrapping_mul(0xb82f1e52);
    x ^= x.wrapping_mul(0xc7afe638);
    x ^= x.wrapping_mul(0x8d22f6e6);
    ((x.reverse_bits() >> 9) as f32 + 0.5) * (1. / 8388608.)
}

#[inline]
fn second(mut k: u32) -> u32 {
    // Binary Pascal transform. The second direction sequence is
    // 1, 11, 101, 1111, 10001, ... with MSB first in the final number.
    k ^= (k & 0xaaaa_aaaa) >> 1;
    k ^= (k & 0xcccc_cccc) >> 2;
    k ^= (k & 0xf0f0_f0f0) >> 4;
    k ^= (k & 0xff00_ff00) >> 8;
    k ^ (k >> 16)
}
pub(super) struct Sampler {
    pixel: u32,
    index: u32,
    state: u32,
    dimension: u32,
}
impl Sampler {
    #[inline]
    pub fn new(pixel: u32, index: u32) -> Self {
        let pixel = hash(pixel.wrapping_add(0x2e7b5ac9));
        Self {
            pixel,
            index,
            state: 0,
            dimension: 0,
        }
    }
    #[inline]
    pub fn pair(&mut self) -> Vec2 {
        let seed = hash(self.pixel.wrapping_add(self.dimension));
        self.dimension = self.dimension.wrapping_add(0x9e3779b1);
        // Reorder the sample index independently for each pair, retaining
        // stratification for every power-of-two sample prefix.
        let mut i = self.index.reverse_bits();
        i ^= i.wrapping_mul(seed & 0xffff_fffe);
        i ^= i.wrapping_mul(0x3cd4_2e92);
        let k = i.reverse_bits();
        vec2(
            scramble(k, seed),
            scramble(second(k), hash(seed ^ 0x8fb2_143f)),
        )
    }
    #[inline]
    pub fn draw(&mut self) -> f32 {
        // Stratify the first material choice independently per pixel.
        // Short prefixes of an additive sequence can miss one lobe for
        // multiple paths. Subsequent choices retain independent rotations
        // so two successive panes do not always take the same branch.
        const WEYL: [u32; 8] = [
            0x243f6a89, 0x6a09e667, 0xbb67ae85, 0x3c6ef373, 0xa54ff53b, 0x510e527f, 0x9b05688d,
            0x1f83d9ab,
        ];
        let k = self.state;
        self.state += 1;
        let shift = hash(self.pixel ^ k.wrapping_add(0x65afcd13));
        if k == 0 {
            let mut i = self.index.reverse_bits();
            i ^= i.wrapping_mul(shift & 0xffff_fffe);
            return scramble(i.reverse_bits(), shift);
        }
        let u = shift.wrapping_add(self.index.wrapping_mul(WEYL[k as usize % WEYL.len()]));
        (u >> 8) as f32 * (1. / 16777216.)
    }
    #[inline]
    pub fn disk(&mut self) -> Vec2 {
        let uv = self.pair();
        let (s, c) = (TAU * uv.y).sin_cos();
        vec2(c, s) * uv.x.sqrt()
    }
}

#[inline]
pub(super) fn hemisphere(disk: Vec2, n: Vec3) -> Vec3 {
    let (x, y) = n.any_orthonormal_pair();
    x * disk.x + y * disk.y + n * (1. - disk.length_squared()).max(0.).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn first_lobe_covers_each_stratum_even_at_low_sample_counts() {
        for k in [2, 4, 8, 16, 32] {
            for id in 0..92 {
                let mut seen = 0_u32;
                for j in 0..k {
                    let mut rng = Sampler::new(id, j);
                    let _film = rng.pair();
                    seen |= 1 << ((rng.draw() * k as f32) as u32);
                }
                assert_eq!(seen.count_ones(), k);
            }
        }
    }
    #[test]
    fn scramble_preserves_stratification_for_each_sample_prefix() {
        for seed in 0..21 {
            for k in [1, 2, 4, 8, 16] {
                let mut grid = [false; 256];
                for i in 0..k * k {
                    let p = Sampler::new(seed, i).pair();
                    assert!(p.min_element() > 0. && p.max_element() < 1.);
                    let cell = (p * k as f32).as_uvec2();
                    let j = (cell.x + cell.y * k) as usize;
                    assert!(!grid[j]);
                    grid[j] = true;
                }
            }
        }
    }
}
