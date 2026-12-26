//! Reusable crown and trunk meshes, undergrowth and climbing plants.
use super::{
    Detail, Scene,
    mesh::{Finish::*, *},
};
use bevy::{
    math::{vec2, vec3},
    prelude::*,
};
use district::{Cell, Site, Surface, center, hash, sample};
use std::f32::consts::TAU;

pub const SPECIES: usize = 5;
pub struct Tree {
    pub transform: Transform,
    pub variety: usize,
    pub detail: Detail,
}
pub fn root(i: usize, site: Site) -> Vec3 {
    let [x, z] = center(i);
    let d = if site.surface == Surface::Planter {
        0.26
    } else {
        2.32
    };
    vec3(
        x + d * (sample(site.key ^ 562) - 0.5),
        site.surface.height(),
        z + d * (sample(site.key ^ 563) - 0.5),
    )
}
pub fn growth(c: &Cell) -> f32 {
    (c.tree * 1.63).max(0.051)
}
pub fn trees(m: &mut Canvas, s: Scene) -> Vec<Tree> {
    let mut trees = Vec::new();
    for &i in &s.map.chunks[s.block] {
        let site = s.map.sites[i];
        let c = &s.state.cells[i];
        if c.tree == 0. || (s.far() && c.tree < 0.15) {
            continue;
        }
        let scale = growth(c);
        let p = root(i, site);
        let y = sample(site.key ^ 130) * TAU;
        let width = scale * (0.73 + sample(site.key ^ 122) * 0.54);
        let height = scale * (0.9 + sample(site.key ^ 123) * 0.41);
        let detail = match (s.detail, scale) {
            (_, v) if v < 0.26 => Detail::Far,
            (Detail::Near, v) if v < 0.48 => Detail::Middle,
            (q, _) => q,
        };
        trees.push(Tree {
            variety: (hash(site.key ^ 113) % SPECIES as u64) as usize,
            transform: Transform {
                translation: p,
                rotation: Quat::from_rotation_y(y),
                scale: vec3(width, height, width),
            },
            detail,
        });
        if !s.far() {
            m.shade(p + Vec3::Y * 0.043, 6.8 * width, 6.6 * width, 0.55);
            m.shade(p + Vec3::Y * 0.046, 1.56 * width, 1.48 * width, 0.8);
        }
        if s.near() && c.roots > 0.21 {
            let mut rng = Rng(site.key ^ 323);
            for _ in 0..5 {
                let v = rng.dir();
                let a = p + Vec3::Y * 0.54 * scale;
                let b = p + v * 0.55 * scale + Vec3::Y * 0.087 * scale;
                let q = p + v * rng.range(1.2, 2.4) * c.roots + Vec3::Y * 0.038;
                m.tube(Stone, a, b, 0.13 * scale, 0.107 * scale, 5, ink(0x594530));
                m.tube(Stone, b, q, 0.107 * scale, 0.023, 5, ink(0x54422d));
            }
        }
    }
    trees
}

