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
            // Thin twigs terminate in a single tip. A zero-radius ring would
            // duplicate the same position and add a degenerate face per side.
            if radius == 0. {
                debug_assert!(i > 0 && i + 1 == path.len());
                let tip = self.positions.len() as u32;
                self.positions.push(p.to_array());
                self.normals.push(axis.to_array());
                self.tangents
                    .push(axis.any_orthonormal_vector().extend(-1.).to_array());
                self.uv.push([0.5 * pitch, -length]);
                self.colors.push(bark.extend(1.).to_array());
                for j in 0..sides as u32 {
                    let base = tip - sides as u32 - 1 + j;
                    self.indices.extend_from_slice(&[base, base + 1, tip]);
                }
                return;
            }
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

    /// Terminal extension and lateral buds, in metres on the full-size
    /// prototype. Oak forks at a crooked elbow, maple has opposing buds,
    /// birch tips arch over and willow shoots turn down under their weight.
    pub(super) fn shoot(
        &mut self,
        start: Vec3,
        heading: Vec3,
        variety: usize,
        laterals: usize,
        rng: &mut Rng,
    ) {
        // Length, initial inclination bias, final inclination bias,
        // horizontal bend, branch divergence, younger bark colour.
        let (reach, rise, turn, bend, fork, bark) = match variety {
            0 => (1.05, 0.17, 0.38, 0.51, 0.87, 0x614735),
            1 => (1.19, 0.24, 0.53, 0.20, 0.68, 0x734636),
            2 => (0.86, 0.04, 0.31, 0.09, 0.81, 0x51422e),
            3 => (0.95, 0.24, -0.49, 0.23, 0.61, 0x654137),
            4 => (1.56, -0.54, -2.3, 0.16, 0.37, 0x746134),
            _ => return,
        };
        let side = Vec3::Y.cross(heading).try_normalize().unwrap_or(Vec3::X)
            * if rng.f() < 0.5 { -1. } else { 1. };
        let length = reach * rng.range(0.69, 1.16);
        let kink = side * bend * rng.range(0.63, 1.16);
        let first = (heading + kink + Vec3::Y * (rise + rng.range(-0.17, 0.17))).normalize();
        let last = (heading - kink + Vec3::Y * (turn + rng.range(-0.18, 0.18))).normalize();
        let joint = start + first * length * 0.46;
        let tip = joint + last * length * 0.54;
        let tone = ink(bark) * rng.range(0.77, 1.03);
        self.limb(&[(start, 0.012), (joint, 0.007), (tip, 0.)], 3, tone);
        let plane = (side + last.cross(side) * rng.range(-0.7, 0.7)).normalize();
        for i in 0..laterals {
            let sign = if i == 0 { 1. } else { -1. };
            let bud = if i == 0 || variety == 1 {
                joint
            } else {
                start.lerp(joint, rng.range(0.33, 0.76))
            };
            let aim = (last + plane * (sign * fork) + Vec3::Y * rng.range(-0.19, 0.17)).normalize();
            let end = bud + aim * length * rng.range(0.32, 0.63);
            self.limb(&[(bud, 0.006), (end, 0.)], 3, tone);
            if i == 0 {
                // Retain an actual second-order twig under each spray when
                // the seasonal leaf threshold strips the atlas in winter.
                let fork = bud.lerp(end, rng.range(0.44, 0.69));
                let pitch = match variety {
                    1 => 0.57,
                    2 => 0.28,
                    3 => -0.43,
                    4 => -0.94,
                    _ => rng.range(-0.49, 0.64),
                };
                let direction = (last - plane * 0.31 + Vec3::Y * pitch).normalize();
                let spur = fork + direction * length * rng.range(0.16, 0.34);
                self.limb(&[(fork, 0.0038), (spur, 0.)], 3, tone * 1.18);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shoot_and_winter_spur_taper_without_duplicate_cap_faces_or_lod_jumps() {
        for species in 0..SPECIES {
            for seed in 1..=12 {
                let origin = Vec3::X;
                let mut wood = Wood::default();
                let mut coarse = Wood::default();
                wood.shoot(origin, Vec3::Z, species, 2, &mut Rng(seed));
                coarse.shoot(origin, Vec3::Z, species, 1, &mut Rng(seed));
                assert_eq!(wood.positions.len(), 24);
                assert!(wood.positions.starts_with(&coarse.positions));
                assert!(wood.indices.starts_with(&coarse.indices));
                for triangle in wood.indices.as_chunks::<3>().0 {
                    let at = |i: usize| Vec3::from_array(wood.positions[triangle[i] as usize]);
                    let normal = (at(1) - at(0)).cross(at(2) - at(0));
                    assert!(normal.length_squared() > 1e-12);
                }
                let apex = Vec3::from_array(wood.positions[8]);
                if species == 4 {
                    assert!(apex.y < 0.);
                } else if species == 1 {
                    assert!(apex.y > 0.);
                }
            }
        }
    }
}
