//! Optical finishes from the live palette. All integration happens in linear
//! light. Texture footprints grow with distance, lens angle and path scatter.
use super::{Frozen, geometry::Surface};
use crate::{
    light,
    world::{
        FINISHES,
        Finish::{self, *},
        surfaces,
    },
};
use bevy::prelude::*;

struct Map {
    side: usize,
    pixels: Vec<u8>,
    clamp: bool,
    stride: usize,
}

impl Map {
    fn new(im: Image, clamp: bool, stride: usize) -> Self {
        let side = im.width() as usize;
        assert!(side.is_power_of_two() && im.width() == im.height());
        let pixels = im.data.unwrap();
        assert_eq!(pixels.len(), (4 * side * side - 1) / 3 * stride);
        Self {
            side,
            pixels,
            clamp,
            stride,
        }
    }
    #[inline]
    fn reads(&self, uv: Vec2, footprint: f32) -> ([usize; 4], Vec2) {
        // Mip chain is contiguous: sum(S^2 + (S/2)^2 + ... ).
        let px = footprint * self.side as f32;
        let order = (px.to_bits() >> 23)
            .saturating_sub(127)
            .min(self.side.trailing_zeros());
        let s = self.side >> order;
        let base = 4 * (self.side * self.side - s * s) / 3;
        let p = uv * s as f32 - Vec2::splat(0.5);
        let delta = p - p.floor();
        let xy = p.floor().as_ivec2();
        let coord = |v: i32| {
            if self.clamp {
                v.clamp(0, s as i32 - 1) as usize
            } else {
                (v as usize) & (s - 1)
            }
        };
        let x = coord(xy.x);
        let y = coord(xy.y) * s;
        let a = coord(xy.x + 1);
        let b = coord(xy.y + 1) * s;
        (
            [x + y, a + y, x + b, a + b].map(|v| (v + base) * self.stride),
            delta,
        )
    }
    #[inline]
    fn channel(&self, p: Vec2, footprint: f32, channel: usize) -> f32 {
        let (ids, f) = self.reads(p, footprint);
        let [a, b, c, d] = ids.map(|j| self.pixels[j + channel] as f32);
        let x = a + (b - a) * f.x;
        let y = c + (d - c) * f.x;
        (x + (y - x) * f.y) * (1. / 255.)
    }
    #[inline]
    fn rgb(&self, p: Vec2, footprint: f32) -> Vec3 {
        let (ids, f) = self.reads(p, footprint);
        let [a, b, c, d] = ids.map(|j| {
            let t = &self.pixels[j..j + 3];
            Vec3::new(t[0] as f32, t[1] as f32, t[2] as f32)
        });
        a.lerp(b, f.x).lerp(c.lerp(d, f.x), f.y) * (1. / 255.)
    }
}

#[derive(Default)]
struct Coat {
    diffuse: Option<Map>,
    relief: Option<Map>,
    rough: Option<Map>,
    depth: Option<Map>,
    depth_scale: f32,
    perceptual: f32,
    metal: f32,
    f0: f32,
    cut: f32,
}
impl Coat {
    fn new(kind: Finish) -> Self {
        if kind == Shade {
            return Self::default();
        }
        let mut images = Assets::default();
        let mat = surfaces::coating(kind, &mut images, None);
        let mut take = |handle: Option<Handle<Image>>, clamp, stride| {
            handle.map(|h| Map::new(images.remove(h.id()).unwrap(), clamp, stride))
        };
        let cut = match mat.alpha_mode {
            AlphaMode::Mask(x) => x,
            _ if kind == Pond => 0.31,
            _ => 0.,
        };
        Self {
            diffuse: take(
                mat.base_color_texture,
                matches!(kind, Leaf | Evergreen | Herb | Pond | Snow),
                4,
            ),
            relief: take(mat.normal_map_texture, false, 4),
            rough: take(mat.metallic_roughness_texture, false, 4),
            depth: take(mat.depth_map, false, 1),
            depth_scale: mat.parallax_depth_scale,
            perceptual: mat.perceptual_roughness,
            metal: mat.metallic,
            f0: 0.16 * mat.reflectance * mat.reflectance,
            cut,
        }
    }

