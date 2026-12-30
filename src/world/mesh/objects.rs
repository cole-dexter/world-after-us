//! Only the bundled glTFs are read. Keep the artists' UV seams and
//! split normals. Each asset is decoded once across all block workers.
use super::*;
use bevy::mesh::VertexAttributeValues;
use serde_json::Value;
use std::sync::LazyLock;

macro_rules! object {
    ($name:literal) => {
        parts(
            include_bytes!(concat!(
                "../../../assets/scans/objects/",
                $name,
                "/",
                $name,
                "_1k.gltf"
            )),
            include_bytes!(concat!(
                "../../../assets/scans/objects/",
                $name,
                "/",
                $name,
                ".bin"
            )),
        )
    };
}
static TYRE: LazyLock<Vec<Part>> = LazyLock::new(|| object!("old_tyre"));
static BRANCHES: LazyLock<Vec<Part>> = LazyLock::new(|| object!("dry_branches_medium_01"));

/// Each commercial prop occupies one quadrant of a shared texture atlas.
#[derive(Clone, Copy)]
#[repr(usize)]
pub enum Fitting {
    Croissant,
    Cake,
    Cabinet,
    Table,
}
static STOCK: LazyLock<[Part; 4]> = LazyLock::new(|| {
    let mut props = [
        object!("croissant").pop().unwrap(),
        object!("carrot_cake").pop().unwrap(),
        object!("Shelf_01").pop().unwrap(),
        object!("WoodenTable_01").pop().unwrap(),
    ];
    for (slot, part) in props.iter_mut().enumerate() {
        let offset = vec2((slot % 2) as f32, (slot / 2) as f32);
        for uv in &mut part.uv {
            *uv = ((Vec2::from_array(*uv) + offset) * 0.5).to_array();
        }
    }
    props
});

struct Part {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    tangents: Vec<[f32; 4]>,
    uv: Vec<[f32; 2]>,
    indices: Vec<u16>,
    floor: f32,
}

// Each source has one unskinned, indexed primitive per mesh. No external
// paths or user input. Node translations only lay out the collection for
// preview. The simulation supplies positions in the district.
fn parts(metadata: &[u8], binary: &[u8]) -> Vec<Part> {
    let gltf: Value = serde_json::from_slice(metadata).expect("embedded glTF");
    let index = |v: &Value| v.as_u64().unwrap() as usize;
    assert_eq!(index(&gltf["buffers"][0]["byteLength"]), binary.len());
    let attribute = |id: &Value, kind: &str, component: u32, stride: usize| {
        let a = &gltf["accessors"][index(id)];
        let view = &gltf["bufferViews"][index(&a["bufferView"])];
        assert_eq!(a["type"], kind);
        assert_eq!(a["componentType"], component);
        assert_eq!(view["buffer"], 0);
        assert!(view["byteStride"].is_null() && a["byteOffset"].as_u64().unwrap_or(0) == 0);
        let start = index(&view["byteOffset"]);
        let size = index(&view["byteLength"]);
        assert_eq!(size, index(&a["count"]) * stride);
        &binary[start..start + size]
    };
    fn floats<const N: usize>(data: &[u8]) -> Vec<[f32; N]> {
        data.as_chunks::<4>()
            .0
            .as_chunks::<N>()
            .0
            .iter()
            .map(|p| std::array::from_fn(|i| f32::from_le_bytes(p[i])))
            .collect()
    }
    gltf["meshes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| {
            let prim = &item["primitives"][0];
            let attr = &prim["attributes"];
            let positions = floats::<3>(attribute(&attr["POSITION"], "VEC3", 5126, 12));
            let normals = floats::<3>(attribute(&attr["NORMAL"], "VEC3", 5126, 12));
            let uv = floats::<2>(attribute(&attr["TEXCOORD_0"], "VEC2", 5126, 8));
            let indices: Vec<u16> = attribute(&prim["indices"], "SCALAR", 5123, 2)
                .as_chunks::<2>()
                .0
                .iter()
                .copied()
                .map(u16::from_le_bytes)
                .collect();
            assert_eq!(positions.len(), normals.len());
            assert_eq!(positions.len(), uv.len());
            assert!(indices.iter().all(|&i| usize::from(i) < positions.len()));
            let mut mesh = Mesh::new(
                PrimitiveTopology::TriangleList,
                RenderAssetUsages::MAIN_WORLD,
            )
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions.clone())
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals.clone())
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv.clone())
            .with_inserted_indices(Indices::U16(indices.clone()));
            mesh.generate_tangents().expect("scan tangent space");
            let Some(VertexAttributeValues::Float32x4(tangents)) =
                mesh.attribute(Mesh::ATTRIBUTE_TANGENT)
            else {
                unreachable!()
            };
            let floor = positions.iter().map(|p| p[1]).fold(f32::INFINITY, f32::min);
            Part {
                positions,
                normals,
                uv,
                indices,
                tangents: tangents.clone(),
                floor,
            }
        })
        .collect()
}

