//! One strip of rings per limb. Vertices on adjacent faces are shared,
//! including through each bend, except for the seam in the bark UVs.
use super::*;
use bevy::{asset::RenderAssetUsages, mesh::Indices, render::render_resource::PrimitiveTopology};

#[derive(Default)]
pub(super) struct Wood {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    tangents: Vec<[f32; 4]>,
    uv: Vec<[f32; 2]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

impl Wood {
    pub(super) fn limb(&mut self, path: &[(Vec3, f32)], sides: usize, bark: Vec3) {
        let trunk = self.positions.is_empty();
        let mut grain = (path[1].0 - path[0].0).normalize().any_orthonormal_vector();
        let mut length = 0.;
        let pitch = if trunk {
            1.
        } else {
            (path[0].1 * TAU).max(0.16)
        };
        for (i, &(p, radius)) in path.iter().enumerate() {
            let (prev, r0) = path[i.saturating_sub(1)];
            let (next, r1) = path[(i + 1).min(path.len() - 1)];
            let axis = (next - prev).normalize();
            let taper = (r0 - r1) / next.distance(prev);
            length += p.distance(prev);
            // Transport the radial frame through the bends to avoid abrupt
            // rotations or pinched texture seams between consecutive rings.
            let side = axis.cross(grain).normalize();
            grain = side.cross(axis);
            let first = self.positions.len() as u32;
            let flare = if trunk {
                0.34 / (1. + length * 2.3)
            } else {
                0.027
            };
            let moss = (1. - length * 0.56).max(0.);
            for j in 0..=sides {
                let u = j as f32 / sides as f32;
                let a = TAU * (j % sides) as f32 / sides as f32;
                let (sn, cs) = (a + 0.17 * length).sin_cos();
                let radial = grain * cs + side * sn;
                let tangent = axis.cross(radial);
                let ridge = (a * 5.).cos() + 0.34 * (a * 3. + length).sin();
                let point = p + radial * radius * (1. + flare * ridge);
                let normal = (radial + axis * taper + tangent * flare * (5. * a).sin()).normalize();
                let mut tint = bark * (0.97 + ridge * 0.094 + normal.y * 0.27);
                if trunk {
                    let lichen = (0.64 + 0.38 * sn + 0.19 * ridge).clamp(0., 1.);
                    tint =
                        tint.lerp(ink(0x606134), moss * lichen * 0.86) * (1. - 0.49 * moss * moss);
                }
                self.positions.push(point.to_array());
                self.normals.push(normal.to_array());
                self.tangents
                    .push(axis.cross(normal).normalize().extend(-1.).to_array());
                self.colors.push(tint.extend(1.).to_array());
                self.uv.push([u * pitch, -length]);
                if i > 0 && j > 0 {
                    let b = first + j as u32;
                    let a = b - sides as u32 - 1;
                    self.indices
                        .extend_from_slice(&[a - 1, a, b, a - 1, b, b - 1]);
                }
            }
        }
    }

    pub(super) fn finish(self) -> Mesh {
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
