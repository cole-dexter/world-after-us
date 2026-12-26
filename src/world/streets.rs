//! Street cross sections, transit, utility wires, paving damage and street life.
use super::{
    Scene,
    letters::lettering,
    mesh::{Finish::*, *},
};
use bevy::{
    math::{vec2, vec3},
    prelude::*,
};
use district::{CURB_M as C, Surface, block_center, center, hash, index, sample};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

pub const TRAMS: [f32; 2] = [-9.8, 103.];
const SAND: u32 = 0xd4c8ad;
const GREEN: u32 = 0x285454;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fixture {
    Car,
    Tram,
    Bench,
    Shelter,
    Post,
    Bin,
    Hydrant,
    Bike,
    Barrels,
    Sign,
}
#[derive(Clone, Copy)]
pub struct Prop {
    pub what: Fixture,
    pub base: Vec3,
    pub angle: f32,
    pub half: Vec2,
}

pub fn fixtures(block: usize, seed: u64) -> Vec<Prop> {
    use Fixture::*;
    let [bx, bz] = block_center(block);
    let mut list = Vec::new();
    let mut put = |what, x, y, z, angle| {
        let mut half = match what {
            Car => vec2(0.94, 2.2),
            Tram => vec2(1.31, 5.73),
            Bench => vec2(1.09, 0.41),
            Shelter => vec2(2.45, 0.81),
            Post => Vec2::splat(0.16),
            Bin => Vec2::splat(0.36),
            Hydrant => Vec2::splat(0.18),
            Bike => vec2(0.94, 0.19),
            Barrels => vec2(0.74, 0.55),
            Sign => vec2(0.37, 0.28),
        };
        if f32::sin(angle).abs() > 0.7 {
            half = half.yx();
        }
        list.push(Prop {
            what,
            base: vec3(x, y, z),
            angle,
            half,
        });
    };
    for side in [-1., 1.] {
        let x = bx + side * 23.26;
        let key = hash(seed ^ (block as u64 * 7 + if side > 0. { 1 } else { 2 }));
        let az = side * FRAC_PI_2;
        for z in [-17., 17.] {
            put(Post, x, C, bz + z, az);
        }
        if x.abs() > 7. && !key.is_multiple_of(3) {
            let offset = if key % 2 == 0 { 9.8 } else { -9.8 };
            put(
                Car,
                bx + side * 25.55,
                0.,
                bz + offset,
                if side > 0. { PI } else { 0. },
            );
        }
        if key % 5 < 2 || (block == 10 && side < 0.) {
            put(Bench, bx + side * 21.02, C, bz + 3.9, az);
        }
        put(Bin, x, C, bz - 14.92, az);
        put(Hydrant, x, C, bz + 14.3, az);
        if key % 4 == 0 || (block == 9 && side > 0.) {
            put(Bike, bx + side * 23., C, bz + 8., az);
        }
        if key % 4 == 1 {
            put(Barrels, bx + side * 20.87, C, bz - 4.42, az);
        }
        for a in [-1., 1.] {
            put(
                Post,
                bx + a * 8.2,
                C,
                bz + side * 23.44,
                if side > 0. { 0. } else { PI },
            );
        }
        if key % 3 == 0 {
            put(Car, bx + 5.34, 0., bz + side * 25.65, az);
        }
    }
    if bx == 30. {
        for z in TRAMS {
            if (bz - z).abs() < 30. {
                put(Tram, 0., 0., z, 0.);
            }
        }
        if bz == 0. {
            put(Shelter, 7.49, C, -8.6, -FRAC_PI_2);
            put(Car, 4.64, 0., 11.72, 0.04);
        }
    }
    if bx == -30. && bz == 0. {
        put(Sign, -8.4, C, 14.9, 1.03);
        put(Car, -4.68, 0., -17.3, PI - 0.04);
    }
    list
}
pub fn build(m: &mut Canvas, s: Scene) {
    let [bx, bz] = block_center(s.block);
    let key = hash(s.map.seed ^ s.block as u64);
    let ground = s.state.cells[index(bx + 26., bz + 4.)];
    let road = ink(0x646366).lerp(ink(0x554f40), ground.damage * 0.8);
    let concrete = ink(0xbaa993).lerp(ink(0x83715a), ground.damage * 0.8);
    m.ground(Road, vec3(bx, 0., bz), 60., 60., road);
    m.block(
        Stone,
        vec3(bx, C * 0.5, bz),
        vec3(47.99, C, 47.99),
        concrete * 0.73,
    );
    m.ground(Stone, vec3(bx, C + 0.002, bz), 40., 40., ink(0x6c7543));
    for j in 0..4 {
        m.local(
            vec3(bx, 0., bz),
            Quat::from_rotation_y(j as f32 * FRAC_PI_2),
            |m| {
                let along_rail = (j == 1 && bx == -30.) || (j == 3 && bx == 30.);
                let mut rng = Rng(key ^ ((j + 1) * 57));
                let chalk = ink(0xe2dbc2).lerp(road, ground.damage.min(0.96));
                let yellow = ink(0xe9b955).lerp(road, ground.damage.min(0.98));
                // The outer half of each crossing belongs to the adjacent block.
                for i in 0..4 {
                    m.ground(
                        Road,
                        vec3(-21.49, 0.012, 24.96 + i as f32 * 1.28),
                        3.4,
                        0.58,
                        chalk,
                    );
                    m.ground(
                        Road,
                        vec3(21.49, 0.012, 24.96 + i as f32 * 1.28),
                        3.4,
                        0.58,
                        chalk,
                    );
                }
                if !along_rail {
                    for i in -3..=3 {
                        m.ground(
                            Road,
                            vec3(i as f32 * 5.02, 0.013, 29.86),
                            2.85,
                            0.092,
                            yellow,
                        );
                    }
                    m.ground(Road, vec3(0., 0.011, 26.36), 38., 0.087, chalk);
                } else if bx < 0. {
                    let rust = ink(0x60564a).lerp(ink(0x985136), ground.damage);
                    for sign in [-1., 1.] {
                        let z = 30. + sign * 0.79;
                        m.ground(Stone, vec3(0., 0.015, z), 60., 0.29, ink(0x282624));
                        m.block(Metal, vec3(0., 0.019, z), vec3(60., 0.035, 0.132), rust);
                        m.ground(
                            Metal,
                            vec3(0., 0.038, z - 0.021),
                            60.,
                            0.052,
                            ink(0xb4afa2).lerp(rust, ground.damage),
                        );
                    }
                    if !s.far() && ground.damage < 0.84 {
                        for x in [-17., 17.] {
                            m.cable(
                                vec3(x, 5.8, 23.27),
                                vec3(x, 5.8, 36.73),
                                0.51,
                                0.022,
                                ink(0x292e2d),
                            );
                            m.rod(
                                Metal,
                                vec3(x, 5.3, 30.),
                                vec3(x, 5.11, 30.),
                                0.035,
                                ink(0x262b27),
                            );
                        }
                        for (a, b) in [(-30., -17.), (-17., 17.), (17., 30.)] {
                            m.cable(
                                vec3(a, 5.13, 30.),
                                vec3(b, 5.13, 30.),
                                if b - a > 20. { 0.29 } else { 0.09 },
                                0.021,
                                rust,
                            );
                        }
                    }
                }
                m.ground(Road, vec3(0., 0.009, 24.32), 48., 0.49, road * 0.47);
                if !s.far() {
                    for i in 0..24 {
                        let p = -23. + i as f32 * 2.;
                        let height = rng.range(-0.045, 0.096) * ground.damage;
                        let shift = rng.range(-0.11, 0.1) * ground.damage;
                        let tint = concrete * rng.range(0.81, 1.13);
                        m.block(
                            Stone,
                            vec3(p, C * 0.5 + height + 0.012, 23.91 + shift),
                            vec3(1.986, C + 0.013, 0.36),
                            tint,
                        );
                        if s.near() {
                            for n in 0..2 {
                                if (n == 0 && i == 0) || (n == 0 && i == 23) {
                                    continue;
                                }
                                let pt =
                                    vec3(p, C + 0.017 + height * 0.079, 20.94 + 1.87 * n as f32);
                                m.ground(Stone, pt, 1.978, 1.856, tint * rng.range(0.93, 1.08));
                            }
                        }
                    }
                    for x in [-18.8, 18.8] {
                        m.tube(
                            Metal,
                            vec3(x, 0., 27.57),
                            vec3(x, 0.021, 27.57),
                            0.44,
                            0.44,
                            12,
                            ink(0x363738),
                        );
                        for d in -2..=2 {
                            m.ground(
                                Metal,
                                vec3(x, 0.025, 27.57 + d as f32 * 0.118),
                                0.58,
                                0.026,
                                ink(0x6b6359),
                            );
                        }
                    }
                    for x in [-22.68, 22.68] {
                        let p = vec3(x, C, 22.6);
                        traffic(m, p, ground.damage, s.near());
                    }
                }
            },
        );
    }
    for &i in &s.map.chunks[s.block] {
        let site = s.map.sites[i];
        let c = &s.state.cells[i];
        let [x, z] = center(i);
        let p = vec3(x, site.surface.height() + 0.032, z);
        if site.surface == Surface::Planter {
            m.ground(Stone, p, 1.46, 1.46, ink(0x554634));
            if s.near() {
                for a in 0..4 {
                    m.local(p, Quat::from_rotation_y(a as f32 * FRAC_PI_2), |m| {
                        m.block(
                            Metal,
                            vec3(0., 0.022, 0.71),
                            vec3(1.52, 0.067, 0.113),
                            ink(0x363e39),
                        );
                    });
                }
            }
        }
        if s.far() || site.surface == Surface::Roof {
            continue;
        }
        if site.drain {
            let axis = if (x - bx).abs() >= (z - bz).abs() {
                FRAC_PI_2
            } else {
                0.
            };
            m.local(p, Quat::from_rotation_y(axis), |m| {
                m.ground(Metal, Vec3::ZERO, 1.51, 0.69, ink(0x262728));
                for j in -5..=5 {
                    m.ground(
                        Metal,
                        vec3(j as f32 * 0.13, 0.003, 0.),
                        0.057,
                        0.68,
                        ink(0x62605b),
                    );
                }
                if c.clog > 0.16 {
                    m.patch(
                        Stone,
                        Vec3::Y * 0.013,
                        vec2(1., 0.51) * c.clog,
                        9,
                        site.key,
                        ink(0x594936),
                    );
                }
            });
        }
        if (c.damage > 0.047 || site.key % 17 == 1) && !site.surface.soil() {
            let mut rng = Rng(site.key ^ 261);
            let center = p + rng.dir() * rng.range(0., 1.86) - Vec3::Y * 0.008;
            let crack = ink(0x302f2b);
            if c.damage > 0.28 {
                m.patch(
                    Road,
                    center,
                    vec2(rng.range(0.49, 1.27), rng.range(0.34, 1.61)) * c.damage,
                    13,
                    rng.0,
                    crack * 1.3,
                );
            }
            if s.near() {
                for _ in 0..1 + (c.damage * 5.) as usize {
                    let mut a = center;
                    let d = rng.dir();
                    for _ in 0..5 {
                        let dir = (d + rng.dir() * 0.58).normalize();
                        let q = a + dir * rng.range(0.11, 0.49);
                        let width = 0.017 + c.damage * rng.range(0.044, 0.17);
                        m.rect(
                            Stone,
                            (a + q) * 0.5,
                            dir.cross(Vec3::Y) * width,
                            q - a,
                            crack,
                        );
                        a = q;
                    }
                }
            }
        }
    }
    for prop in fixtures(s.block, s.map.seed) {
        let i = index(prop.base.x, prop.base.z);
        let age = s.state.cells[i].damage;
        let key = s.map.sites[i].key;
        if s.far() && !matches!(prop.what, Fixture::Tram | Fixture::Car) {
            continue;
        }
        m.local(prop.base, Quat::from_rotation_y(prop.angle), |m| {
            use Fixture::*;
            match prop.what {
                Tram => tram(m, age, s.near()),
                Car => car(m, age, s.near(), key),
                Post => lamp(m, age, s.near(), key),
                Bench => bench(m, age),
                Shelter => shelter(m, age),
                _ if s.near() => small(m, prop.what, age, key),
                _ => {}
            }
        });
    }
    rubble(m, s);
}

