//! Small mesh writer for the district's architectural vocabulary. Coordinates
//! are local to the current frame. One indexed mesh per material per batch,
//! including all the tiny parts (no entity or draw per window or brick).
mod facing;
mod objects;
use bevy::{
    asset::RenderAssetUsages,
    math::{Affine3A, vec2, vec3},
    mesh::Indices,
    prelude::*,
    render::render_resource::PrimitiveTopology,
};
pub use objects::Fitting;
use std::f32::consts::TAU;

#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash)]
#[repr(usize)]
pub enum Finish {
    Stone,
    Brick,
    Road,
    Metal,
    Glass,
    Water,
    Pane,
    Shade,
    Leaf,
    Herb,
    Moss,
    Pond,
    Evergreen,
    Sign,
    Bark,
    Snow,
    Render,
    Ashlar,
    Spall,
    Enamel,
    Oxide,
    Rubber,
    Deadwood,
    Stock,
    Varnish,
    Silt,
    Heath,
    Powder,
    Scree,
    Loam,
}
pub const FINISHES: [Finish; 30] = [
    Stone, Brick, Road, Metal, Glass, Water, Pane, Shade, Leaf, Herb, Moss, Pond, Evergreen, Sign,
    Bark, Snow, Render, Ashlar, Spall, Enamel, Oxide, Rubber, Deadwood, Stock, Varnish, Silt,
    Heath, Powder, Scree, Loam,
];
use Finish::*;

pub type Tone = Vec3;
/// Palette literals are sRGB. Interpolation, shading, and vertex colours are linear.
pub fn ink(rgb: u32) -> Tone {
    let t = vec3(
        (rgb >> 16) as f32,
        ((rgb >> 8) & 255) as f32,
        (rgb & 255) as f32,
    ) / 255.;
    t * t * (t * 0.34 + Vec3::splat(0.66))
}
pub fn rgb(set: &[u32], key: u64) -> Tone {
    ink(set[(key % set.len() as u64) as usize])
}

#[derive(Default)]
struct Batch {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    tangents: Vec<[f32; 4]>,
    uv: Vec<[f32; 2]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
}
impl Batch {
    fn vertex(&mut self, p: Vec3, n: Vec3, t: Vec3, uv: Vec2, c: Tone) {
        self.positions.push(p.to_array());
        self.normals.push(n.to_array());
        self.tangents.push(t.extend(-1.).to_array());
        self.uv.push(uv.to_array());
        self.colors.push(c.extend(1.).to_array());
    }
    fn bake(self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, self.tangents)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
        .with_inserted_indices(Indices::U32(self.indices))
    }
}

#[derive(Default)]
pub struct Canvas {
    batches: [Batch; FINISHES.len()],
    frame: Affine3A,
}
impl Canvas {
    pub(super) fn mark(&self) -> [usize; FINISHES.len()] {
        std::array::from_fn(|i| self.batches[i].positions.len())
    }
    /// Change just the vertices added since a mark, with independent
    /// inverse-transpose normals and forward tangents under y += f(x,z).
    pub(super) fn follow(
        &mut self,
        start: [usize; FINISHES.len()],
        land: &district::Land,
        limit: f32,
    ) {
        if land.bed.is_empty() {
            return;
        }
        for (b, lo) in self.batches.iter_mut().zip(start) {
            for i in lo..b.positions.len() {
                let [x, y, z] = b.positions[i];
                if y > limit {
                    continue;
                }
                let (dy, g) = super::terrain::ground(land, x, z);
                b.positions[i][1] += dy;
                if g.length_squared() < 1e-11 {
                    continue;
                }
                let [a, bn, c] = b.normals[i];
                b.normals[i] = vec3(a - bn * g.x, bn, c - bn * g.y)
                    .normalize_or_zero()
                    .to_array();
                let [a, t, c, w] = b.tangents[i];
                b.tangents[i] = vec3(a, t + a * g.x + c * g.y, c)
                    .normalize_or_zero()
                    .extend(w)
                    .to_array();
            }
        }
    }
    pub fn bake(self) -> Vec<(Finish, Mesh)> {
        FINISHES
            .into_iter()
            .zip(self.batches)
            .filter_map(|(finish, b)| (!b.indices.is_empty()).then(|| (finish, b.bake())))
            .collect()
    }
    pub fn local(&mut self, base: Vec3, rotation: Quat, body: impl FnOnce(&mut Self)) {
        let old = self.frame;
        self.frame *= Affine3A::from_rotation_translation(rotation, base);
        body(self);
        self.frame = old;
    }
    pub fn facing(&mut self, base: Vec3, normal: Vec3, body: impl FnOnce(&mut Self)) {
        self.local(base, Quat::from_rotation_y(normal.x.atan2(normal.z)), body);
    }
    pub fn at(&self, p: Vec3) -> Vec3 {
        self.frame.transform_point3(p)
    }

