//! Low-frequency relief under the finer shading and parallax layers.
//! The PBR maps and the displaced lattice share the donor's coordinates.
use super::*;
use std::sync::LazyLock;

const DIM: usize = 1024;
static STONE: LazyLock<Vec<u8>> = LazyLock::new(|| {
    let bytes = include_bytes!("../../../assets/scans/stone_brick_wall_001_disp_1k.jpg");
    crate::world::surfaces::jpeg(bytes, DIM, DIM)
        .into_iter()
        .step_by(3)
        .collect()
});

fn elevation(uv: Vec2) -> f32 {
    let axis = |v: f32| (v.rem_euclid(1.) * DIM as f32) as usize % DIM;
    let k = axis(uv.y) * DIM + axis(uv.x);
    ((STONE[k] as f32 - 127.) / 44.).clamp(-1., 1.)
}

impl Canvas {
    /// A beveled stone with a continuous, recessed shoulder. Use one
    /// indexed lattice so the face cannot open cracks between samples.
    pub fn facing_stone(&mut self, p: Vec3, size: Vec2, key: u64, erosion: f32, paint: Tone) {
        const ACROSS: usize = 8;
        const ROWS: usize = 6;
        let w = size.x / ACROSS as f32;
        let h = size.y / ROWS as f32;
        let mut z = [[0.; ACROSS + 1]; ROWS + 1];
        let mut rng = Rng(key);
        let origin = vec2(rng.f(), rng.f());
        let uv = |x: usize, y: usize| origin + vec2(x as f32 * w, -(y as f32) * h) / 2.5;
        for (y, row) in z.iter_mut().enumerate() {
            for (x, v) in row.iter_mut().enumerate() {
                *v = if x == 0 || x == ACROSS || y == 0 || y == ROWS {
                    // The perimeter overlaps the backing bed. Receding
                    // mortar extends the broken bevel inwards.
                    -0.044
                } else {
                    let edge = x == 1 || x == ACROSS - 1 || y == 1 || y == ROWS - 1;
                    let height = elevation(uv(x, y));
                    let chip = if edge { rng.f().powi(4) } else { 0. };
                    0.007 * height - erosion * (chip * 0.023 + 0.012 * (-height).max(0.))
                };
            }
        }
        let b = &mut self.batches[Ashlar as usize];
        let base = b.positions.len() as u32;
        for y in 0..=ROWS {
            for x in 0..=ACROSS {
                let (left, right) = (x.saturating_sub(1), (x + 1).min(ACROSS));
                let (low, high) = (y.saturating_sub(1), (y + 1).min(ROWS));
                let dx = vec3(w * (right - left) as f32, 0., z[y][right] - z[y][left]);
                let dy = vec3(0., h * (high - low) as f32, z[high][x] - z[low][x]);
                let q = p + vec3(
                    w * x as f32 - size.x * 0.5,
                    h * y as f32 - size.y * 0.5,
                    z[y][x],
                );
                let normal = dx.cross(dy).normalize();
                let value = 1. + 8. * z[y][x] + 0.21 * normal.y.min(0.);
                b.vertex(
                    self.frame.transform_point3(q),
                    self.frame.transform_vector3(normal),
                    self.frame.transform_vector3(dx.normalize()),
                    uv(x, y),
                    paint * value,
                );
                if x < ACROSS && y < ROWS {
                    let i = base + (y * (ACROSS + 1) + x) as u32;
                    let above = i + ACROSS as u32 + 1;
                    b.indices
                        .extend_from_slice(&[i, i + 1, above + 1, i, above + 1, above]);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn displaced_faces_have_fixed_edges_and_lose_relief_to_erosion() {
        let panel = |wear| {
            let mut m = Canvas::default();
            m.facing_stone(Vec3::ZERO, vec2(0.57, 0.38), 611, wear, Vec3::ONE);
            let b = &m.batches[Ashlar as usize];
            assert_eq!(b.positions.len(), 63);
            assert_eq!(b.indices.len(), 8 * 6 * 6);
            for (n, t) in b.normals.iter().zip(&b.tangents) {
                let n = Vec3::from_array(*n);
                assert!(n.z > 0. && n.dot(Vec4::from_array(*t).truncate()).abs() < 0.0001);
            }
            b.positions.clone()
        };
        let old = panel(1.);
        let new = panel(0.);
        assert_ne!(old, new);
        for (a, b) in old.iter().zip(new) {
            assert!(a[2] <= b[2]);
            if b[2] == -0.044 {
                assert_eq!(*a, b);
            }
        }
    }
}