/// Independent meshes let Bevy instance canopy and woody parts separately.
pub fn prototype(variety: usize, detail: Detail) -> Vec<(Finish, Mesh)> {
    let mut m = Canvas::default();
    let mut rng = Rng(661 + variety as u64 * 3743);
    let (wood, leaf) = match variety {
        0 => (0x5a473a, 0x96ad4b),
        1 => (0x6a5646, 0x7f9d4c),
        2 => (0x473d31, 0x558158),
        3 => (0x958477, 0xa4b652),
        _ => (0x534533, 0x6a9354),
    };
    let bark = ink(wood);
    let tint = ink(leaf);
    let lean = rng.dir() * rng.range(0.14, 0.56);
    let height = if variety == 3 { 11.8 } else { 9.2 };
    let width = if variety == 3 { 0.61 } else { 1. };
    let far = detail == Detail::Far;
    let near = detail == Detail::Near;
    let sides = if near { 9 } else { 5 };
    let base = vec3(0., -0.04, 0.);
    let a = Vec3::Y * height * 0.2 + lean * 0.42;
    let b = Vec3::Y * height * 0.39 + lean;
    let top = Vec3::Y * height * 0.91 + lean * 1.57;
    m.tube(
        Stone,
        base,
        a,
        0.274 * width,
        0.19 * width,
        sides,
        bark * 0.84,
    );
    m.tube(Stone, a, b, 0.19 * width, 0.162 * width, sides, bark);
    m.tube(Stone, b, top, 0.16 * width, 0.043, sides, bark);
    let count = if far {
        4
    } else if near {
        12
    } else {
        8
    };
    for j in 0..count {
        let t = j as f32 / count as f32;
        let (sn, cs) = (j as f32 * 2.39996).sin_cos();
        let d = vec3(sn, 0., cs);
        let start = a.lerp(top, 0.18 + t * 0.7);
        let length = (1. - t * t) * width * rng.range(2.2, 3.64);
        let joint = start + d * (length * 0.52) + Vec3::Y * rng.range(0.41, 1.14);
        let end = start + d * length + Vec3::Y * rng.range(1.34, 2.3);
        if !far {
            m.tube(
                Stone,
                start,
                joint,
                0.134 * (1. - t * 0.56),
                0.076,
                5,
                bark * 0.87,
            );
            m.tube(Stone, joint, end, 0.076, 0.032, 5, bark);
        }
        let sprays = if near {
            4
        } else if far {
            1
        } else {
            2
        };
        for q in 0..sprays {
            let p = if q == 0 {
                end
            } else {
                let r = joint
                    + rng.dir() * rng.range(0.65, 1.69) * width
                    + Vec3::Y * rng.range(0.36, 1.62);
                m.tube(Stone, joint, r, 0.045, 0.016, 4, bark);
                r
            };
            let size = match detail {
                Detail::Near => 2.68,
                Detail::Middle => 3.47,
                Detail::Far => 6.17,
            };
            let w = size * rng.range(0.83, 1.11);
            let count = if near && q == 0 { 5 } else { 3 };
            let tone = tint * rng.range(0.74, 1.32) * (0.86 + 0.51 * t);
            for k in 0..count {
                let angle = k as f32 * TAU / count as f32 + rng.range(-0.16, 0.16);
                let (s, c) = angle.sin_cos();
                let across = vec3(c, 0., s) * (w * width);
                let up = (Vec3::Y + vec3(-s, 0., c) * rng.range(-1.25, 1.25)).normalize() * w;
                let normal = (Vec3::Y * 0.83 + d * 0.48 + vec3(-s, 0., c) * 0.18).normalize();
                let mut v = points(p, across, up);
                v[0] += d * 0.24;
                v[2] -= d * 0.33;
                m.square(
                    if variety == 2 { Evergreen } else { Leaf },
                    v,
                    [normal; 4],
                    stamp(0, 1),
                    [tone * 0.55, tone * 0.7, tone * 1.3, tone * 1.24],
                );
            }
        }
    }
    m.bake()
}

pub fn tuft(m: &mut Canvas, p: Vec3, h: f32, rng: &mut Rng, kind: usize) {
    let d = rng.dir();
    let col = match kind {
        0 => ink(0x93a549),
        1 => ink(0x527b3d),
        2 => ink(0x688d4b),
        _ => ink(0x5a8346),
    } * rng.range(0.71, 1.46);
    let lean = rng.dir() * h * rng.range(0.07, 0.43);
    let y = Vec3::Y * h + lean;
    for across in [d, d.cross(Vec3::Y)] {
        let normal = (Vec3::Y + across * 0.27).normalize();
        let width = if kind == 0 {
            rng.range(1.35, 2.25)
        } else {
            rng.range(0.96, 1.54)
        };
        let v = points(p + y * 0.487, across * h * width, y);
        m.square(
            Herb,
            v,
            [normal; 4],
            stamp(kind, 2),
            [col * 0.36, col * 0.42, col * 1.37, col * 1.48],
        );
    }
}