pub fn wet(m: &mut Canvas, s: Scene) {
    for &i in &s.map.chunks[s.block] {
        let site = s.map.sites[i];
        let c = s.state.cells[i];
        if c.pool < 4. || (site.lot.is_some() && !c.exposed) {
            continue;
        }
        let [x, z] = center(i);
        let size = (c.pool * 0.069).min(1.72);
        let p = vec3(x, site.surface.height() + 0.036 + c.pool * 0.00032, z);
        let mut rng = Rng(site.key ^ 70_666);
        let axis = rng.dir();
        let rim = size * 2.52;
        let color = ink(0x516772).lerp(ink(0x49402f), c.litter * 0.44);
        m.square(
            Pond,
            points(p, axis * rim * 1.35, Vec3::Y.cross(axis) * rim),
            [Vec3::Y; 4],
            stamp(0, 1),
            [color * 0.6, color * 0.88, color, color * 1.13],
        );
    }
}

fn rubble(m: &mut Canvas, s: Scene) {
    for f in &s.state.failures {
        let lot = &s.map.lots[f.lot];
        if lot.block != s.block {
            continue;
        }
        for (i, r) in f.rubble.iter().enumerate() {
            if (s.far() && r.radius < 0.48) || (!s.near() && r.radius < 0.26) {
                continue;
            }
            let mut p = Vec3::from_array(r.p);
            let height = s.state.buildings[f.lot][f.bay].levels as f32 * district::FLOOR_M;
            // Pieces initially resting on a floor follow subsequent loss of that floor.
            p.y = p.y.min(height + C + r.radius * 0.6);
            let size = r.radius;
            let col = rgb(
                &[0x958777, 0x857461, 0x574f43, 0xb8977c, 0x8a5542],
                i as u64,
            );
            let rot = Quat::from_rotation_y(r.tilt * PI) * Quat::from_rotation_z(r.tilt * 0.68);
            m.local(p, rot, |m| {
                m.block(
                    if i % 4 == 0 { Brick } else { Stone },
                    Vec3::ZERO,
                    vec3(2.16, 1.13, 1.64) * size,
                    col,
                );
                if s.near() && size > 0.39 {
                    m.rod(
                        Metal,
                        Vec3::X * size,
                        vec3(1.78, 0.27, 0.27) * size,
                        0.027,
                        ink(0x814c33),
                    );
                }
            });
        }
    }
}

