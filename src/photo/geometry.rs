//! Two levels of acceleration. Each street block owns one indexed triangle
//! hierarchy. Thousands of different crown transforms reuse a few dozen more.
use super::{
    Frozen,
    bvh::{Bounds, Hierarchy, Ray},
    coatings::Library,
};
use crate::world::{self, FINISHES, Finish};
use bevy::{
    math::{Affine3A, Vec2, Vec3, Vec4},
    mesh::{Mesh, VertexAttributeValues as Values},
};
use std::sync::atomic::{AtomicBool, Ordering};

const INDEX: u32 = (1 << 27) - 1;

#[derive(Clone, Copy)]
struct Attributes {
    normal: u32,
    tangent: u32,
    colour: u32,
    uv: Vec2,
}

impl Attributes {
    /// Use the two spare bits of each vector to retain six-bit coverage
    /// without increasing memory for every vertex in the district.
    fn with_opacity(mut self, alpha: f32) -> Self {
        let v = (alpha.clamp(0., 1.) * 63.).round() as u32;
        self.normal |= (v & 3) << 30;
        self.tangent |= ((v >> 2) & 3) << 30;
        self.colour |= (v >> 4) << 30;
        self
    }
    #[inline]
    fn opacity(self) -> f32 {
        ((self.normal >> 30) | ((self.tangent >> 30) << 2) | ((self.colour >> 30) << 4)) as f32
            * (1. / 63.)
    }
}

// 10 bits per axis keep smooth highlights while fitting 20 bytes per vertex.
// A biased signed field represents exact zeros on the axis-aligned walls.
fn encode(v: Vec3) -> u32 {
    let [x, y, z] = (v.clamp(Vec3::NEG_ONE, Vec3::ONE) * 511. + Vec3::splat(511.5))
        .as_uvec3()
        .to_array();
    x | y << 10 | z << 20
}
#[inline]
fn unpack(word: u32) -> Vec3 {
    Vec3::new(
        (word & 1023) as f32,
        (word >> 10 & 1023) as f32,
        (word >> 20 & 1023) as f32,
    )
}
#[inline]
fn axis(word: u32) -> Vec3 {
    unpack(word) * (1. / 511.) - Vec3::ONE
}
fn encode_linear(v: Vec3) -> u32 {
    let [x, y, z] = v
        .clamp(Vec3::ZERO, Vec3::splat(4.))
        .to_array()
        .map(|v| (v.sqrt() * 511.5 + 0.5) as u32);
    x | y << 10 | z << 20
}
#[inline]
fn reflectance(word: u32) -> Vec3 {
    let c = unpack(word) * (2. / 1023.);
    c * c
}

#[derive(Clone, Copy)]
struct Triangle {
    p: Vec3,
    a: Vec3,
    b: Vec3,
    indices: [u32; 3],
}
impl Triangle {
    #[inline]
    fn kind(self) -> Finish {
        FINISHES[(self.indices[0] >> 27) as usize]
    }

    #[inline]
    fn bounds(&self) -> Bounds {
        let a = self.p + self.a;
        let b = self.p + self.b;
        Bounds {
            lo: self.p.min(a.min(b)),
            hi: self.p.max(a.max(b)),
        }
    }

    #[inline]
    fn intersection(&self, ray: Ray, far: f32) -> Option<(f32, Vec3)> {
        let h = ray.d.cross(self.b);
        let det = self.a.dot(h);
        if det.abs() < 1e-12 {
            return None;
        }
        let v = ray.o - self.p;
        let inv = det.recip();
        let s = v.dot(h) * inv;
        if !(0.0..=1.0).contains(&s) {
            return None;
        }
        let q = v.cross(self.a);
        let t = ray.d.dot(q) * inv;
        if t < 0. || s + t > 1. {
            return None;
        }
        let d = self.b.dot(q) * inv;
        if d <= ray.min || d >= far {
            return None;
        }
        Some((d, Vec3::new(1. - s - t, s, t)))
    }
}

struct Model {
    hierarchy: Hierarchy,
    triangles: Vec<Triangle>,
    vertices: Vec<Attributes>,
    species: usize,
}