    /// Counterclockwise, starting at lower left and looking from outside.
    pub fn quad(&mut self, f: Finish, p: [Vec3; 4], c: Tone) {
        self.gradient(f, p, [c; 4]);
    }
    pub fn gradient(&mut self, f: Finish, p: [Vec3; 4], c: [Tone; 4]) {
        // The long axis of a slat follows the photographed oak grain.
        // Rotate the actual quad as well as its UVs to keep the tangents aligned.
        let (p, c) =
            if f == Varnish && (p[1] - p[0]).length_squared() < (p[3] - p[0]).length_squared() {
                ([p[1], p[2], p[3], p[0]], [c[1], c[2], c[3], c[0]])
            } else {
                (p, c)
            };
        let dx = p[1] - p[0];
        let dy = p[3] - p[0];
        let n = dx.cross(dy).normalize_or_zero();
        if n == Vec3::ZERO {
            return;
        }
        let scale = match f {
            Brick => 1.44,
            Ashlar => 2.5,
            Spall => 2.7,
            Render => 1.8,
            Enamel | Oxide | Varnish => 1.,
            Silt => 1.3,
            Scree | Powder => 2.,
            Loam => 2.35,
            Heath => 15.,
            Bark => 1.,
            Stone => 2.,
            Road => 2.08,
            Water => 11.,
            Metal => 1.7,
            _ => 3.8,
        };
        let size = vec2(dx.length(), dy.length()) / scale;
        let world = self.at(p[0]);
        // Keep courses continuous across split walls and rotated blocks.
        let along = |v| world.dot(self.frame.transform_vector3(v).normalize_or_zero());
        let origin = vec2(along(dx), -along(dy)) / scale;
        let u = origin.x.fract();
        let v = origin.y.fract();
        let uv = [
            vec2(u, v),
            vec2(u + size.x, v),
            vec2(u + size.x, v - size.y),
            vec2(u, v - size.y),
        ];
        let sky = (1. + n.y.min(0.) * 0.41 - n.x.abs() * 0.038).max(0.4);
        self.square(f, p, [n; 4], uv, c.map(|v| v * sky));
    }
    pub fn square(
        &mut self,
        f: Finish,
        p: [Vec3; 4],
        normals: [Vec3; 4],
        uv: [Vec2; 4],
        c: [Tone; 4],
    ) {
        let b = &mut self.batches[f as usize];
        let i = b.positions.len() as u32;
        let t = self
            .frame
            .transform_vector3(p[1] - p[0])
            .normalize_or_zero();
        for j in 0..4 {
            b.vertex(
                self.frame.transform_point3(p[j]),
                self.frame.transform_vector3(normals[j]),
                t,
                uv[j],
                c[j],
            );
        }
        b.indices
            .extend_from_slice(&[i, i + 1, i + 2, i, i + 2, i + 3]);
    }
    pub fn tri(&mut self, f: Finish, a: Vec3, b: Vec3, c: Vec3, color: Tone) {
        let p = self.at(a);
        let q = self.at(b);
        let r = self.at(c);
        let n = (q - p).cross(r - p).normalize_or_zero();
        if n == Vec3::ZERO {
            return;
        }
        let tangent = (q - p).normalize();
        let batch = &mut self.batches[f as usize];
        let i = batch.positions.len() as u32;
        batch.vertex(p, n, tangent, Vec2::ZERO, color);
        batch.vertex(q, n, tangent, vec2(p.distance(q) * 0.27, 0.), color);
        batch.vertex(r, n, tangent, vec2(0., -p.distance(r) * 0.27), color);
        batch.indices.extend_from_slice(&[i, i + 1, i + 2]);
    }