fn lamp(m: &mut Canvas, age: f32, near: bool, key: u64) {
    let c = ink(0x384443).lerp(ink(0x814832), age);
    let tilt = if age > 0.62 {
        age.powi(3) * sample(key) * 0.74
    } else {
        0.
    };
    m.local(Vec3::ZERO, Quat::from_rotation_x(tilt), |m| {
        m.tube(Metal, Vec3::ZERO, Vec3::Y * 0.71, 0.184, 0.132, 9, c);
        m.tube(Metal, Vec3::Y * 0.71, Vec3::Y * 6.51, 0.093, 0.062, 7, c);
        m.rod(Metal, vec3(0., 5.93, 0.), vec3(0., 6.9, 1.15), 0.056, c);
        m.rod(Metal, vec3(0., 6.9, 1.15), vec3(0., 6.9, 2.04), 0.056, c);
        m.rod(Metal, vec3(0., 6.9, 2.04), vec3(0., 6.63, 2.04), 0.067, c);
        m.tube(
            Metal,
            vec3(0., 6.51, 2.04),
            vec3(0., 6.7, 2.04),
            0.39,
            0.16,
            10,
            c,
        );
        if age < 0.68 {
            m.tube(
                Glass,
                vec3(0., 6.4, 2.04),
                vec3(0., 6.52, 2.04),
                0.22,
                0.3,
                10,
                ink(0xe0cfac),
            );
        }
        if near {
            for y in [0.59, 3.7, 4.4, 5.92, 6.51] {
                m.tube(
                    Metal,
                    Vec3::Y * y,
                    Vec3::Y * (y + 0.088),
                    0.122,
                    0.113,
                    8,
                    c * 1.2,
                );
            }
            if key.is_multiple_of(3) && age < 0.45 {
                m.rod(Metal, vec3(0., 4.43, 0.), vec3(0., 4.43, 0.93), 0.032, c);
                for sign in [-1., 1.] {
                    m.facing(vec3(0.017 * sign, 3.64, 0.54), Vec3::X * sign, |m| {
                        m.front(Stone, Vec3::ZERO, 0.78, 1.52, ink(0xa95539));
                        lettering(m, vec3(0., 0.21, 0.013), "B", 0.58, ink(0xeed8a3));
                        lettering(m, vec3(0., -0.36, 0.013), "QUAY", 0.16, ink(0xeed8a3));
                    });
                }
            }
        }
    });
}
fn traffic(m: &mut Canvas, p: Vec3, age: f32, near: bool) {
    let dark = ink(0x303633).lerp(ink(0x824931), age);
    m.local(p, Quat::from_rotation_z(age.powi(4) * 0.31), |m| {
        m.tube(Metal, Vec3::ZERO, Vec3::Y * 3.89, 0.084, 0.063, 7, dark);
        m.block(
            Metal,
            vec3(0., 3.15, 0.081),
            vec3(0.435, 1.24, 0.24),
            ink(0xbf8238).lerp(dark, age * 0.55),
        );
        m.front(Metal, vec3(0., 3.15, 0.21), 0.371, 1.14, dark);
        for (j, c) in [0x7f3024, 0x986c31, 0x27604a].into_iter().enumerate() {
            let a = vec3(0., 3.52 - j as f32 * 0.374, 0.22);
            m.tube(Glass, a, a + Vec3::Z * 0.08, 0.138, 0.139, 9, ink(c) * 0.64);
            if near {
                m.ledge(
                    Metal,
                    a + vec3(0., 0.145, 0.051),
                    vec3(0.31, 0.04, 0.21),
                    dark,
                );
            }
        }
        if near {
            m.block(
                Metal,
                vec3(0., 4.06, 0.),
                vec3(1.79, 0.36, 0.088),
                ink(GREEN),
            );
            lettering(m, vec3(0., 4.06, 0.056), "TIDEWAY", 0.194, ink(SAND));
        }
    });
}

