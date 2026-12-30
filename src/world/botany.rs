//! Reusable crown and trunk meshes, undergrowth and climbing plants.
mod fallen;
pub(super) mod marsh;
mod stand;
mod wood;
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
pub const FORMS: usize = 4;
pub const PROTOTYPES: usize = SPECIES * FORMS;
pub struct Tree {
    pub transform: Transform,
    pub variety: usize,
    pub variant: usize,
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
        (x + d * (sample(site.key ^ 562) - 0.5))
            .clamp(-district::HALF_X + 0.97, district::HALF_X - 0.97),
        site.surface.height(),
        (z + d * (sample(site.key ^ 563) - 0.5))
            .clamp(-district::HALF_Z + 0.97, district::HALF_Z - 0.97),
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
        let mut p = root(i, site);
        p.y = super::terrain::datum(s.map, s.state, p.x, p.z, p.y)
            + super::streets::lift(s, p.x, p.z);
        let variety = c.species(&site) as usize;
        let key = site.key ^ (u64::from(c.cohort.generation.saturating_sub(1)) * 4553);
        let y = sample(key ^ 130) * TAU;
        // Suppress lateral growth in response to adjacent crowns. Very
        // young cohorts retain the original planting silhouette.
        let closure = if s.state.version >= 5 {
            site.neighbors
                .into_iter()
                .map(|n| s.state.cells[n].tree)
                .sum::<f32>()
                * 0.25
        } else {
            0.
        };
        let width = scale
            * (0.73 + sample(key ^ 122) * 0.54)
            * (1. - 0.36 * closure - 0.18 * c.cohort.disease);
        let height = scale * (0.9 + sample(key ^ 123) * 0.41) * (1. + 0.19 * closure);