    pub fn rect(&mut self, f: Finish, p: Vec3, across: Vec3, up: Vec3, c: Tone) {
        self.quad(f, points(p, across, up), c);
    }
    /// Front face, normal +Z.
    pub fn front(&mut self, f: Finish, p: Vec3, w: f32, h: f32, c: Tone) {
        self.rect(f, p, Vec3::X * w, Vec3::Y * h, c);
    }
    pub fn ground(&mut self, f: Finish, p: Vec3, w: f32, d: f32, c: Tone) {
        self.rect(f, p, Vec3::X * w, Vec3::NEG_Z * d, c);
    }
    /// A single indexed lattice with a feathered wet/dry boundary. The
    /// caller supplies half-metre depth samples and a zero-depth margin.
    pub fn pool(&mut self, at: Vec3, depths: [f32; district::TILES * district::TILES], tint: Tone) {
        const N: usize = district::TILES + 2;
        let b = &mut self.batches[Pond as usize];
        let start = b.positions.len() as u32;
        let mut alpha = [0.; N * N];
        // Deep pools can fill the whole hydraulic catchment. Break up its
        // square boundary with the material's irregular meniscus, keeping
        // shallow patches aligned with their individual depressions.
        let wet_fraction = depths.iter().filter(|d| **d > 0.5).count() as f32 / depths.len() as f32;
        let scale = 0.08 + 0.135 * wet_fraction;
        let mut rng = Rng(district::hash(
            (at.x.to_bits() as u64) << 32 | at.z.to_bits() as u64,
        ));
        let spin = Mat2::from_angle(rng.range(0., TAU));
        for z in 0..N {
            for x in 0..N {
                let depth = if x == 0 || z == 0 || x == N - 1 || z == N - 1 {
                    0.
                } else {
                    depths[(z - 1) * district::TILES + x - 1].max(0.)
                };
                let k = z * N + x;
                let edge = |i: usize| (i as f32 * 0.5 - 2.25).clamp(-2., 2.);
                let mut offset = vec3(edge(x), 0., edge(z));
                // A half-cell at the outer quay stops at the retaining wall.
                if at.x.abs() >= district::HALF_X {
                    offset.x = offset.x * 0.43 - at.x.signum() * 1.14;
                }
                if at.z.abs() >= district::HALF_Z {
                    offset.z = offset.z * 0.43 - at.z.signum() * 1.14;
                }
                let uv =
                    (Vec2::splat(0.5) + spin * offset.xz() * scale).clamp(Vec2::ZERO, Vec2::ONE);
                let color = tint * (1.25 - (depth * 0.028).min(0.62));
                b.vertex(at + offset, Vec3::Y, Vec3::X, uv, color);
                alpha[k] = (depth * 0.22).min(0.92);
                b.colors[start as usize + k][3] = alpha[k];
                if x > 0 && z > 0 && alpha[k] + alpha[k - 1] + alpha[k - N] + alpha[k - N - 1] > 0.
                {
                    let j = start + k as u32;
                    let prev = j - N as u32;
                    b.indices
                        .extend_from_slice(&[j - 1, j, prev, j - 1, prev, prev - 1]);
                }
            }
        }
    }