fn bench(m: &mut Canvas, age: f32) {
    let iron = ink(0x303d39).lerp(ink(0x824529), age);
    let oak = ink(0xa77646).lerp(ink(0x51483b), age);
    for side in [-1., 1.] {
        let x = side * 0.81;
        for z in [-0.235, 0.235] {
            m.rod(Metal, vec3(x, 0., z), vec3(x, 0.43, z * 0.62), 0.045, iron);
        }
        m.rod(
            Metal,
            vec3(x, 0.43, -0.31),
            vec3(x, 0.43, 0.33),
            0.038,
            iron,
        );
        m.rod(
            Metal,
            vec3(x, 0.43, -0.21),
            vec3(x, 1.06, -0.37),
            0.041,
            iron,
        );
    }
    for j in 0..4 {
        if j == 2 && age > 0.55 {
            continue;
        }
        m.block(
            Stone,
            vec3(0., 0.49, -0.19 + j as f32 * 0.151),
            vec3(2.15, 0.061, 0.13),
            oak,
        );
        if j > 0 {
            m.block(
                Stone,
                vec3(0., 0.59 + j as f32 * 0.139, -0.2 - j as f32 * 0.039),
                vec3(2.15, 0.12, 0.071),
                oak,
            );
        }
    }
    m.shade(Vec3::Y * 0.036, 3.45, 1.43, 0.6);
}