impl Canvas {
    fn object(&mut self, kind: Finish, part: &Part, origin: Vec3, scale: Vec3, shade: f32) {
        let batch = &mut self.batches[kind as usize];
        let base = batch.positions.len() as u32;
        let color = Vec3::splat(shade).extend(1.).to_array();
        for i in 0..part.positions.len() {
            let p = origin + Vec3::from_array(part.positions[i]) * scale;
            let n = Vec3::from_array(part.normals[i]) / scale;
            let t = Vec4::from_array(part.tangents[i]);
            let tangent = self
                .frame
                .transform_vector3(t.truncate() * scale)
                .normalize_or_zero();
            batch
                .positions
                .push(self.frame.transform_point3(p).to_array());
            batch.normals.push(
                self.frame
                    .transform_vector3(n)
                    .normalize_or_zero()
                    .to_array(),
            );
            batch.tangents.push(tangent.extend(t.w).to_array());
            batch.uv.push(part.uv[i]);
            batch.colors.push(color);
        }
        batch
            .indices
            .extend(part.indices.iter().map(|&i| base + u32::from(i)));
    }

    /// Place the lowest vertex on a local horizontal surface. Only the
    /// display bays nearest the observer request these meshes.
    pub fn fitting(&mut self, kind: Fitting, at: Vec3, yaw: f32, scale: Vec3, value: f32) {
        let part = &STOCK[kind as usize];
        self.local(at, Quat::from_rotation_y(yaw), |m| {
            m.object(
                Stock,
                part,
                Vec3::NEG_Y * part.floor * scale.y,
                scale,
                value,
            );
        });
    }

    /// The donor tyre has a 600 mm outside diameter and a 165 mm section.
    /// Its axle follows local Z. The rim and brake assembly are built to fit.
    pub fn tyre(&mut self, center: Vec3, radius: f32, width: f32, shade: f32, settle: f32) {
        let start = self.batches[Rubber as usize].positions.len();
        self.object(
            Rubber,
            &TYRE[0],
            center,
            vec3(radius / 0.3, radius / 0.3, width / 0.165),
            shade,
        );
        if settle <= 0. {
            return;
        }
        // Clip the loaded tread to the local support plane. Spread the
        // displaced rubber over the flanks, leaving the bead on the rim.
        // Each wheel is yawed but has an upright axle frame.
        let axle = self.frame.transform_point3(center);
        let axis = self.frame.transform_vector3(Vec3::Z);
        let floor = axle.y - radius + settle;
        let batch = &mut self.batches[Rubber as usize];
        for i in start..batch.positions.len() {
            let p = Vec3::from_array(batch.positions[i]);
            let compression = (floor - p.y).max(0.);
            if compression > 0. {
                let side = (p - axle).dot(axis) / (0.5 * width);
                let bulge = axis * (compression * side * 0.23);
                batch.positions[i] = (p.with_y(floor) + bulge).to_array();
                let n = Vec3::from_array(batch.normals[i]);
                let blend = (compression / 0.031).min(1.) * (-n.y).max(0.);
                batch.normals[i] = n.lerp(Vec3::NEG_Y, blend).normalize_or_zero().to_array();
            }
        }
    }