impl Model {
    fn from_meshes(parts: Vec<(Finish, Mesh)>, species: usize) -> Self {
        let mut vertices = Vec::new();
        let mut triangles = Vec::new();
        for (kind, m) in parts {
            // Painted contact blobs are a fallback for the low preset. Real
            // visibility rays supply this attenuation in the photograph.
            if kind == Finish::Shade {
                continue;
            }
            let base = vertices.len() as u32;
            assert!(base as usize + m.count_vertices() < INDEX as usize);
            let Some(Values::Float32x3(pos)) = m.attribute(Mesh::ATTRIBUTE_POSITION) else {
                unreachable!()
            };
            let Some(Values::Float32x3(norm)) = m.attribute(Mesh::ATTRIBUTE_NORMAL) else {
                unreachable!()
            };
            let Some(Values::Float32x4(tan)) = m.attribute(Mesh::ATTRIBUTE_TANGENT) else {
                unreachable!()
            };
            let Some(Values::Float32x4(tints)) = m.attribute(Mesh::ATTRIBUTE_COLOR) else {
                unreachable!()
            };
            let Some(Values::Float32x2(uv)) = m.attribute(Mesh::ATTRIBUTE_UV_0) else {
                unreachable!()
            };
            vertices.extend((0..pos.len()).map(|i| {
                Attributes {
                    uv: Vec2::from_array(uv[i]),
                    normal: encode(Vec3::from_array(norm[i])),
                    tangent: encode(Vec4::from_array(tan[i]).truncate()),
                    colour: encode_linear(Vec4::from_array(tints[i]).truncate()),
                }
                .with_opacity(tints[i][3])
            }));
            let indices = m.indices().unwrap();
            triangles.reserve(indices.len() / 3);
            let mut ids = indices.iter();
            while let Some(i) = ids.next() {
                let j = ids.next().unwrap();
                let k = ids.next().unwrap();
                let p = Vec3::from_array(pos[i]);
                let a = Vec3::from_array(pos[j]) - p;
                let b = Vec3::from_array(pos[k]) - p;
                if a.cross(b).length_squared() < 1e-21 {
                    continue;
                }
                triangles.push(Triangle {
                    p,
                    a,
                    b,
                    indices: [
                        (i as u32 + base) | ((kind as u32) << 27),
                        j as u32 + base,
                        k as u32 + base,
                    ],
                });
            }
        }
        let (hierarchy, order) = Hierarchy::partition(triangles.iter().map(Triangle::bounds));
        let triangles = order.into_iter().map(|i| triangles[i as usize]).collect();
        Self {
            hierarchy,
            triangles,
            vertices,
            species,
        }
    }

    #[inline]
    fn attributes(&self, t: &Triangle) -> [Attributes; 3] {
        t.indices.map(|i| self.vertices[(i & INDEX) as usize])
    }

    /// The same per-blade release rank and scanned alpha govern primary,
    /// indirect and shadow visibility. Do not treat the whole card as opaque.
    #[inline]
    fn visible(&self, mat: &Library, t: &Triangle, w: Vec3) -> bool {
        let kind = t.kind();
        if !mat.masked(kind) {
            return true;
        }
        let [a, b, c] = self.attributes(t);
        if kind == Finish::Pond && a.opacity() * w.x + b.opacity() * w.y + c.opacity() * w.z < 0.045
        {
            return false;
        }
        mat.present(kind, self.species, a.uv * w.x + b.uv * w.y + c.uv * w.z)
    }
}

#[derive(Clone, Copy)]
struct Instance {
    model: usize,
    to_world: Affine3A,
    to_local: Affine3A,
    fixed: bool,
}
impl Instance {
    fn new(model: usize, to_world: Affine3A) -> Self {
        Self {
            model,
            to_world,
            to_local: to_world.inverse(),
            fixed: to_world == Affine3A::IDENTITY,
        }
    }
    fn bounds(&self, models: &[Model]) -> Bounds {
        let b = models[self.model].hierarchy.bounds;
        if self.fixed {
            return b.padded();
        }
        let c = self.to_world.transform_point3((b.lo + b.hi) * 0.5);
        let r = (b.hi - b.lo) * 0.5;
        let m = self.to_world.matrix3;
        let d = Vec3::from(m.x_axis.abs() * r.x + m.y_axis.abs() * r.y + m.z_axis.abs() * r.z);
        Bounds {
            lo: c - d,
            hi: c + d,
        }
        .padded()
    }
    #[inline]
    fn ray(&self, r: Ray) -> Ray {
        if self.fixed {
            r
        } else {
            Ray {
                o: self.to_local.transform_point3(r.o),
                d: self.to_local.transform_vector3(r.d),
                min: r.min,
            }
        }
    }
}

pub(super) struct District {
    hierarchy: Hierarchy,
    instances: Vec<Instance>,
    models: Vec<Model>,
}

#[derive(Clone, Copy)]
pub(super) struct Contact {
    pub d: f32,
    instance: usize,
    triangle: usize,
    weights: Vec3,
}

