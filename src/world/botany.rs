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
            for j in 0..5 {
                let angle = y + TAU * j as f32 / 5. + rng.range(-0.41, 0.41);
                let (sn, cs) = angle.sin_cos();
                let v = vec3(sn, 0., cs);
                let a = p + Vec3::Y * rng.range(0.29, 0.61) * height;
                let b = p + v * rng.range(0.38, 0.64) * width + Vec3::Y * 0.053 * scale;
                // Turn out from the flare, tapering back below grade.
                let bend = Vec3::Y.cross(v) * rng.range(-0.52, 0.52);
                let reach = rng.range(0.57, 1.68) * c.roots.min(scale);
                let q = b + (v + bend) * reach - Vec3::Y * 0.094 * scale;
                let r = rng.range(0.064, 0.118) * scale;
                m.tube(Bark, a, b, 1.49 * r, r, 5, ink(0x594530));
                m.tube(Bark, b - v * r * 0.54, q, r, 0.17 * r, 5, ink(0x54422d));
            }
        }
    }
    trees
}

/// The same bent centreline gives us both the trunk skin and the graft
/// positions. Align UVs with the grain and flare into ridges at the roots.
fn trunk(m: &mut Canvas, axis: &[Vec3; 7], girth: f32, bark: Vec3, detail: Detail) {
    if detail == Detail::Far {
        for (a, b, r, s) in [(0, 2, 0.25, 0.17), (2, 4, 0.17, 0.11), (4, 6, 0.11, 0.02)] {
            m.tube(Bark, axis[a], axis[b], r * girth, s * girth, 4, bark);
        }
        return;
    }
    let sides = if detail == Detail::Near { 12 } else { 5 };
    let radius = [0.39, 0.23, 0.18, 0.154, 0.113, 0.072, 0.016];
    let value = [0.43, 0.82, 1.0, 0.92, 0.86, 0.91, 1.0];
    let ring = |i: usize, j: usize| {
        let u = (j % sides) as f32 / sides as f32;
        let (s, c) = (TAU * (u + i as f32 * 0.015)).sin_cos();
        let radial = vec3(s, 0., c);
        let ridges = if sides == 5 { 2. } else { 5. };
        let ridge = (TAU * ridges * u).cos();
        let flare = [0.39, 0.16, 0.074, 0.053, 0.04, 0.02, 0.][i];
        let pos = axis[i] + radial * (radius[i] * girth * (1. + flare * ridge));
        let normal = (radial + Vec3::Y * flare).normalize();
        let uv = vec2(j as f32 / sides as f32, -pos.y);
        (pos, normal, uv, bark * (value[i] * (1. + ridge * 0.21)))
    };
    for i in 0..axis.len() - 1 {
        for j in 0..sides {
            let corners = [
                ring(i, j),
                ring(i, j + 1),
                ring(i + 1, j + 1),
                ring(i + 1, j),
            ];
            m.square(
                Bark,
                corners.map(|v| v.0),
                corners.map(|v| v.1),
                corners.map(|v| v.2),
                corners.map(|v| v.3),
            );
        }
    }
}

/// Distribute small overlapping sprays *around* a twig tip. One near-horizontal
/// spray catches skylight from above. Normals follow the tuft, not each sheet.
fn spray(
    m: &mut Canvas,
    tip: Vec3,
    out: Vec3,
    size: Vec2,
    finish: Finish,
    tone: Vec3,
    rng: &mut Rng,
    count: usize,
) {
    let heading = rng.range(0., TAU);
    for k in 0..count {
        let (s, c) = (heading + k as f32 * 2.4 + rng.range(-0.23, 0.23)).sin_cos();
        let face = vec3(s, 0., c);
        let across = vec3(c, rng.range(-0.23, 0.23), -s).normalize();
        let pitch = if k == 2 { 1.28 } else { rng.range(-0.86, 0.86) };
        let (sin, cos) = pitch.sin_cos();
        let up = Vec3::Y * cos + face * sin;
        let w = size.x * rng.range(0.83, 1.17);
        let h = size.y * rng.range(0.83, 1.17);
        let center = tip + face * w * 0.127 + Vec3::Y * h * rng.range(-0.08, 0.15);
        let mut p = points(center, across * w, up * h);
        p[2] += face * (w * 0.22);
        p[0] += face * (w * 0.1);
        let normal =
            p.map(|v| (Vec3::Y * 0.92 + out * 0.46 + (v - tip) / size.max_element()).normalize());
        let colors = p.map(|v| {
            let light = (0.47 + (v.y - tip.y) / h).clamp(0., 1.);
            let shade = vec3(0.34, 0.43, 0.49);
            let sun = vec3(1.46, 1.32, 1.04);
            tone * shade.lerp(sun, light)
        });
        m.square(finish, p, normal, stamp(0, 1), colors);
    }
}