    /// Indexed sediment patches are in district coordinates. Order a row
    /// west to east and the next southward, so the tangent follows +X.
    pub(super) fn bed_grid(
        &mut self,
        kind: Finish,
        width: usize,
        vertices: &[(Vec3, Vec3, Vec2, Tone)],
    ) {
        let batch = &mut self.batches[kind as usize];
        let start = batch.positions.len() as u32;
        let stride = width as u32;
        for (i, &(p, n, uv, tone)) in vertices.iter().enumerate() {
            let tangent = vec3(n.y, -n.x, 0.).normalize_or(Vec3::X);
            batch.vertex(p, n, tangent, uv, tone);
            if i >= width && !i.is_multiple_of(width) {
                let b = start + i as u32;
                batch.indices.extend_from_slice(&[
                    b - 1,
                    b,
                    b - stride,
                    b - 1,
                    b - stride,
                    b - 1 - stride,
                ]);
            }
        }
    }

    /// One shared point per corner of a wet tile. Omit dry tiles and
    /// their isolated vertices so a single small puddle stays cheap.
    pub(super) fn wet_grid(&mut self, vertices: &[(Vec3, Tone, f32)], n: usize) {
        let b = &mut self.batches[Pond as usize];
        let mut lookup = vec![u32::MAX; vertices.len()];
        for y in 1..n {
            for x in 1..n {
                let i = y * n + x;
                let v = [i - 1, i, i - n, i - 1, i - n, i - n - 1];
                if !v.iter().any(|&j| vertices[j].2 > 0.) {
                    continue;
                }
                for j in v {
                    if lookup[j] == u32::MAX {
                        lookup[j] = b.positions.len() as u32;
                        let (p, tint, alpha) = vertices[j];
                        // Stay within the opaque part of the legacy mask.
                        // The measured boundary is entirely vertex alpha.
                        let uv = Vec2::splat(0.5) + p.xz() * 0.00084;
                        b.vertex(p, Vec3::Y, Vec3::X, uv, tint);
                        b.colors.last_mut().unwrap()[3] = alpha;
                    }
                    b.indices.push(lookup[j]);
                }
            }
        }
    }

    /// Ground snow has no texture cut-out or floating edges. Crossing
    /// triangles taper into the supporting surface. The material is sampled
    /// in world space even where two ownership chunks meet.
    pub(super) fn snow_grid(&mut self, vertices: &[(Vec3, Vec3, Tone, bool)], width: usize) {
        let b = &mut self.batches[Powder as usize];
        let mut lookup = vec![u32::MAX; vertices.len()];
        for row in 1..vertices.len() / width {
            for col in 1..width {
                let i = row * width + col;
                let quad = [i - 1, i, i - width, i - 1, i - width, i - width - 1];
                if vertices[i].0.x == vertices[i - 1].0.x
                    || vertices[i].0.z == vertices[i - width].0.z
                    || quad.iter().all(|&j| !vertices[j].3)
                {
                    continue;
                }
                for j in quad {
                    if lookup[j] == u32::MAX {
                        lookup[j] = b.positions.len() as u32;
                        let (p, n, tint, _) = vertices[j];
                        let t = (Vec3::X - n * n.x).normalize_or(Vec3::X);
                        let warp = vec2(
                            (p.x * 0.77 + p.z * 0.39).sin(),
                            (p.z * 0.91 - p.x * 0.63).cos(),
                        );
                        b.vertex(p, n, t, p.xz() * 0.5 + warp * 0.064, tint);
                    }
                    b.indices.push(lookup[j]);
                }
            }
        }
    }
    pub fn shade(&mut self, p: Vec3, w: f32, d: f32, strength: f32) {
        let v = points(p, Vec3::X * w, Vec3::NEG_Z * d);
        self.square(Shade, v, [Vec3::Y; 4], stamp(0, 1), [ink(0x111525); 4]);
        let batch = &mut self.batches[Shade as usize];
        for v in batch.colors.iter_mut().rev().take(4) {
            v[3] = strength;
        }
    }