fn shelter(m: &mut Canvas, age: f32) {
    let metal = ink(GREEN).lerp(ink(0x8c593a), age);
    for x in [-2.33, 2.33] {
        m.block(Metal, vec3(x, 1.34, -0.55), vec3(0.123, 2.68, 0.13), metal);
        m.block(Metal, vec3(x, 1.34, 0.61), vec3(0.111, 2.68, 0.111), metal);
        if age < 0.38 {
            m.rect(
                Pane,
                vec3(x, 1.33, 0.),
                Vec3::Z * 1.21,
                Vec3::Y * 2.39,
                ink(0x7c9897),
            );
        }
    }
    m.block(Metal, vec3(0., 2.64, 0.), vec3(5.06, 0.19, 1.84), metal);
    m.block(
        Stone,
        vec3(0., 2.44, 0.77),
        vec3(4.78, 0.31, 0.12),
        ink(0xe2d8b8),
    );
    lettering(m, vec3(0., 2.44, 0.847), "07   TIDEWAY", 0.19, ink(GREEN));
    if age < 0.68 {
        m.front(Pane, vec3(0., 1.31, -0.56), 4.7, 2.45, ink(0x699399));
    }
    m.local(vec3(-0.68, 0., -0.18), Quat::IDENTITY, |m| bench(m, age));
    m.block(Stone, vec3(1.4, 1.38, -0.51), vec3(1.25, 1.8, 0.09), metal);
    m.front(Stone, vec3(1.4, 1.38, -0.45), 1.14, 1.69, ink(SAND));
    lettering(m, vec3(1.4, 1.94, -0.425), "ROUTE", 0.17, metal);
    for i in 0..7 {
        let y = 1.64 - i as f32 * 0.15;
        m.front(Stone, vec3(1.52, y, -0.42), 0.55, 0.026, metal);
        m.front(Stone, vec3(1., y, -0.42), 0.12, 0.082, ink(0x933b25));
    }
    m.front(Stone, vec3(1., 1.19, -0.423), 0.027, 0.92, ink(0x933b25));
}