/// Independent meshes let Bevy instance canopy and woody parts separately.
pub fn prototype(variety: usize, detail: Detail) -> Vec<(Finish, Mesh)> {
    let mut m = Canvas::default();
    let seed = 661 + variety as u64 * 3743;
    let mut rng = Rng(seed);
    // Broad, vase-shaped, tiered evergreen, columnar, and weeping habits.
    let (wood, leaf, height, spread, lift) = match variety {
        0 => (0x59473b, 0x8a9e50, 9.2, 3.52, 1.26),
        1 => (0x695548, 0x7c9751, 10.4, 3.15, 2.6),
        2 => (0x493c33, 0x547958, 10.2, 3.15, 0.43),
        3 => (0x988779, 0x9fae56, 11.8, 1.6, 2.02),
        _ => (0x544534, 0x708f52, 8.6, 3.17, 1.54),
    };
    let evergreen = variety == 2;
    let finish = if evergreen { Evergreen } else { Leaf };
    let bark = ink(wood);
    let tint = ink(leaf);
    let girth = if variety == 3 { 0.79 } else { 1. };
    let lean = rng.dir() * rng.range(0.23, 0.56) * (spread / 3.);
    let bend = Vec3::Y.cross(lean);
    let near = detail == Detail::Near;
    let far = detail == Detail::Far;
    let axis = [
        Vec3::NEG_Y * 0.065,
        Vec3::Y * 0.48 + lean * 0.07,
        Vec3::Y * height * 0.2 + lean * 0.34,
        Vec3::Y * height * 0.36 + lean * 0.82 + bend * 0.38,
        Vec3::Y * height * 0.55 + lean + bend * 0.17,
        Vec3::Y * height * 0.74 + lean * 1.56 - bend * 0.24,
        Vec3::Y * height * 0.92 + lean * 1.42,
    ];
    trunk(&mut m, &axis, girth, bark, detail);

    // Keep each limb's layout stable when detail levels drop twigs or
    // consolidate foliage. Only the detail of the shared meshes changes.
    for j in 0..12 {
        let mut rng = Rng(hash(seed ^ ((j + 1) * 719)));
        let t = j as f32 / 11.;
        let (s, c) = (j as f32 * 2.39996 + rng.range(-0.37, 0.37)).sin_cos();
        let out = vec3(s, 0., c);
        let side = Vec3::Y.cross(out);
        let f = 2.3 + t * 3.23 + rng.range(-0.12, 0.12);
        let i = f as usize;
        let start = axis[i].lerp(axis[i + 1], f.fract());
        let taper = if evergreen {
            1. - 0.92 * t
        } else {
            1. - 0.84 * t * t
        };
        let reach = spread * taper * rng.range(0.73, 1.12);
        let rise = (lift * rng.range(0.67, 1.28)).min(height - start.y);
        let elbow = start
            + out * (reach * 0.39)
            + Vec3::Y * (rise * 0.55)
            + side * reach * rng.range(-0.17, 0.17);
        let wrist = start
            + out * (reach * 0.72)
            + Vec3::Y * (rise * 0.69)
            + side * reach * rng.range(-0.19, 0.19);
        let tip = start + out * reach + Vec3::Y * rise;
        let r = girth * (0.12 - t * 0.073);
        if !far {
            m.tube(
                Bark,
                start,
                elbow,
                r,
                r * 0.68,
                if near { 5 } else { 4 },
                bark * 0.85,
            );
            if near {
                m.tube(Bark, elbow, wrist, r * 0.73, r * 0.38, 4, bark);
                m.tube(Bark, wrist, tip, r * 0.43, 0.012, 4, bark);
            } else {
                m.tube(Bark, elbow, tip, r * 0.73, 0.016, 3, bark);
            }
        }
        let scale = rng.range(0.88, 1.13) * (0.93 + taper * 0.13);
        let size = match variety {
            2 => vec2(2.6, 1.47),
            3 => vec2(1.44, 2.32),
            _ => vec2(2.36, 2.13),
        } * scale;
        let (forks, sheets, factor) = match detail {
            Detail::Near => (4, 3, 1.),
            Detail::Middle => (2, 2, 1.38),
            Detail::Far => (1, 2, 1.77),
        };
        for k in 0..forks {
            let mut twig = Rng(hash(rng.0 ^ ((k + 1) * 493)));
            let end = if k == 0 {
                tip
            } else {
                let a = if k == 1 { elbow } else { wrist };
                let sign = if k == 2 { -1. } else { 1. };
                let dy = if variety == 4 && k > 1 {
                    -0.48
                } else {
                    twig.range(0.12, 0.64)
                };
                let b = a
                    + side * sign * size.x * twig.range(0.27, 0.54)
                    + out * (reach * twig.range(0.04, 0.3))
                    + Vec3::Y * dy * size.y;
                m.tube(Bark, a, b, r * 0.42, 0.01, 3, bark);
                b
            };
            let tone = tint * (0.81 + t * 0.45) * twig.range(0.69, 1.28);
            spray(
                &mut m,
                end,
                out,
                size * factor,
                finish,
                tone,
                &mut twig,
                sheets,
            );
        }
    }
    m.bake()
}