    pub fn block(&mut self, f: Finish, p: Vec3, s: Vec3, c: Tone) {
        let x = Vec3::X * s.x;
        let y = Vec3::Y * s.y;
        let z = Vec3::Z * s.z;
        self.rect(f, p + x * 0.5, -z, y, c);
        self.rect(f, p - x * 0.5, z, y, c);
        self.rect(f, p + z * 0.5, x, y, c);
        self.rect(f, p - z * 0.5, -x, y, c);
        self.rect(f, p + y * 0.5, x, -z, c);
        self.rect(f, p - y * 0.5, x, z, c);
    }
    /// Projecting masonry relief without its buried back face.
    pub fn ledge(&mut self, f: Finish, p: Vec3, s: Vec3, c: Tone) {
        let x = Vec3::X * s.x;
        let y = Vec3::Y * s.y;
        let z = Vec3::Z * s.z;
        self.rect(f, p + x * 0.5, -z, y, c);
        self.rect(f, p - x * 0.5, z, y, c);
        self.rect(f, p + z * 0.5, x, y, c);
        self.rect(f, p + y * 0.5, x, -z, c);
        self.rect(f, p - y * 0.5, x, z, c * 0.76);
    }
    pub fn rod(&mut self, f: Finish, a: Vec3, b: Vec3, r: f32, c: Tone) {
        self.tube(f, a, b, r, r, 6, c);
    }
    pub fn tube(&mut self, f: Finish, a: Vec3, b: Vec3, r: f32, s: f32, n: usize, c: Tone) {
        let axis = (b - a).normalize_or_zero();
        if axis == Vec3::ZERO {
            return;
        }
        let x = axis.any_orthonormal_vector();
        let z = axis.cross(x);
        let mut last = x;
        for i in 1..=n {
            let (sn, cs) = (i as f32 * TAU / n as f32).sin_cos();
            let next = x * cs + z * sn;
            let p = a + last * r;
            let q = a + next * r;
            let t = b + next * s;
            let v = b + last * s;
            self.quad(f, [p, q, t, v], c);
            if n >= 8 {
                self.tri(f, a, q, p, c * 0.75);
                self.tri(f, b, v, t, c);
            }
            last = next;
        }
    }
    pub fn cable(&mut self, a: Vec3, b: Vec3, sag: f32, r: f32, c: Tone) {
        let mut last = a;
        for i in 1..=10 {
            let f = i as f32 / 10.;
            let p = a.lerp(b, f) - Vec3::Y * (4. * sag * f * (1. - f));
            self.tube(Metal, last, p, r, r, 4, c);
            last = p;
        }
    }
    pub fn patch(&mut self, f: Finish, p: Vec3, size: Vec2, n: usize, key: u64, c: Tone) {
        let mut last = p + Vec3::X * size.x;
        for i in 1..=n {
            let (sn, cs) = (i as f32 * TAU / n as f32).sin_cos();
            let k = if i == n {
                1.
            } else {
                0.52 + district::sample(key ^ i as u64) * 0.61
            };
            let next = p + vec3(size.x * cs, 0., -size.y * sn) * k;
            self.tri(f, p, last, next, c);
            last = next;
        }
    }
}

pub fn points(p: Vec3, across: Vec3, up: Vec3) -> [Vec3; 4] {
    let r = across * 0.5;
    let h = up * 0.5;
    [p - r - h, p + r - h, p + r + h, p - r + h]
}
pub fn stamp(i: usize, grid: usize) -> [Vec2; 4] {
    let d = 1. / grid as f32;
    let u = (i % grid) as f32 * d;
    let v = (i / grid) as f32 * d;
    let e = 0.001;
    [
        vec2(u + e, v + d - e),
        vec2(u + d - e, v + d - e),
        vec2(u + d - e, v + e),
        vec2(u + e, v + e),
    ]
}

/// A stable local stream per object, never used for simulation evolution.
pub struct Rng(pub u64);
impl Rng {
    pub fn f(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(1);
        district::sample(self.0)
    }
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }
    pub fn dir(&mut self) -> Vec3 {
        let (s, c) = (self.f() * TAU).sin_cos();
        vec3(s, 0., c)
    }
}