fn small(m: &mut Canvas, ty: Fixture, age: f32, key: u64) {
    let steel = ink(0x383d37).lerp(ink(0x8c482b), age);
    let red = ink(0xa73b22).lerp(steel, age * 0.65);
    let tan = ink(SAND);
    match ty {
        Fixture::Hydrant => {
            m.tube(Metal, Vec3::Y * 0.02, Vec3::Y * 0.76, 0.172, 0.13, 10, red);
            for h in [0.12, 0.67] {
                m.tube(
                    Metal,
                    Vec3::Y * h,
                    Vec3::Y * (h + 0.05),
                    0.19,
                    0.19,
                    10,
                    red,
                );
            }
            m.tube(Metal, Vec3::Y * 0.73, Vec3::Y * 0.83, 0.16, 0.06, 10, red);
            m.tube(
                Metal,
                vec3(-0.235, 0.52, 0.),
                vec3(0.235, 0.52, 0.),
                0.104,
                0.104,
                8,
                steel,
            );
        }
        Fixture::Bin => {
            m.tube(Metal, Vec3::ZERO, Vec3::Y * 0.92, 0.26, 0.34, 12, steel);
            m.tube(
                Metal,
                Vec3::Y * 0.85,
                Vec3::Y * 0.92,
                0.369,
                0.369,
                12,
                steel * 1.32,
            );
            m.tube(
                Stone,
                Vec3::Y * 0.92,
                Vec3::Y * 0.931,
                0.27,
                0.27,
                12,
                ink(0x181d1c),
            );
            for j in 0..10 {
                let (sin, cos) = (TAU * j as f32 / 10.).sin_cos();
                let d = vec3(sin, 0., cos);
                m.rod(
                    Metal,
                    d * 0.27,
                    d * 0.34 + Vec3::Y * 0.86,
                    0.018,
                    steel * 1.52,
                );
            }
        }
        Fixture::Bike => {
            m.local(Vec3::ZERO, Quat::from_rotation_x(-0.19 - age * 0.84), |m| {
                let rear = vec3(-0.53, 0.36, 0.);
                let front = vec3(0.53, 0.36, 0.);
                let seat = vec3(-0.21, 0.93, 0.);
                let neck = vec3(0.37, 0.87, 0.);
                let gear = vec3(-0.03, 0.31, 0.);
                for center in [rear, front] {
                    let mut last = center + Vec3::X * 0.34;
                    for j in 1..=18 {
                        let (sn, cs) = (j as f32 * TAU / 18.).sin_cos();
                        let p = center + vec3(cs, sn, 0.) * 0.34;
                        m.tube(Stone, last, p, 0.028, 0.028, 4, ink(0x262626));
                        if j % 2 == 0 {
                            m.tube(Metal, center, p, 0.007, 0.007, 3, steel * 1.8);
                        }
                        last = p;
                    }
                }
                for (p, q) in [
                    (rear, seat),
                    (rear, gear),
                    (gear, seat),
                    (gear, neck),
                    (neck, front),
                    (seat, neck),
                ] {
                    m.rod(Metal, p, q, 0.023, red);
                }
                m.block(Stone, seat, vec3(0.23, 0.072, 0.16), ink(0x342822));
                m.rod(Metal, neck, vec3(0.31, 1.08, 0.), 0.025, steel);
                m.rod(
                    Metal,
                    vec3(0.31, 1.08, -0.26),
                    vec3(0.31, 1.08, 0.26),
                    0.024,
                    steel,
                );
            });
        }
        Fixture::Barrels => {
            for i in 0..2 {
                let p = Vec3::X * (i as f32 - 0.5) * 0.69;
                let paint = rgb(&[0x426369, 0x9d693e], key + i).lerp(steel, age);
                m.tube(Metal, p, p + Vec3::Y * 0.97, 0.317, 0.317, 13, paint);
                for h in [0.14, 0.69, 0.93] {
                    m.tube(
                        Metal,
                        p + Vec3::Y * h,
                        p + Vec3::Y * (h + 0.056),
                        0.342,
                        0.342,
                        13,
                        steel,
                    );
                }
            }
        }
        Fixture::Sign => {
            let wood = ink(0x8f5831);
            for d in [-1., 1.] {
                m.local(
                    vec3(0., 0.584, d * 0.14),
                    Quat::from_rotation_x(-0.246 * d),
                    |m| {
                        m.block(Stone, Vec3::ZERO, vec3(0.78, 1.13, 0.06), wood);
                        m.front(Stone, Vec3::Z * 0.037, 0.66, 0.97, ink(0x2b3836));
                        for (y, text, h) in [
                            (0.26, "FRESH", 0.107),
                            (0.02, "RYE", 0.157),
                            (-0.27, "- 7 -", 0.09),
                        ] {
                            lettering(m, vec3(0., y, 0.052), text, h, tan);
                        }
                    },
                );
            }
        }
        _ => {}
    }
    m.shade(Vec3::Y * 0.041, 1.37, 1.13, 0.72);
}