    // A short parallax walk on nearby plaster and brick. Never move the
    // geometry or allow parallax to change the coverage of a silhouette.
    fn displaced(&self, uv: Vec2, footprint: f32, view: Vec3) -> Vec2 {
        let Some(depth) = &self.depth else {
            return uv;
        };
        if footprint > 0.007 {
            return uv;
        }
        let weight = (1. - footprint / 0.007).clamp(0., 1.);
        let shift = -view.truncate() * self.depth_scale * weight / view.z.max(0.28);
        let steps = 4 + (8. * (1. - view.z).max(0.)) as usize;
        let mut delta = depth.channel(uv, footprint, 0);
        for i in 1..=steps {
            let t = i as f32 / steps as f32;
            let diff = depth.channel(uv + shift * t, footprint, 0) - t;
            if diff <= 0. {
                let a = delta / (delta - diff).max(1e-5);
                return uv + shift * ((i - 1) as f32 + a) / steps as f32;
            }
            delta = diff;
        }
        uv + shift
    }
}

pub(super) struct Library {
    sheets: [Coat; FINISHES.len()],
    release: [f32; 5],
    canopy: [Vec3; 5],
    grass: Vec3,
    film: f32,
    rain: f32,
    time: f32,
    temperature: f32,
    pub deep: Vec3,
    tide: Vec4,
    berths: [Vec4; 4],
    waves: [Vec4; crate::swell::COUNT],
    moisture: Vec<Water>,
}

#[derive(Default, Clone, Copy)]
struct Water {
    wet: f32,
    pool: f32,
    cellar: f32,
    branches: f32,
    snow: f32,
    height: f32,
}

#[derive(Clone, Copy)]
pub(super) struct Response {
    pub albedo: Vec3,
    pub normal: Vec3,
    pub rough: f32,
    pub metal: f32,
    pub f0: f32,
    pub scatter: f32,
    /// Thin surfaces with a second interface (glass or shallow water).
    pub through: Vec3,
    pub coat: f32,
}