pub(super) struct Surface {
    pub kind: Finish,
    pub species: usize,
    pub tint: Vec3,
    pub normal: Vec3,
    pub opacity: f32,
    pub tangent: Vec3,
    pub handedness: f32,
    pub face: Vec3,
    pub uv: Vec2,
    /// Texture periods per metre, derived from the world-space triangle area.
    pub frequency: f32,
    pub point: Vec3,
}

impl District {
    pub fn build(still: &Frozen, stop: &AtomicBool, workers: usize) -> Option<Self> {
        let mut models = Vec::new();
        let mut instances = Vec::new();
        let mut trees = std::collections::BTreeMap::new();
        let mut batches = super::work(district::BLOCKS + 1, workers.min(4), stop, |i| {
            let batch = if i < district::BLOCKS {
                world::still_block(
                    &still.map,
                    &still.snapshot,
                    &still.water,
                    still.when,
                    still.camera.translation,
                    i,
                )
            } else {
                world::still_coast(&still.map, &still.snapshot, still.when)
            };
            let m = Model::from_meshes(batch.parts, 0);
            (m, batch.instances)
        })?;
        for (m, refs) in batches.drain(..) {
            if !m.triangles.is_empty() {
                instances.push(Instance::new(models.len(), Affine3A::IDENTITY));
                models.push(m);
            }
            for (key, transform) in refs {
                trees
                    .entry(key)
                    .or_insert_with(Vec::new)
                    .push(transform.compute_affine());
            }
        }
        for (key, poses) in trees {
            if stop.load(Ordering::Relaxed) {
                return None;
            }
            let (species, parts) = world::still_crown(key);
            let m = Model::from_meshes(parts, species);
            if !m.triangles.is_empty() {
                instances.extend(poses.into_iter().map(|p| Instance::new(models.len(), p)));
                models.push(m);
            }
        }
        Some(Self::index(instances, models))
    }

    fn index(instances: Vec<Instance>, models: Vec<Model>) -> Self {
        let (hierarchy, order) = Hierarchy::partition(instances.iter().map(|o| o.bounds(&models)));
        let instances = order.into_iter().map(|i| instances[i as usize]).collect();
        Self {
            hierarchy,
            instances,
            models,
        }
    }

    pub fn stats(&self) -> (usize, usize, usize) {
        (
            self.instances.len(),
            self.models.iter().map(|m| m.triangles.len()).sum(),
            self.instances
                .iter()
                .map(|i| self.models[i.model].triangles.len())
                .sum(),
        )
    }

    /// For direct lighting the first solid blocker terminates both traversals.
    /// A thin pane attenuates the source instead of casting an opaque shadow.
    #[inline]
    fn trace<const SHADOW: bool>(
        &self,
        mat: &Library,
        ray: Ray,
        mut limit: f32,
        transmission: &mut f32,
    ) -> Option<Contact> {
        let mut best = None;
        self.hierarchy.walk(ray, &mut limit, |range, limit| {
            for i in range {
                let object = &self.instances[i];
                let model = &self.models[object.model];
                let r = object.ray(ray);
                let blocked = model.hierarchy.walk(r, limit, |range, limit| {
                    for j in range {
                        let tri = &model.triangles[j];
                        let Some((d, w)) = tri.intersection(r, *limit) else {
                            continue;
                        };
                        if !model.visible(mat, tri, w) {
                            continue;
                        }
                        if SHADOW {
                            match tri.kind() {
                                Finish::Pane => {
                                    *transmission *= 0.77;
                                    continue;
                                }
                                Finish::Water => {
                                    // Approximate straight sunlight below a
                                    // free surface, without focusing caustics.
                                    *transmission *= 0.94 * (-0.82 * d).exp();
                                    continue;
                                }
                                Finish::Pond => {
                                    *transmission *= 0.82;
                                    continue;
                                }
                                _ => {
                                    *transmission = 0.;
                                    return true;
                                }
                            }
                        }
                        *limit = d;
                        best = Some(Contact {
                            d,
                            instance: i,
                            triangle: j,
                            weights: w,
                        });
                    }
                    false
                });
                if blocked {
                    return true;
                }
            }
            false
        });
        best
    }
    pub fn hit(&self, mat: &Library, ray: Ray) -> Option<Contact> {
        self.trace::<false>(mat, ray, 1.0e5, &mut 1.)
    }
    pub fn sun(&self, mat: &Library, ray: Ray) -> f32 {
        let mut k = 1.;
        self.trace::<true>(mat, ray, 1700., &mut k);
        k
    }