    /// Select a small subset of litter-rich cells. A persistent site key
    /// keeps position, shape and orientation stable across reloads.
    pub fn deadwood(&mut self, center: Vec3, key: u64, litter: f32, wet: f32) {
        let mut rng = Rng(key ^ 0x42af_335c);
        let threshold = rng.range(0.17, 7.5);
        if litter <= threshold {
            return;
        }
        let part = &BRANCHES[(district::hash(key ^ 739) % 3) as usize];
        let scale = rng.range(0.69, 1.26);
        let point = center + rng.dir() * rng.range(0.52, 1.17);
        let yaw = rng.range(0., TAU);
        // Bury the lowest knots as the litter layer thins.
        let fraction = ((litter - threshold) * 8.).min(1.);
        let h = 0.024 - part.floor * scale * (2. * fraction - 1.);
        self.local(point, Quat::from_rotation_y(yaw), |m| {
            m.object(
                Deadwood,
                part,
                Vec3::Y * h,
                Vec3::splat(scale),
                1.05 - 0.37 * wet,
            );
            m.shade(Vec3::Y * 0.037, 0.42 * scale, 1.56 * scale, 0.64 * fraction);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn embedded_meshes_preserve_authored_uvs_and_tangent_spaces() {
        assert_eq!(TYRE.len(), 1);
        assert_eq!(BRANCHES.len(), 3);
        assert_eq!(TYRE[0].indices.len() / 3, 2880);
        assert_eq!(
            BRANCHES.iter().map(|p| p.indices.len() / 3).sum::<usize>(),
            16803
        );
        for part in TYRE.iter().chain(BRANCHES.iter()) {
            assert!(part.uv.iter().flatten().all(|v| v.is_finite()));
            assert!(
                part.tangents
                    .iter()
                    .all(|t| t.iter().all(|v| v.is_finite()) && t[3].abs() == 1.)
            );
            assert!(part.positions.iter().flatten().all(|p| p.abs() < 1.));
            assert!(part.floor < 0.);
        }
    }
    #[test]
    fn shop_fittings_share_a_batch_and_land_on_their_supports() {
        use Fitting::*;
        let mut m = Canvas::default();
        for (slot, kind) in [Croissant, Cake, Cabinet, Table].into_iter().enumerate() {
            let start = m.batches[Stock as usize].positions.len();
            m.fitting(kind, Vec3::Y * 0.56, 0.64, vec3(1., 1.25, 0.93), 1.);
            let b = &m.batches[Stock as usize];
            let floor = b.positions[start..]
                .iter()
                .map(|p| p[1])
                .fold(f32::INFINITY, f32::min);
            assert!((floor - 0.56).abs() < 1e-5);
            assert!(
                b.uv[start..].iter().all(
                    |uv| ((uv[0] * 2.) as usize, (uv[1] * 2.) as usize) == (slot % 2, slot / 2)
                )
            );
            assert!(b.tangents[start..].iter().flatten().all(|v| v.is_finite()));
        }
        assert_eq!(m.bake().len(), 1);
    }

    #[test]
    fn branch_placement_depends_on_litter_and_is_bounded() {
        let count = |amount| {
            let mut m = Canvas::default();
            for key in 0..128 {
                m.deadwood(Vec3::ZERO, key, amount, 0.45);
            }
            m.batches[Deadwood as usize].positions.len()
        };
        assert_eq!(count(0.), 0);
        let full = count(1.);
        assert!(full > 0 && full < 128 * 4252 / 4);
        assert_eq!(count(1.), full);
    }
}