impl Library {
    #[cfg(test)]
    pub(super) fn empty() -> Self {
        Self {
            sheets: std::array::from_fn(|_| Coat::default()),
            release: [0.; 5],
            canopy: [Vec3::ONE; 5],
            grass: Vec3::ONE,
            film: 0.,
            rain: 0.,
            time: 0.,
            temperature: 0.,
            deep: Vec3::ZERO,
            tide: Vec4::ZERO,
            berths: [Vec4::ZERO; 4],
            waves: [Vec4::ZERO; crate::swell::COUNT],
            moisture: Vec::new(),
        }
    }
    pub fn load(still: &Frozen) -> Self {
        let t = still.exposure;
        let air = t.air;
        let moisture = still
            .water
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let [x, z] = district::center(i);
                let cellar = still.map.sites[i].lot.map_or(0., |id| {
                    let lot = &still.map.lots[id];
                    still.water[lot.roof[lot.bay(x, z)]].cycle.basement_mm
                });
                Water {
                    pool: (c.pool * 0.05).min(1.),
                    wet: c.wet,
                    cellar: (cellar * 0.03137).min(1.),
                    height: still.snapshot.land.elevation(x, z),
                    branches: (c.cycle.canopy_mm * 1.196).min(1.),
                    snow: (c.cycle.branch_snow_mm * 0.706).min(1.),
                }
            })
            .collect();
        Self {
            sheets: FINISHES.map(Coat::new),
            release: t.canopy.map(|s| {
                if s.leaves <= 0. {
                    2.
                } else {
                    1. - 0.53 * s.leaves
                }
            }),
            canopy: std::array::from_fn(|i| light::crown_tint(i, t.canopy[i])),
            grass: Vec3::new(0.74, 0.87, 0.70)
                .lerp(Vec3::ONE, air.summer)
                .lerp(
                    Vec3::new(1.8, 0.54, 0.23),
                    t.canopy[1].colour.max(t.canopy[1].fall),
                ),
            film: t.pavement,
            rain: (air.rain_mm_h * 0.58).min(1.) * (1. - air.solid_fraction),
            time: (still.when % 10_800) as f32,
            temperature: air.temp_c,
            deep: Vec3::new(0.013, 0.035, 0.036)
                * (0.035 + air.daylight * (1.18 - 0.66 * air.cloud)),
            tide: crate::swell::aeration(still.snapshot.climate, still.when, air.wind_ms),
            berths: crate::swell::decks(&still.snapshot),
            waves: crate::swell::train(
                still.snapshot.climate,
                still.when,
                air.wind_ms,
                (still.when % 10800) as f32,
            ),
            moisture,
        }
    }

    #[inline]
    pub fn masked(&self, kind: Finish) -> bool {
        self.sheets[kind as usize].cut > 0.
    }

    #[inline]
    pub fn present(&self, kind: Finish, species: usize, uv: Vec2) -> bool {
        let record = &self.sheets[kind as usize];
        let cut = match kind {
            Evergreen => self.release[2],
            Leaf => self.release[species],
            _ => record.cut,
        };
        cut <= 1. && record.diffuse.as_ref().unwrap().channel(uv, 0., 3) >= cut
    }

    /// Interpolate a continuous wetness field on exposed soil. In
    /// particular, do not treat the edge of a catchment as a step in
    /// roughness. Basement moisture must stay on its own building.
    fn saturation(&self, p: Vec2) -> f32 {
        use district::{CELL_M, H, HALF_X, HALF_Z, W};
        let g = ((p + Vec2::new(HALF_X, HALF_Z)) / CELL_M)
            .clamp(Vec2::ZERO, Vec2::new((W - 1) as f32, (H - 1) as f32));
        let i = (g.x as usize).min(W - 2);
        let j = (g.y as usize).min(H - 2);
        let t = g.x - i as f32;
        let u = g.y - j as f32;
        let site = |k: usize| {
            let c = &self.moisture[k];
            (c.pool * 0.67 + 0.56 * c.wet).min(1.)
        };
        let row = |k| site(k) * (1. - t) + site(k + 1) * t;
        let k = i + j * W;
        row(k) * (1. - u) + row(k + W) * u
    }

    pub fn evaluate(&self, s: &Surface, d: Vec3, foot: f32) -> Response {
        let mat = &self.sheets[s.kind as usize];
        let p = s.point;
        let cell = &self.moisture[district::index(p.x, p.z)];
        let y = (p.y - cell.height).max(0.);
        let b = s.normal.cross(s.tangent) * s.handedness;
        let view = -Vec3::new(s.tangent.dot(d), b.dot(d), s.normal.dot(d));
        let width = foot * s.frequency / view.z.max(0.13).sqrt();
        let uv = mat.displaced(s.uv, width, view);
        let mut base = s.tint;
        let mut n = s.normal;
        if let Some(diffuse) = &mat.diffuse {
            let rgb = diffuse.rgb(uv, width);
            // Chilliant's cubic sRGB transfer, evaluated after bilinear filtering.
            base *= rgb * (rgb * (rgb * 0.305306 + Vec3::splat(0.682171)) + Vec3::splat(0.012523));
        }
        if let Some(relief) = &mat.relief {
            let v = relief.rgb(uv, width) * 2. - Vec3::ONE;
            n = (s.tangent * v.x + b * v.y + s.normal * v.z).normalize_or(n);
        }
        let mut rough = mat.perceptual * mat.rough.as_ref().map_or(1., |r| r.channel(uv, width, 1));
        let mut metal = mat.metal;
        let mut f0 = mat.f0;
        let mut through = Vec3::ZERO;
        let mut scatter = 0.;
        let mut coat = 0.;
        let wall = Vec2::new(p.x + p.y * 0.679, p.z + p.y * 0.837);
        let across = Vec2::new(p.x + p.z, p.y);
        let h = s.normal.y.abs();
        let film = self.film;
        match s.kind {
            Stone | Brick | Render | Spall | Ashlar | Oxide | Bark | Deadwood | Scree => {
                let fleck = noise(wall * 0.72) * 0.58
                    + noise(wall * 2.17) * 0.27
                    + noise(wall * 9.57) * 0.15;
                let stain = noise(across * Vec2::new(6.4, 0.43)) * 0.6
                    + noise(across * Vec2::new(24.1, 1.44)) * 0.4;
                let dust = (1. - smooth(0.02, 1.03 + fleck, y)) * (1. - h);
                let wick = (1. - smooth(0.16, 0.54 + cell.cellar + 0.44 * stain, y))
                    * cell.cellar
                    * (1. - h);
                let damp = (0.42 * dust
                    + 0.28 * smooth(0.53, 0.86, stain) * (1. - h)
                    + film * (0.32 + 0.30 * stain)
                    + 0.71 * wick)
                    .min(1.);
                base *= Vec3::ONE.lerp(Vec3::new(0.64, 0.73, 0.64), wick);
                base *= Vec3::ONE.lerp(Vec3::new(0.53, 0.49, 0.41), damp) * (0.79 + 0.42 * fleck);
                rough *= 1. - film * (0.18 + 0.41 * s.normal.y.max(0.)) * fleck;
                if s.kind == Bark {
                    rough = rough.max(0.58);
                }
            }
            Road => {
                let q = Vec2::new(p.x * 0.8 - p.z * 0.6, p.x * 0.6 + p.z * 0.8);
                let wear = noise(q * 0.72) * 0.42
                    + noise(q * 2.6) * 0.29
                    + noise(q * 7.5) * 0.19
                    + noise(q * 26.) * 0.10;
                let wet = film.max((cell.pool * 0.87).max(cell.wet * 0.39));
                let water = smooth(0.18, 0.86, wear + 0.41 * wet - 0.3 + cell.pool * 0.1) * wet;
                base *= (0.61 + 0.79 * wear) * (1. + (noise(q * 84.4) - 0.5) * 0.36);
                base *= Vec3::ONE.lerp(Vec3::new(0.34, 0.40, 0.47), water) * (1. - film * 0.21);
                rough = (0.16 + 0.9 * rough).clamp(0.64, 0.99) * (1. - water) + 0.105 * water;
                n = n.lerp(s.normal, 0.84 * water);
                coat = water * water * 0.4;
            }
            Pane | Glass => {
                let clean = noise(across * Vec2::new(59.2, 1.9));
                let rain = self.rain * smooth(0.47, 0.91, clean);
                let warp = noise(wall * 1.28) - 0.5;
                n += Vec3::new(
                    warp + rain * 1.37,
                    noise(wall * 1.68 + Vec2::splat(9.7)) - 0.5,
                    -warp,
                ) * 0.028;
                rough = 0.073 + 0.06 * clean + 0.10 * rain;
                if s.kind == Pane {
                    // Single geometric sheet represents both faces.
                    through = Vec3::new(0.78, 0.84, 0.85) + base * 0.18;
                    through = through.min(Vec3::splat(0.96));
                    base *= 0.085;
                    f0 = 0.078;
                } else {
                    f0 = 0.067;
                    base *= 0.46;
                }
            }
            Pond | Water => {
                let sea = s.kind == Water;
                let wind = p.xz() * if sea { 1. } else { 6.4 };
                let t = self.time;
                let swell = if sea {
                    crate::swell::chop(&self.waves, wind, foot / view.z.max(0.13).sqrt(), t)
                } else {
                    Vec2::ZERO
                };
                let micro = Vec2::new(
                    noise(wind * Vec2::new(1.62, 5.5) + Vec2::Y * (t * 0.57)),
                    noise(wind * Vec2::new(2.15, 8.4) - Vec2::Y * (t * 0.81)),
                ) - Vec2::splat(0.5);
                let v = swell
                    + micro
                        * if sea {
                            0.034 + self.rain * 0.036
                        } else {
                            0.011 + self.rain * 0.055
                        };
                n = n.lerp(s.normal, 0.64) + Vec3::new(v.x, 0., v.y);
                f0 = 0.02037;
                metal = 0.;
                rough = if sea {
                    0.112 + 0.112 * smooth(0.04, 0.72, foot)
                } else {
                    0.074
                } + self.rain * 0.05;
                base *= if sea { 0.54 } else { 0.19 };
                if sea {
                    let foam = crate::swell::wash(p, &self.berths, self.tide, t, noise);
                    // An aerated surface scatters the part that no longer
                    // enters the water column. Keep clean water dielectric.
                    through = Vec3::splat(0.962 * (1. - foam));
                    base = base.lerp(Vec3::new(0.63, 0.68, 0.65), smooth(0., 0.29, foam));
                    rough += foam * 0.56;
                } else {
                    let amount = s.opacity.clamp(0., 1.);
                    through = Vec3::ONE.lerp(Vec3::new(0.70, 0.78, 0.77), amount);
                    f0 *= amount;
                    rough += (1. - amount) * 0.13;
                    base *= amount;
                }
            }
            Leaf | Evergreen | Herb | Moss => {
                let patch = noise(wall * 1.73);
                let load = cell.snow * smooth(0.03, 0.62, s.normal.y + patch - 0.37);
                let canopy = matches!(s.kind, Leaf | Evergreen);
                if canopy {
                    base *= self.canopy[if s.kind == Evergreen { 2 } else { s.species }];
                } else if s.kind == Herb {
                    base *= self.grass;
                }
                base *= 0.74 + 0.38 * patch + noise(wall * 13.1) * 0.14;
                base = base.lerp(Vec3::new(0.75, 0.79, 0.84), load);
                rough *= 1. - 0.52 * cell.branches;
                scatter = if canopy {
                    0.34
                } else if s.kind == Herb {
                    0.19
                } else {
                    0.
                } * (1. - load);
            }
            Varnish => {
                coat = 0.38;
            }
            Snow | Powder => {
                let thaw =
                    (smooth(-1., 4., self.temperature) * cell.wet + 0.36 * cell.pool).min(1.);
                let glaze = 0.24 * noise(wall * 1.8) * thaw;
                base *= 1. - glaze;
                rough = rough * (1. - 0.49 * thaw) + 0.05;
                scatter = 0.031;
                f0 = 0.019;
            }
            Silt | Loam => {
                let saturation =
                    (self.saturation(p.xz()) + film * 0.32 + 0.13 * (noise(p.xz() * 1.34) - 0.5))
                        .clamp(0., 1.);
                rough = rough * (1. - saturation) + 0.21 * saturation;
                base *= 1. - saturation * 0.34;
                n = n.lerp(s.normal, 0.31 * saturation);
            }
            Metal => {
                let stain = noise(across * Vec2::new(45., 2.1));
                rough *= 0.69 + 0.56 * stain;
                base *= 0.86 + 0.28 * stain;
            }
            Enamel => {
                let dust = noise(wall * 8.) * noise(across * Vec2::new(24., 2.7));
                base *= 0.78 + 0.29 * noise(wall * 2.8);
                rough += 0.27 * dust;
                coat = (0.91 - 0.67 * dust).clamp(0., 1.);
            }
            _ => {}
        }
        // Interpolated normals cannot point through the geometric surface.
        n = n.normalize_or(s.normal);
        if n.dot(s.face) < 0.20 {
            n = s.normal;
        }
        if rough < 0.46 || matches!(s.kind, Water | Pond | Pane | Glass) {
            n = visible_reflection(n, s.face, -d);
        } else if n.dot(d) > -0.022 {
            n = s.normal;
        }
        Response {
            albedo: base.clamp(Vec3::ZERO, Vec3::splat(0.94)),
            normal: n,
            rough: rough.clamp(0.06, 1.),
            metal,
            f0,
            scatter,
            through,
            coat,
        }
    }
}