    #[inline]
    pub fn surface(&self, ray: Ray, contact: Contact) -> Surface {
        let object = &self.instances[contact.instance];
        let model = &self.models[object.model];
        let t = &model.triangles[contact.triangle];
        let [a, b, c] = model.attributes(t);
        let w = contact.weights;
        let mix = |x: Vec3, y: Vec3, z: Vec3| x * w.x + y * w.y + z * w.z;
        let local = mix(axis(a.normal), axis(b.normal), axis(c.normal));
        let n = Vec3::from(object.to_local.matrix3.transpose() * bevy::math::Vec3A::from(local));
        let tangent = object.to_world.transform_vector3(mix(
            axis(a.tangent),
            axis(b.tangent),
            axis(c.tangent),
        ));
        let u = object.to_world.transform_vector3(t.a);
        let v = object.to_world.transform_vector3(t.b);
        let cross = u.cross(v);
        let area = cross.length().max(1e-15);
        let geo = cross / area;
        let face = if geo.dot(ray.d) < 0. { geo } else { -geo };
        let sign = if n.dot(face) < 0. { -1. } else { 1. };
        let mut normal = (n * sign).normalize_or(face);
        if normal.dot(ray.d) > -0.0001 {
            normal = face;
        }
        let tangent =
            (tangent - normal * tangent.dot(normal)).normalize_or(normal.any_orthonormal_vector());
        let k = (b.uv - a.uv).perp_dot(c.uv - a.uv).abs();
        Surface {
            kind: t.kind(),
            opacity: a.opacity() * w.x + b.opacity() * w.y + c.opacity() * w.z,
            species: model.species,
            tint: mix(
                reflectance(a.colour),
                reflectance(b.colour),
                reflectance(c.colour),
            ),
            normal,
            tangent,
            handedness: -sign,
            face,
            uv: a.uv * w.x + b.uv * w.y + c.uv * w.z,
            frequency: (k / area).sqrt(),
            point: ray.o + ray.d * contact.d,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Canvas;
    #[test]
    fn fractional_coverage_leaves_packed_attributes_unchanged() {
        for j in 0..=63 {
            let a = Attributes {
                normal: encode(Vec3::Y),
                tangent: encode(Vec3::Z),
                uv: Vec2::ZERO,
                colour: encode_linear(Vec3::splat(0.36)),
            };
            let b = a.with_opacity(j as f32 / 63.);
            assert!((b.opacity() - j as f32 / 63.).abs() < 1e-6);
            assert_eq!(axis(a.normal), axis(b.normal));
            assert_eq!(axis(a.tangent), axis(b.tangent));
            assert_eq!(reflectance(a.colour), reflectance(b.colour));
        }
    }

    #[test]
    fn encoded_fields_preserve_axis_and_dim_paint() {
        assert_eq!(axis(encode(Vec3::Z)), Vec3::Z);
        for c in [
            Vec3::splat(0.0004),
            Vec3::splat(1.),
            Vec3::new(0.002, 0.038, 0.14),
        ] {
            let diff = reflectance(encode_linear(c)) - c;
            assert!(diff.abs().max_element() < 0.002);
        }
    }
    #[test]
    fn tilted_scaled_instances_intersect_in_world_metres() {
        let mut m = Canvas::default();
        m.quad(
            Finish::Pane,
            [
                -Vec3::X - Vec3::Y,
                Vec3::X - Vec3::Y,
                Vec3::X + Vec3::Y,
                -Vec3::X + Vec3::Y,
            ],
            Vec3::ONE,
        );
        let glass = Model::from_meshes(m.bake(), 0);
        let pose = Affine3A::from_scale_rotation_translation(
            Vec3::new(0.97, 1.3, 0.13),
            bevy::math::Quat::from_rotation_y(0.71),
            Vec3::new(9.2, 3., 8.1),
        );
        let scene = District::index(vec![Instance::new(0, pose)], vec![glass]);
        let n = pose.transform_vector3(Vec3::Z).normalize();
        let o = pose.transform_point3(Vec3::new(0.05, -0.1, 0.)) + n * 3.;
        let ray = Ray::new(o, -n);
        let mat = Library::empty();
        let c = scene.hit(&mat, ray).unwrap();
        let s = scene.surface(ray, c);
        assert!((c.d - 3.).abs() < 1e-5);
        assert!(s.face.dot(n) > 0.999);
        assert_eq!(scene.sun(&mat, ray), 0.77);
        assert!(scene.hit(&mat, Ray::new(o, n)).is_none());
    }
}