fn tram(m: &mut Canvas, age: f32, near: bool) {
    let rust = ink(0x94492c);
    let enamel = ink(0x237878).lerp(rust, age * 0.71);
    let cream = ink(0xf2dbac).lerp(ink(0x907156), age * 0.73);
    let trim = ink(0xc38646).lerp(rust, age);
    let dark = ink(0x283636).lerp(ink(0x583829), age);
    let glass = ink(0x476766).lerp(ink(0x222d2b), age);
    m.shade(Vec3::Y * 0.046, 4.7, 16., 0.94);
    m.block(Metal, vec3(0., 0.49, 0.), vec3(2.08, 0.64, 10.85), dark);
    for z in [-3.91, -3., 3., 3.91] {
        m.tube(
            Metal,
            vec3(-0.99, 0.38, z),
            vec3(0.99, 0.38, z),
            0.35,
            0.35,
            14,
            dark,
        );
    }
    // Curved corners, kick panels, broad enamel band and painted roof.
    for (y, h, w, d, c) in [
        (0.7, 0.34, 2.59, 11.4, enamel),
        (1.18, 0.67, 2.64, 11.47, enamel),
        (1.53, 0.095, 2.67, 11.51, trim),
        (1.64, 0.15, 2.65, 11.48, cream),
        (2.27, 1.19, 2.48, 11.23, dark),
        (3., 0.37, 2.64, 11.47, cream),
        (3.22, 0.14, 2.75, 11.6, dark),
        (3.35, 0.18, 2.55, 11.42, ink(0x767671)),
        (3.49, 0.12, 2.11, 10.91, ink(0x666259)),
    ] {
        let r = 0.29;
        let x = w * 0.5;
        let z = d * 0.5;
        let outline = [
            vec3(x - r, y, z),
            vec3(x, y, z - r),
            vec3(x, y, -z + r),
            vec3(x - r, y, -z),
            vec3(-x + r, y, -z),
            vec3(-x, y, -z + r),
            vec3(-x, y, z - r),
            vec3(-x + r, y, z),
        ];
        for j in 0..8 {
            let a = outline[j];
            let b = outline[(j + 1) % 8];
            m.rect(Metal, (a + b) * 0.5, b - a, Vec3::Y * h, c);
            m.tri(
                Metal,
                Vec3::Y * (y + h * 0.5),
                a + Vec3::Y * h * 0.5,
                b + Vec3::Y * h * 0.5,
                c,
            );
        }
    }
    for d in [-1., 1.] {
        m.facing(Vec3::Z * 5.757 * d, Vec3::Z * d, |m| {
            m.block(Metal, vec3(0., 0.59, 0.03), vec3(2.23, 0.158, 0.29), dark);
            m.front(Stone, vec3(0., 2.99, 0.012), 1.84, 0.36, ink(0x292d2b));
            lettering(m, vec3(0., 2.99, 0.024), "07 QUAY", 0.213, ink(0xffcf7d));
            for col in [-1., 0., 1.] {
                let x = col * 0.68;
                m.ledge(Metal, vec3(x, 2.28, -0.062), vec3(0.68, 1.21, 0.098), cream);
                m.gradient(
                    Glass,
                    points(vec3(x, 2.28, 0.002), Vec3::X * 0.582, Vec3::Y * 1.05),
                    [glass * 0.48, glass * 0.5, glass * 1.31, glass * 1.76],
                );
                if near {
                    m.front(Metal, vec3(x, 2.56, 0.021), 0.59, 0.049, dark);
                    m.rod(
                        Metal,
                        vec3(x, 1.75, 0.016),
                        vec3(x - 0.22, 2.11, 0.02),
                        0.014,
                        dark,
                    );
                }
            }
            for dx in [-0.87, 0.87] {
                let a = vec3(dx, 1., -0.04);
                m.tube(Metal, a, a + Vec3::Z * 0.18, 0.19, 0.15, 12, dark);
                m.tube(
                    Glass,
                    a + Vec3::Z * 0.18,
                    a + Vec3::Z * 0.2,
                    0.119,
                    0.115,
                    12,
                    cream,
                );
            }
            lettering(m, vec3(0., 1.1, 0.03), "216", 0.21, cream);
            m.ledge(Metal, vec3(0., 0.4, 0.21), vec3(0.44, 0.16, 0.44), dark);
        });
        m.facing(Vec3::X * d * 1.335, Vec3::X * d, |m| {
            for j in -4..=4 {
                let x = j as f32 * 1.17;
                if j == 3 || j == -4 {
                    m.ledge(Metal, vec3(x, 1.71, 0.), vec3(1.09, 2.22, 0.111), dark);
                    for dx in [-0.247, 0.247] {
                        m.front(Glass, vec3(x + dx, 2.11, 0.063), 0.412, 1.12, glass);
                        m.front(Metal, vec3(x + dx, 1.09, 0.063), 0.41, 0.79, enamel);
                    }
                    m.block(Metal, vec3(x, 0.48, 0.092), vec3(1.04, 0.109, 0.23), dark);
                } else {
                    m.front(Stone, vec3(x, 2.25, -0.057), 1.18, 1.23, cream);
                    m.gradient(
                        Glass,
                        points(vec3(x, 2.25, -0.04), Vec3::X * 1.041, Vec3::Y * 1.01),
                        [glass * 0.5, glass * 0.6, glass * 1.46, glass * 1.67],
                    );
                    m.front(Metal, vec3(x, 2.56, -0.03), 1.05, 0.04, dark);
                    if near {
                        for n in [-0.5, 0., 0.5] {
                            m.front(Metal, vec3(x + n, 1.39, 0.016), 0.036, 0.036, trim);
                        }
                    }
                }
            }
            lettering(m, vec3(-0.4, 1.1, 0.019), "BELLWATER", 0.3, cream);
        });
    }
    m.block(Metal, vec3(0., 3.61, 0.62), vec3(1.51, 0.27, 3.61), dark);
    if age < 0.78 {
        for d in [-0.43, 0.43] {
            let p = vec3(d, 3.69, 0.4);
            for v in [-1., 1.] {
                let mid = p + vec3(0., 0.58, 0.79 * v);
                m.rod(Metal, p, mid, 0.048, dark);
                m.rod(Metal, mid, vec3(d, 4.89, 0.4), 0.047, dark);
            }
        }
        m.rod(
            Metal,
            vec3(-0.89, 4.89, 0.4),
            vec3(0.89, 4.89, 0.4),
            0.037,
            dark,
        );
    }
    if near && age > 0.17 {
        let mut rng = Rng(318);
        for _ in 0..(age * 130.) as usize {
            let a = vec3(rng.range(-0.98, 0.98), rng.range(0.76, 1.51), 5.767);
            m.front(
                Stone,
                a,
                rng.range(0.02, 0.094),
                rng.range(0.03, 0.35),
                rust * rng.range(0.5, 1.1),
            );
        }
    }
}