pub fn tuft(m: &mut Canvas, p: Vec3, h: f32, rng: &mut Rng, kind: usize) {
    let d = rng.dir();
    let mut local = Rng(hash(rng.0 ^ 3143));
    let col = match kind {
        0 => ink(0x7f9148).lerp(ink(0xc09f5d), local.f().powi(4)),
        1 => ink(0x58753c),
        2 => ink(0x66854b),
        _ => ink(0x5a8346),
    } * rng.range(0.71, 1.46);
    let lean = rng.dir() * h * rng.range(0.07, 0.43);
    for across in [d, d.cross(Vec3::Y)] {
        let w = h * if kind == 0 {
            rng.range(1.35, 2.25)
        } else {
            rng.range(0.96, 1.54)
        };
        let face = across.cross(Vec3::Y);
        let base = p - Vec3::Y * 0.027;
        let top = p + lean + Vec3::Y * h * local.range(0.82, 1.16) + face * h * 0.21;
        let twist = face * local.range(-0.25, 0.25) + Vec3::Y * local.range(-0.18, 0.18);
        let v = [
            base - across * w * 0.36,
            base + across * w * 0.36,
            top + (across + twist) * w * 0.58,
            top - (across + twist) * w * 0.58,
        ];
        let normals = v.map(|point| (Vec3::Y * h + (point - p) + face * h * 0.35).normalize());
        m.square(
            Herb,
            v,
            normals,
            stamp(kind, 2),
            [col * 0.26, col * 0.32, col * 1.31, col * 1.43],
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
                    let bottom = p + rng.dir() * rng.range(0., 0.24) - Vec3::Y * 0.027;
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
    let vines = (cover * 7.).ceil() as usize;
    for v in 0..vines {
        let mut rng = Rng(hash(key ^ (v as u64 * 212)));
        let up = v % 3 != 1;
        let anchor = rng.range(-0.48, 0.48) * w;
        let length = (h * rng.range(0.56, 1.39) * cover).min(h);
        let phase = rng.f() * TAU;
        let frequency = rng.range(0.7, 1.9);
        let tint = rgb(&[0x557435, 0x708c40, 0x476932, 0x709055], rng.0);
        let point = |d: f32| {
            let y = if up { d + 0.08 } else { h - d };
            let x = anchor + 0.39 * (phase + d * frequency).sin() + 0.078 * (d * 4.21).cos();
            let z = if y < 3.36 { 0.57 } else { 0.31 };
            vec3(x, y, z + 0.046 * (d * 1.91 + phase).sin())
        };
        let mut p = point(0.);
        let count = (length / if near { 0.52 } else { 1.08 }).ceil() as usize;
        for j in 0..count {
            let t = (j + 1) as f32 / count as f32;
            let q = point(length * t);
            let size = rng.range(0.87, 1.71) * (0.6 + 0.65 * cover) * (1. - 0.43 * t);
            let col = tint * rng.range(0.74, 1.31);
            let out = vec3(1., rng.range(-0.43, 0.43), rng.range(-0.19, 0.19));
            let y = vec3(-out.y, 1., rng.range(-0.18, 0.18));
            let center = p.lerp(q, 0.5);
            let sheet = points(center, out * size, y * size * 1.22);
            m.square(
                Herb,
                sheet,
                sheet.map(|a| (vec3(0., 0.55, 1.) + (a - center) * 0.68).normalize()),
                stamp(3, 2),
                [col * 0.53, col * 0.64, col * 1.34, col * 1.3],
            );
            if near {
                m.tube(
                    Bark,
                    p,
                    q,
                    0.031 - 0.018 * t,
                    0.028 - 0.018 * t,
                    4,
                    ink(0x5a4b30),
                );
                let side = if j % 2 == 0 { 1. } else { -1. };
                let stem = vec3(side * rng.range(0.32, 0.85), rng.range(-0.74, 0.39), 0.36) * size;
                let across = vec3(-stem.y, stem.x, 0.);
                m.square(
                    Herb,
                    points(center + stem * 0.5, across, stem),
                    [vec3(0.36 * side, 0.48, 0.8); 4],
                    stamp(2, 2),
                    [col * 0.61, col * 0.71, col * 1.35, col * 1.24],
                );
            }
            p = q;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounded_instanced_tree_meshes() {
        for variety in 0..SPECIES {
            for (detail, budget) in [
                (Detail::Near, 2000),
                (Detail::Middle, 800),
                (Detail::Far, 150),
            ] {
                let meshes = prototype(variety, detail);
                assert_eq!(meshes.len(), 2);
                let leaves = if variety == 2 { Evergreen } else { Leaf };
                assert!(meshes.iter().any(|(finish, _)| *finish == Bark));
                assert!(meshes.iter().any(|(finish, _)| *finish == leaves));
                assert!(
                    meshes
                        .iter()
                        .map(|(_, mesh)| mesh.count_vertices())
                        .sum::<usize>()
                        <= budget
                );
            }
        }
    }
}