pub fn understory(m: &mut Canvas, s: Scene) {
    for &i in &s.map.chunks[s.block] {
        let site = s.map.sites[i];
        let cell = s.state.cells[i];
        if site.lot.is_some() && !cell.exposed {
            continue;
        }
        let [x, z] = center(i);
        let center = vec3(x, site.surface.height(), z);
        if cell.grass < 0.03 && cell.scrub < 0.03 {
            continue;
        }
        let mut rng = Rng(site.key ^ 8_121);
        let garden = site.surface == Surface::Garden;
        let pit = site.surface == Surface::Planter;
        let strength = (cell.grass * 1.14 + cell.scrub * 0.99 + cell.litter * 0.45).min(1.);
        let cover = if pit { 0.63 + cell.damage * 1.2 } else { 1.82 };
        let tint = ink(0x789542).lerp(ink(0x685533), (cell.litter * 0.84).min(0.82));
        if strength > 0.1 && (!garden || !s.far()) {
            for _ in 0..(if s.near() { 5 } else { 2 }) {
                let p = center
                    + rng.dir() * rng.range(0., cover * 0.85)
                    + Vec3::Y * rng.range(0.02, 0.033);
                let size = vec2(rng.range(0.54, 1.18), rng.range(0.47, 1.25)) * cover * strength;
                let across = rng.dir();
                m.square(
                    Moss,
                    points(
                        p,
                        across * size.x * 2.61,
                        Vec3::Y.cross(across) * size.y * 2.61,
                    ),
                    [Vec3::Y; 4],
                    stamp(0, 1),
                    [tint * rng.range(0.66, 1.29); 4],
                );
            }
        }
        if s.far() {
            continue;
        }
        let count = if s.near() { 44. } else { 10. };
        for n in 0..(count * strength) as usize {
            // Give each tuft its own random stream, so new flowers never
            // move the other plants when a threshold or a LOD changes.
            let mut rng = Rng(hash(site.key ^ 8_121 ^ (n as u64 * 451)));
            let p = center + vec3(rng.range(-cover, cover), 0.021, rng.range(-cover, cover));
            let shrub = rng.f() < cell.scrub * 0.28;
            let kind = if shrub {
                1
            } else if rng.f() < 0.27 {
                2
            } else {
                0
            };
            let h = if shrub {
                rng.range(0.39, 1.01) * (0.43 + cell.scrub) * site.depth.min(1.2)
            } else {
                rng.range(0.18, 0.69) * (0.48 + cell.grass) * (0.58 + site.depth.min(1.) * 0.49)
            };
            tuft(m, p, h, &mut rng, kind);
            if s.near() && h > 0.22 {
                m.shade(p + Vec3::Y * 0.022, h * 1.69, h * 1.56, 0.54);
            }
            if s.near() && rng.f() < 0.112 && !shrub {
                let petals = 1.31
                    * rgb(
                        &[0xffc33c, 0xffe668, 0xfef5dd, 0xd3b6df, 0xf4a459],
                        site.key,
                    );
                for _ in 0..3 {
                    let bottom = p + rng.dir() * rng.range(0., 0.24);
                    let head = bottom + rng.dir() * 0.1 + Vec3::Y * h * rng.range(0.84, 1.42);
                    let stem = head - bottom;
                    m.rect(
                        Stone,
                        bottom + stem * 0.5,
                        Vec3::X * 0.009,
                        stem,
                        ink(0x7e932f),
                    );
                    m.rect(
                        Stone,
                        bottom + stem * 0.5,
                        Vec3::NEG_Z * 0.009,
                        stem,
                        ink(0x81963b),
                    );
                    let r = rng.range(0.039, 0.067);
                    let axis = (Vec3::Y + rng.dir() * rng.range(0.15, 1.14)).normalize();
                    let u = axis.any_orthonormal_vector();
                    let v = axis.cross(u);
                    for k in 0..5 {
                        let (sn, cs) = (TAU * k as f32 / 5.).sin_cos();
                        let out = (u * cs + v * sn) * r;
                        let edge = axis.cross(out) * 0.36;
                        let up = axis * rng.range(0.011, 0.032);
                        let mid = head + out * 0.59 + up * 0.3;
                        let points = [head, mid - edge, head + out + up, mid + edge];
                        m.square(
                            Sign,
                            points,
                            [axis; 4],
                            stamp(0, 1),
                            [petals, petals, petals * 1.36, petals],
                        );
                        m.square(
                            Sign,
                            [points[0], points[3], points[2], points[1]],
                            [axis; 4],
                            stamp(0, 1),
                            [petals * 0.82; 4],
                        );
                    }
                    m.ground(
                        Sign,
                        head + Vec3::Y * 0.009,
                        r * 0.62,
                        r * 0.62,
                        ink(0xffb533),
                    );
                }
            }
        }
    }
}

pub fn ivy(m: &mut Canvas, w: f32, h: f32, cover: f32, key: u64, near: bool) {
    let mut rng = Rng(key ^ 212);
    let vines = (cover * 7.).ceil() as i32;
    for v in 0..vines {
        let up = v % 3 != 1;
        let anchor = rng.range(-0.48, 0.48) * w;
        let length = h * rng.range(0.56, 1.39) * cover;
        let count = (length / if near { 0.52 } else { 1.08 }).ceil() as usize;
        for j in 0..count {
            let d = length * j as f32 / count as f32;
            let y = if up { d + 0.28 } else { h - d };
            if y > h + 0.29 || y < 0. {
                continue;
            }
            let x = anchor + 0.32 * (d * 1.53).sin() + rng.range(-0.13, 0.13);
            let z = if y < 3.36 { 0.57 } else { 0.31 };
            let p = vec3(x, y, z);
            let size = rng.range(0.87, 1.71)
                * (0.6 + 0.65 * cover)
                * (1. - 0.47 * j as f32 / count as f32);
            let col = rgb(&[0x557435, 0x769440, 0x476932, 0x749455], rng.0) * rng.range(0.79, 1.3);
            m.square(
                Herb,
                points(p, Vec3::X * size, Vec3::Y * size * 1.22),
                [vec3(0., 0.6, 0.8); 4],
                stamp(3, 2),
                [col * 0.64, col * 0.79, col * 1.34, col * 1.3],
            );
            if near {
                let q = p + vec3(0.12, 0.71, 0.042);
                m.tube(Stone, p, q, 0.031, 0.02, 4, ink(0x5a4b30));
                m.square(
                    Herb,
                    points(
                        p + Vec3::Z * 0.12,
                        vec3(0.43, 0., 0.47) * size,
                        Vec3::Y * size,
                    ),
                    [Vec3::Y; 4],
                    stamp(2, 2),
                    [col; 4],
                );
            }
        }
    }
}