fn car(m: &mut Canvas, age: f32, near: bool, key: u64) {
    let color = rgb(
        &[0x9a4333, 0x355965, 0xd9c9a2, 0xaa8151, 0x527666, 0x4f5f69],
        key,
    );
    let dark = ink(0x252b2a);
    let chrome = ink(0xb1af9d).lerp(ink(0x71432e), age);
    let paint = color.lerp(ink(0x83472b), age * 0.73);
    let glass = ink(0x405660).lerp(ink(0x292e2c), age);
    m.shade(Vec3::Y * 0.047, 3.69, 6.47, 0.98);
    m.local(-Vec3::Y * age * 0.125, Quat::IDENTITY, |m| {
        m.block(
            Metal,
            vec3(0., 0.46, 0.),
            vec3(1.79, 0.31, 4.16),
            paint * 0.77,
        );
        for side in [-1., 1.] {
            for z in [-1.29, 1.32] {
                let axle = vec3(0.74 * side, 0.342, z);
                let out = Vec3::X * side;
                m.tube(
                    Stone,
                    axle - out * 0.16,
                    axle + out * 0.197,
                    0.342,
                    0.342,
                    14,
                    dark,
                );
                m.tube(
                    Metal,
                    axle + out * 0.19,
                    axle + out * 0.214,
                    0.178,
                    0.161,
                    12,
                    chrome * 0.72,
                );
                if near {
                    m.tube(
                        Metal,
                        axle + out * 0.215,
                        axle + out * 0.23,
                        0.068,
                        0.064,
                        8,
                        dark,
                    );
                }
            }
            m.facing(Vec3::Z * 2.08 * side, Vec3::Z * side, |m| {
                m.block(Metal, vec3(0., 0.471, 0.), vec3(1.86, 0.137, 0.19), chrome);
                m.ledge(Metal, vec3(0., 0.705, 0.), vec3(1.73, 0.32, 0.09), paint);
                m.front(Metal, vec3(0., 0.694, 0.057), 0.826, 0.206, dark);
                for dx in [-0.637, 0.637] {
                    m.front(
                        Glass,
                        vec3(dx, 0.71, 0.061),
                        0.367,
                        0.157,
                        ink(if side > 0. { 0xe2d6b0 } else { 0x9e3126 }),
                    );
                }
                if near {
                    m.front(Sign, vec3(0., 0.52, 0.107), 0.434, 0.17, ink(0xf1d6a3));
                    lettering(m, vec3(0., 0.524, 0.112), "027", 0.097, dark);
                }
            });
        }
        let silhouette = [
            (-2.106, 0.82),
            (-1.932, 0.944),
            (-1.593, 0.972),
            (-0.994, 1.51),
            (0.524, 1.502),
            (1.19, 0.974),
            (1.97, 0.894),
            (2.106, 0.83),
        ];
        for (i, ab) in silhouette.windows(2).enumerate() {
            let (z0, y0) = ab[0];
            let (z1, y1) = ab[1];
            let a = vec3(0.912 - (y0 - 0.8) * 0.25, y0, z0);
            let b = vec3(0.912 - (y1 - 0.8) * 0.25, y1, z1);
            let mirror = vec3(-1., 1., 1.);
            let wind = i == 2 || i == 4;
            m.quad(
                if wind { Glass } else { Metal },
                [a * mirror, b * mirror, b, a],
                if wind { glass } else { paint },
            );
            for d in [-1., 1.] {
                let v = vec3(d, 1., 1.);
                let p = vec3(d * 0.894, 0.573, z0);
                let q = vec3(d * 0.894, 0.573, z1);
                let mut pts = [q, p, a * v, b * v];
                if d < 0. {
                    pts.reverse();
                }
                m.quad(Metal, pts, paint);
                if wind {
                    m.rod(Metal, a * v, b * v, 0.046, paint);
                }
            }
        }
        for side in [-1., 1.] {
            let v = vec3(side, 1., 1.);
            let mut pts = [
                vec3(0.884, 1., 0.998),
                vec3(0.884, 1., -1.38),
                vec3(0.781, 1.435, -0.92),
                vec3(0.781, 1.425, 0.476),
            ];
            if side < 0. {
                pts.reverse();
            }
            m.quad(Glass, pts.map(|p| p * v), glass);
            m.rod(
                Metal,
                vec3(0.891, 1., -0.31) * v,
                vec3(0.787, 1.451, -0.31) * v,
                0.045,
                paint,
            );
            if near {
                m.block(
                    Metal,
                    vec3(0.927, 1.023, 0.811) * v,
                    vec3(0.223, 0.137, 0.12),
                    paint,
                );
                m.block(
                    Metal,
                    vec3(0.903, 0.83, -0.112) * v,
                    vec3(0.06, 0.047, 0.183),
                    chrome,
                );
                m.rod(
                    Metal,
                    vec3(0.912, 0.968, -1.471) * v,
                    vec3(0.912, 0.968, 1.064) * v,
                    0.019,
                    chrome,
                );
            }
        }
    });
}