        let detail = match (s.detail, scale) {
            (_, v) if v < 0.26 => Detail::Far,
            (Detail::Near, v) if v < 0.48 => Detail::Middle,
            (q, _) => q,
        };
        if s.state.version >= district::STRATA {
            trees.push(stand::specimen(m, s, i, p, detail, key));
            continue;
        }
        trees.push(Tree {
            variant: 0,
            variety,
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

/// A terminal shoot grows *out* of each fork. The atlas stem is at the
/// bottom centre. Arch the most exposed shoot and vary the roll of its
/// neighbours, so the leaves fan through a volume rather than one plane.
fn spray(
    m: &mut Canvas,
    tip: Vec3,
    out: Vec3,
    size: Vec2,
    variety: usize,
    tone: Vec3,
    rng: &mut Rng,
    detail: Detail,
    primary: bool,
) {
    let near = detail == Detail::Near;
    let (count, scale) = match detail {
        Detail::Near => (if primary { 4 } else { 3 }, 0.75),
        Detail::Middle => (3, 0.96),
        Detail::Far => (if primary { 2 } else { 1 }, 1.52),
    };
    let heading = rng.range(0., TAU);
    for k in 0..count {
        let (s, c) = (heading + k as f32 * 2.4 + rng.range(-0.25, 0.25)).sin_cos();
        let face = (vec3(s, 0., c) + out * 0.37).normalize();
        let angle = match variety {
            1 => rng.range(-0.21, 1.22),
            2 => rng.range(-0.28, 0.41),
            3 => rng.range(-0.64, 0.85),
            4 => rng.range(-1.43, -0.39),
            _ => rng.range(-0.66, 1.01),
        };
        let (sin, cos) = angle.sin_cos();
        let axis = Vec3::Y * sin + face * cos;
        let lateral = Vec3::Y.cross(face);
        let roll = if variety == 2 { 0.79 } else { 1.34 };
        let (sr, cr) = rng.range(-roll, roll).sin_cos();
        let across = lateral * cr + axis.cross(lateral) * sr;
        let w = size.x * scale * rng.range(0.82, 1.13);
        let h = size.y * scale * rng.range(0.84, 1.12);
        let base = tip - axis * h * if near { 0.034 } else { 0.28 };
        let bend = Vec3::Y * h * rng.range(0.055, if variety == 4 { 0.26 } else { 0.17 });
        let slot = match variety {
            2 => 2,
            4 => 1,
            3 => 3,
            _ if rng.f() < 0.28 => 3,
            _ => 0,
        };
        let mut uv = stamp(slot, 2);
        if rng.f() < 0.5 {
            uv = [uv[1], uv[0], uv[3], uv[2]];
        }
        let color = tone * rng.range(0.9, 1.08);
        let tip = base + axis * h + lateral * rng.range(-0.14, 0.14) * w;
        let twist = axis.cross(across) * rng.range(-0.38, 0.38);
        let strips = if near && k == 0 { 2 } else { 1 };
        for j in 0..strips {
            let a = j as f32 / strips as f32;
            let b = (j + 1) as f32 / strips as f32;
            let edge = |t: f32, side: f32| {
                base.lerp(tip, t) + bend * (4. * t * (1. - t)) + (across + twist * t) * (side * w)
            };
            let p = [edge(a, -0.5), edge(a, 0.5), edge(b, 0.5), edge(b, -0.5)];
            let coords = [
                uv[0].lerp(uv[3], a),
                uv[1].lerp(uv[2], a),
                uv[1].lerp(uv[2], b),
                uv[0].lerp(uv[3], b),
            ];
            let normal =
                p.map(|v| (Vec3::Y * 0.93 + out * 0.36 + (v - base) * (0.62 / h)).normalize());
            let colors = p.map(|v| {
                let light = (0.39 + (v.y - base.y) * 0.46 / h + (v - base).dot(axis) * 0.46 / h)
                    .clamp(0., 1.);
                color * vec3(0.41, 0.54, 0.61).lerp(vec3(1.43, 1.34, 1.12), light)
            });
            m.square(
                if variety == 2 { Evergreen } else { Leaf },
                p,
                normal,
                coords,
                colors,
            );
        }
    }
}

/// Independent meshes let Bevy instance canopy and woody parts separately.
pub fn prototype(id: usize, detail: Detail) -> Vec<(Finish, Mesh)> {
    let mut m = Canvas::default();
    let variety = id % SPECIES;
    let variant = id / SPECIES;
    let seed = 661 + variety as u64 * 3743 + variant.saturating_sub(1) as u64 * 25037;
    let mut rng = Rng(seed);
    // Broad, vase-shaped, tiered evergreen, columnar, and weeping habits.
    let (wood, leaf, height, spread, lift) = match variety {
        0 => (0x59473b, 0x8a9e50, 9.2, 3.52, 1.26),
        1 => (0x695548, 0x7c9751, 10.4, 3.15, 2.6),
        2 => (0x493c33, 0x547958, 10.2, 3.15, 0.43),
        3 => (0x988779, 0x9fae56, 11.8, 1.6, 2.02),
        _ => (0x544534, 0x708f52, 8.6, 3.17, 1.54),
    };
    let mut wood_mesh = wood::Wood::default();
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
        Vec3::Y * height * 0.2 + if variant > 0 { Vec3::ZERO } else { lean * 0.34 },
        Vec3::Y * height * 0.36 + lean * 0.82 + bend * 0.38,
        Vec3::Y * height * 0.55 + lean + bend * 0.17,
        Vec3::Y * height * 0.74 + lean * 1.56 - bend * 0.24,
        Vec3::Y * height * 0.92 + lean * 1.42,
    ];
    if variant > 0 {
        let trunk: [_; 5] =
            std::array::from_fn(|i| (axis[i + 2], [0.134, 0.108, 0.075, 0.048, 0.009][i] * girth));
        if far {
            wood_mesh.limb(&[trunk[0], trunk[2], trunk[4]], 4, bark);
        } else {
            wood_mesh.limb(&trunk, if near { 13 } else { 6 }, bark);
        }
    } else if far {
        wood_mesh.limb(
            &[
                (axis[0], 0.26 * girth),
                (axis[2], 0.18 * girth),
                (axis[4], 0.117 * girth),
                (axis[6], 0.014),
            ],
            4,
            bark,
        );
    } else {
        let radii = [0.38, 0.233, 0.194, 0.162, 0.12, 0.067, 0.013];
        let trunk: [_; 7] = std::array::from_fn(|i| (axis[i], radii[i] * girth));
        wood_mesh.limb(&trunk, if near { 16 } else { 7 }, bark);
    }

    // Keep each limb's layout stable when detail levels drop twigs or
    // consolidate foliage. The pine carries four whorls, maple pairs
    // diverge on opposite sides, the other three taxa branch alternately.
    for j in 0_u64..12 {
        let mut rng = Rng(hash(seed ^ ((j + 1) * 719)));
        let whorl = match variety {
            1 => 2,
            2 => 3,
            _ => 1,
        };
        let tier = (j / whorl) as f32;
        let t = tier / (12 / whorl - 1) as f32;
        let turn = tier * 2.39996 + TAU * (j % whorl) as f32 / whorl as f32;
        let (s, c) = (turn + rng.range(-0.37, 0.37)).sin_cos();
        let out = vec3(s, 0., c);
        let side = Vec3::Y.cross(out);
        let jitter = if whorl == 1 { 0.16 } else { 0.052 };
        let f = 2.51 + t * 3.02 + rng.range(-jitter, jitter);
        let i = f as usize;
        let start = axis[i].lerp(axis[i + 1], f.fract());
        let taper = match variety {
            1 => 0.79 + 0.44 * t - 0.95 * t * t,
            2 => 1. - 0.84 * t,
            3 => 0.84 + 0.16 * t - 0.72 * t.powi(3),
            _ => 1. - 0.84 * t * t,
        };
        let reach = spread * taper * rng.range(0.73, 1.12);
        let rise = (lift * rng.range(0.67, 1.28)).min(height - start.y);
        // Willow and birch arch before sagging at the outer forks. Oak
        // elbows turn back across the previous growth axis.
        let (bow, kink) = match variety {
            0 => (-0.09, 0.26),
            1 => (0.07, 0.12),
            2 => (-0.14, 0.08),
            3 => (0.19, 0.17),
            _ => (0.33, 0.12),
        };
        let curve = rng.range(-kink, kink);
        let elbow = start
            + out * (reach * 0.39)
            + Vec3::Y * (rise * 0.55 + bow * reach)
            + side * reach * curve;
        let wrist = start
            + out * (reach * 0.72)
            + Vec3::Y * (rise * 0.78 + bow * reach * 0.93)
            + side * reach * (rng.range(-0.09, 0.09) - curve * 0.36);
        let tip = start + out * reach + Vec3::Y * rise;
        // Split a tier's cross section between opposite limbs or whorls.
        // Keep the leader heavier than the branches, especially in winter.
        let r = girth * (0.079 - t * 0.049) / (whorl as f32).sqrt();
        if near {
            wood_mesh.limb(
                &[
                    (start, r),
                    (elbow, r * 0.71),
                    (wrist, r * 0.39),
                    (tip, (r * 0.26).min(0.012)),
                ],
                6,
                bark,
            );
        } else if !far {
            wood_mesh.limb(
                &[(start, r), (elbow, r * 0.71), (tip, (r * 0.32).min(0.016))],
                4,
                bark,
            );
        } else {
            // Retain the silhouette when winter strips distant leaves.
            wood_mesh.limb(&[(start, r), (tip, 0.)], 3, bark);
        }
        let scale = rng.range(0.88, 1.13) * (0.93 + taper * 0.13);
        let size = match variety {
            2 => vec2(2.36, 1.97),
            3 => vec2(1.49, 2.07),
            _ => vec2(2.24, 2.08),
        } * scale;
        let forks = match detail {
            Detail::Near => 4,
            Detail::Middle => 2,
            Detail::Far => 1,
        };
        for k in 0..forks {
            let mut twig = Rng(hash(rng.0 ^ ((k + 1) * 493)));
            let end = if k == 0 {
                tip
            } else {
                let a = if k == 1 { elbow } else { wrist };
                let sign = if k == 2 { -1. } else { 1. };
                let dy = if variety == 4 && k > 1 {
                    -0.32
                } else {
                    twig.range(0.12, 0.64)
                };
                let b = a
                    + side * sign * size.x * twig.range(0.27, 0.54)
                    + out * (reach * twig.range(0.04, 0.3))
                    + Vec3::Y * dy * size.y;
                wood_mesh.limb(&[(a, r * 0.42), (b, (r * 0.21).min(0.011))], 3, bark);
                b
            };
            if !far {
                // Isolate woody detail from the established spray RNG. Keep
                // the same leader on both sides of the near / middle boundary.
                let origin = if k == 1 { elbow } else { wrist };
                let heading = (end - origin).normalize();
                let mut buds = Rng(hash(twig.0 ^ 0xb832));
                let laterals = if near { 2 } else { usize::from(k == 0) };
                wood_mesh.shoot(end, heading, variety, laterals, &mut buds);
            }
            let tone = tint * (0.81 + t * 0.45) * twig.range(0.79, 1.16);
            let primary = if far { j.is_multiple_of(3) } else { k < 2 };
            spray(
                &mut m, end, out, size, variety, tone, &mut twig, detail, primary,
            );
        }
    }
    let mut parts = m.bake();
    parts.push((Bark, wood_mesh.finish()));
    if variant != 0 {
        stand::fit_crown(&mut parts, variety);
    }
    parts
}

pub fn tuft(m: &mut Canvas, p: Vec3, h: f32, rng: &mut Rng, kind: usize) {
    fronds(m, p, h, rng, kind, Vec3::ONE)
}

fn fronds(m: &mut Canvas, p: Vec3, h: f32, rng: &mut Rng, kind: usize, shade: Vec3) {
    let d = rng.dir();
    let mut local = Rng(hash(rng.0 ^ 3143));
    let col = match kind {
        0 => ink(0x8c9c55).lerp(ink(0xc6a967), local.f().powi(6)),
        1 => ink(0x688545),
        2 => ink(0x74904d),
        _ => ink(0x5a8346),
    } * rng.range(0.81, 1.28)
        * shade;
    let lean = rng.dir() * h * rng.range(0.07, 0.33);
    let bend = if kind == 2 { 0.75 } else { 0.37 };
    // Two off-centre fans open at different pitches from a common root.
    // The last row twists in the wind direction, with softer tips.
    for across in [
        d,
        (d.cross(Vec3::Y) + d * local.range(-0.61, 0.61)).normalize(),
    ] {
        let w = h * if kind == 0 {
            rng.range(1.35, 2.16)
        } else {
            rng.range(0.96, 1.54)
        };
        let face = across.cross(Vec3::Y);
        let base = p - Vec3::Y * 0.027 + face * w * local.range(-0.13, 0.08);
        let top =
            p + lean + Vec3::Y * h * local.range(0.86, 1.21) + face * h * local.range(0.13, bend);
        let twist = face * local.range(-0.32, 0.32) + Vec3::Y * local.range(-0.21, 0.21);
        let v = [
            base - across * w * 0.44,
            base + across * w * 0.44,
            top + (across + twist) * w * 0.53,
            top - (across + twist) * w * 0.53,
        ];
        let normals = v.map(|point| (Vec3::Y * h + (point - p) + face * h * 0.35).normalize());
        let uv = stamp(kind, 2);
        let flip = local.f() < 0.5;
        m.square(
            Herb,
            v,
            normals,
            if flip {
                [uv[1], uv[0], uv[3], uv[2]]
            } else {
                uv
            },
            [col * 0.28, col * 0.39, col * 1.39, col * 1.49],
        );
    }
}

/// Occasional long arching blades break up the repetitive silhouettes of
/// low vegetation. Each blade starts below grade and tapers across a fold.
fn sedge(m: &mut Canvas, p: Vec3, h: f32, rng: &mut Rng, tint: Vec3) {
    let heading = rng.f() * TAU;
    for j in 0..4 {
        let angle = heading + j as f32 * 2.4;
        let (sn, cs) = angle.sin_cos();
        let out = vec3(sn, 0., cs);
        let lateral = Vec3::Y.cross(out);
        let width = lateral * rng.range(0.018, 0.041) * h;
        let root = p - Vec3::Y * 0.026 + out * h * 0.11;
        let knee = p + (out * 0.32 + Vec3::Y * rng.range(0.43, 0.76)) * h;
        let end = knee + (out * rng.range(0.33, 0.62) + Vec3::Y * rng.range(-0.19, 0.29)) * h;
        let normal = (Vec3::Y - out).normalize();
        let col = tint * rng.range(0.68, 1.23);
        m.square(
            Sign,
            [root + width, root - width, knee - width, knee + width],
            [normal; 4],
            stamp(0, 1),
            [col * 0.24, col * 0.32, col, col * 1.06],
        );
        m.tri(Sign, knee + width, knee - width, end, col * 1.32);
    }
}

pub fn understory(m: &mut Canvas, s: Scene) {
    let weather = s.state.weather();
    let day = (weather.month * 30 + weather.date as usize - 1) as f32;
    let strata = s.state.version >= district::STRATA;
    for &i in &s.map.chunks[s.block] {
        let site = s.map.sites[i];
        let cell = s.state.cells[i];
        if site.lot.is_some() && !cell.exposed {
            continue;
        }
        let [x, z] = center(i);
        let lift = if s.state.version >= district::STRATA {
            0.
        } else {
            super::streets::lift(s, x, z)
        };
        let rim = x.abs() >= district::HALF_X || z.abs() >= district::HALF_Z;
        let center = vec3(
            x.clamp(-district::HALF_X + 1.35, district::HALF_X - 1.35),
            site.surface.height() + lift,
            z.clamp(-district::HALF_Z + 1.35, district::HALF_Z - 1.35),
        );
        let mut marsh_cover = 0.;
        if s.state.version >= district::STRATA {
            let p = root(i, site);
            let anchor = p.with_y(super::terrain::datum(s.map, s.state, p.x, p.z, p.y));
            fallen::remnant(m, s, i, anchor);
            let marsh = &s.state.land.bed[i].marsh;
            marsh_cover = marsh.cover();
            if marsh_cover > 0. {
                marsh::patch(m, s, i, center, rim, day);
            }
        } else if cell.cohort.deadwood > 0. {
            fallen::nurse_log(m, s, i, root(i, site) + Vec3::Y * lift);
        }
        if cell.grass < 0.03 && cell.scrub < 0.03 {
            continue;
        }
        let mut rng = Rng(site.key ^ 8_121);
        let garden = site.surface == Surface::Garden;
        let pit = site.surface == Surface::Planter;
        let salt = s.state.land.bed.get(i).map_or(0., |b| b.brine);
        let strength = (cell.grass * 1.14 + cell.scrub * 0.99 + cell.litter * 0.45).min(1.)
            * (1. - marsh_cover);
        let cover = if rim {
            0.83
        } else if pit {
            0.63 + cell.damage * 1.2
        } else {
            1.82
        };
        let depth = site.depth + s.state.remains[i].rooting_gain();
        let tint = ink(0x758345).lerp(ink(0x685638), (cell.litter * 0.93).min(0.88));
        let shade = vec3(1.09, 1.02, 0.84).lerp(vec3(0.78, 0.92, 1.04), cell.wet);
        let dry = vec3(1.16, 0.98, 0.77);
        let grass_tint = shade.lerp(dry, cell.litter * (1. - cell.wet));
        if strength > 0.1 && salt < 0.38 && (!garden || !s.far()) && !rim {
            let sheets = match (strata, s.detail) {
                (true, Detail::Near) => 3,
                (true, Detail::Far) => 1,
                (false, Detail::Near) => 5,
                _ => 2,
            };
            for _ in 0..sheets {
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
        if s.near() && !pit && !rim {
            m.deadwood(center, site.key, cell.litter, cell.wet);
        }
        let count = match (strata, s.near()) {
            (true, true) => 48.,
            (true, false) => 10.,
            (false, true) => 64.,
            _ => 12.,
        };
        let peak = 134. + sample(site.key ^ 1903) * 89.;
        let blossom = (1. - ((day - peak) / 57.).powi(2)).max(0.);
        for n in 0..(count * strength) as usize {
            // Give each tuft its own random stream, so new flowers never
            // move the other plants when a threshold or a LOD changes.
            let mut rng = Rng(hash(site.key ^ 8_121 ^ (n as u64 * 451)));
            let mut p = center + vec3(rng.range(-cover, cover), 0.021, rng.range(-cover, cover));
            if !s.state.land.bed.is_empty() {
                p.y = super::terrain::datum(s.map, s.state, p.x, p.z, site.surface.height()) + 0.02;
            }
            // Patch-scale colour, species and stature. Groups of ferns
            // follow damp litter and nurse logs through cell boundaries.
            let patch = if strata {
                super::headlands::noise(p.xz() * 0.63 + vec2(8.11, 31.7)) - 0.5
            } else {
                0.
            };
            let shrub = rng.f() < cell.scrub * (0.28 + patch * 0.62);
            let kind = if shrub {
                1
            } else if rng.f() < 0.13 + cell.wet * 0.21 + cell.cohort.deadwood * 0.39 - patch * 0.48
            {
                2
            } else {
                0
            };
            let h = if shrub {
                rng.range(0.39, 1.01) * (0.43 + cell.scrub) * depth.min(1.2)
            } else {
                rng.range(0.18, 0.69) * (0.48 + cell.grass) * (0.58 + depth.min(1.) * 0.49)
            };
            let h = if strata {
                let annual = if shrub { 0.17 } else { 0.43 };
                h * (1. - annual * (1. - weather.summer)) * (1. + 0.71 * patch) * (1. - salt * 0.49)
            } else {
                h
            };
            let tone = if kind == 0 { grass_tint } else { shade };
            fronds(
                m,
                p,
                h,
                &mut rng,
                kind,
                tone * (Vec3::ONE + patch * vec3(0.47, 0.14, -0.28)),
            );
            if s.near() && h > 0.24 {
                if !strata || shrub || n.is_multiple_of(3) {
                    m.shade(p + Vec3::Y * 0.022, h * 1.43, h * 1.31, 0.44);
                }
                if kind == 0 && n.is_multiple_of(7) {
                    let mut blades = Rng(hash(rng.0 ^ 9041));
                    sedge(m, p, h, &mut blades, grass_tint * ink(0x859549));
                }
            }
            let bloom = if strata { 0.091 * blossom } else { 0.059 };
            if s.near() && salt < 0.25 && rng.f() < bloom && !shrub {
                let petals = 1.31
                    * rgb(
                        &[0xffc33c, 0xffe668, 0xfef5dd, 0xd3b6df, 0xf4a459],
                        site.key,
                    );
                for _ in 0..2 {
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
                    let r = rng.range(0.023, 0.052);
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
        let anchor = rng.range(-0.45, 0.45) * w;
        // Young runners emerge progressively from the wall foot or cornice.
        // Extending a vine leaves its earlier attachment points in place.
        let growth = (cover - (v as f32 / 7.) * 0.81).max(0.);
        let length = (h * rng.range(0.71, 1.64) * growth).min(h);
        let phase = rng.f() * TAU;
        let frequency = rng.range(0.37, 0.97);
        let reach = rng.range(0.11, 0.26) * w;
        let tint = rgb(&[0x526d35, 0x698842, 0x476932, 0x648150], rng.0);
        let point = |d: f32| {
            let y = if up { d + 0.08 } else { h - d };
            let x = anchor + reach * (phase + d * frequency).sin() + 0.13 * (d * 3.41).cos();
            let z = if y < 3.36 { 0.49 } else { 0.23 };
            vec3(
                x.clamp(-0.48 * w, 0.48 * w),
                y,
                z + 0.06 * (d * 1.91 + phase).sin(),
            )
        };
        let mut p = point(0.);
        let step = if near { 0.48 } else { 0.96 };
        let count = (length / step).ceil() as usize;
        for j in 0..count {
            let d = (step * (j + 1) as f32).min(length);
            let t = d / length;
            let q = point(d);
            let mut rng = Rng(hash(rng.0 ^ (j as u64 * if near { 73 } else { 146 })));
            let size = rng.range(0.69, 1.21) * (0.67 + 0.48 * cover) * (1. - 0.52 * t.powi(3));
            let col = tint * rng.range(0.74, 1.31);
            let out = vec3(1., rng.range(-0.43, 0.43), rng.range(-0.19, 0.19));
            let y = vec3(-out.y, 1., rng.range(-0.27, 0.21));
            let center = p.lerp(q, 0.53);
            let mut sheet = points(
                center,
                out * size,
                y * size * if near { 1.07 } else { 1.46 },
            );
            sheet[0].z += 0.15 * size;
            sheet[2].z += rng.range(0.01, 0.21) * size;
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
                if rng.f() < 0.43 {
                    let side = if j % 2 == 0 { 1. } else { -1. };
                    let mut tip = center;
                    let run = rng.range(0.27, 0.56) * size;
                    let incline = rng.range(-0.075, 0.21);
                    for k in 0..=usize::from(rng.f() < 0.48) {
                        let next = tip + vec3(side * run, incline - k as f32 * 0.34, 0.085);
                        m.tube(Bark, tip, next, 0.012, 0.009, 3, ink(0x5a4b30));
                        let width = size * (0.76 - 0.18 * k as f32);
                        let sheet = points(next, out * width, y * width);
                        m.square(
                            Herb,
                            sheet,
                            sheet.map(|r| (vec3(0.23 * side, 0.45, 0.81) + r - next).normalize()),
                            stamp(3, 2),
                            [col * 0.6, col * 0.73, col * 1.28, col * 1.18],
                        );
                        tip = next;
                    }
                }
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
        for id in 0..PROTOTYPES {
            let variety = id % SPECIES;
            for (detail, budget) in [
                (Detail::Near, 2850),
                (Detail::Middle, 1000),
                (Detail::Far, 150),
            ] {
                let meshes = prototype(id, detail);
                assert_eq!(meshes.len(), 2);
                let leaves = if variety == 2 { Evergreen } else { Leaf };
                let (_, wood) = meshes.iter().find(|(finish, _)| *finish == Bark).unwrap();
                // Interior vertices must be shared through the bends.
                assert!(wood.indices().unwrap().len() > wood.count_vertices() * 2);
                let Some(bevy::mesh::VertexAttributeValues::Float32x3(normals)) =
                    wood.attribute(Mesh::ATTRIBUTE_NORMAL)
                else {
                    panic!("missing bark normals");
                };
                assert!(normals.iter().all(|n| Vec3::from_array(*n).is_normalized()));
                let cards = &meshes
                    .iter()
                    .find(|(finish, _)| *finish == leaves)
                    .unwrap()
                    .1;
                // Count the extra strip of curved sprays too. Keep masked
                // geometry bounded independently of the winter skeleton.
                assert!(cards.count_vertices() <= [864, 288, 64][detail as usize]);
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
