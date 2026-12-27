//! Bellwater's world model. No dependency on rendering, wall time, or input.
//! One unit on the map is one metre. Time zero is a late spring afternoon.

mod access;
mod experiment;
mod land;
pub use experiment::*;
pub use land::*;
mod climate;
mod decay;
mod ecology;
mod map;
mod solar;
mod structure;
mod timeline;
mod water;

pub use access::site_light;
pub use climate::*;
pub use decay::*;
pub use ecology::*;
pub use map::*;
pub use solar::*;
pub use structure::*;
pub use timeline::*;
pub use water::*;

/// A keyed sample, independent of iteration order, LOD, and thread scheduling.
pub fn hash(key: u64) -> u64 {
    let mut n = key.wrapping_add(0x9e3779b97f4a7c15);
    n = (n ^ (n >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    n = (n ^ (n >> 27)).wrapping_mul(0x94d049bb133111eb);
    n ^ (n >> 31)
}

pub fn sample(key: u64) -> f32 {
    (hash(key) >> 40) as f32 / 16_777_216.0
}

fn unit(n: f32) -> f32 {
    n.clamp(0., 1.)
}