/// Normal maps change the direction of reflection without moving the
/// triangle. At grazing angles a valid wave slope can send the mean ray
/// straight under the triangle. Find the smallest correction in the plane
/// of the two normals such that the reflected direction clears the face.
/// Solve 2*(v.m)*(m.g)/(m.m) - v.g = limit with m = n + x*g.
#[inline]
fn visible_reflection(n: Vec3, g: Vec3, v: Vec3) -> Vec3 {
    let vg = v.dot(g).max(0.);
    let limit = (vg * 0.65).min(0.042);
    let nv = n.dot(v);
    let ng = n.dot(g);
    let c = 2. * nv * ng - vg - limit;
    if c >= 0. {
        return n;
    }
    let b = nv - limit * ng;
    let a = vg - limit;
    if a < 0.00001 {
        return g;
    }
    let root = (b * b - a * c).sqrt();
    let x = if b > 0. {
        -c / (b + root)
    } else {
        (root - b) / a
    };
    (n + x * g).normalize_or(g)
}

#[inline]
pub(super) fn smooth(lo: f32, hi: f32, x: f32) -> f32 {
    let a = ((x - lo) / (hi - lo)).clamp(0., 1.);
    a * a * (3. - 2. * a)
}
#[inline]
pub(super) fn noise(p: Vec2) -> f32 {
    let o = p.floor();
    let a = p - o;
    let f = a * a * (Vec2::splat(3.) - 2. * a);
    let key = o.as_ivec2().as_uvec2();
    let k = key
        .x
        .wrapping_mul(0x9e3779b1)
        .wrapping_add(key.y.wrapping_mul(0x86d516e5));
    let rand = |v: u32| {
        let a = (v ^ (v >> 15)).wrapping_mul(0x45d9f3b);
        (a ^ (a >> 16)) as f32 * (1. / 4294967296.)
    };
    let j = k.wrapping_add(0x86d516e5);
    let b = rand(k);
    let c = rand(j);
    let x = b + (rand(k.wrapping_add(0x9e3779b1)) - b) * f.x;
    let y = c + (rand(j.wrapping_add(0x9e3779b1)) - c) * f.x;
    x + (y - x) * f.y
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn glancing_wave_slopes_stay_above_the_triangle_without_flattening_valid_waves() {
        let face = Vec3::Y;
        for i in 0..4096 {
            let view = Vec3::new(1., district::sample(i).powi(3) + 0.00001, 0.).normalize();
            let slope = Vec3::new(
                district::sample(i + 4327) - 0.5,
                1.,
                district::sample(i + 9327) - 0.5,
            )
            .normalize();
            let fixed = visible_reflection(slope, face, view);
            let ray = 2. * fixed * view.dot(fixed) - view;
            assert!(fixed.is_normalized() && fixed.dot(view) > 0.);
            assert!(ray.y >= 0.65 * view.y.min(0.04) - 0.00001);
            if 2. * slope.y * view.dot(slope) - view.y > 0.043 {
                assert_eq!(slope, fixed);
            }
        }
    }
    #[test]
    fn sampler_wraps_and_selects_exact_mip_level() {
        let tex = Map {
            side: 2,
            pixels: vec![0, 25, 230, 255, 130],
            clamp: false,
            stride: 1,
        };
        assert_eq!(tex.channel(Vec2::new(0.25, 0.25), 0., 0), 0.);
        assert!((tex.channel(Vec2::new(-0.25, 0.25), 0., 0) * 255. - 25.).abs() < 1e-4);
        assert!((tex.channel(Vec2::splat(0.5), 1., 0) * 255. - 130.).abs() < 1e-4);
        assert!((tex.channel(Vec2::splat(0.5), 0., 0) * 255. - 127.5).abs() < 1e-4);
    }
    #[test]
    fn canopy_visibility_responds_to_release_rank() {
        let mut m = Library::empty();
        m.sheets[Leaf as usize] = Coat::new(Leaf);
        m.release[1] = 2.;
        let mut present = 0;
        for y in 0..64 {
            for x in 0..64 {
                let p = Vec2::new(x as f32, y as f32) / 64.;
                present += usize::from(m.present(Leaf, 0, p));
                assert!(!m.present(Leaf, 1, p));
            }
        }
        assert!(present > 0);
    }
}
