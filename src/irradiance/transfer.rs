//! A two-pass diffuse exchange on the live district height field. Reflectance
//! comes from the same facade palette as the visible walls. The GPU samples
//! radiance at four heights and supplies the final receiver colour and normal.
use super::*;

const HEIGHT: [f32; 4] = [0.2, 4., 10., 18.];
const SPOKES: [(i32, i32); 8] = [
    (1, 0),
    (1, 1),
    (0, 1),
    (-1, 1),
    (-1, 0),
    (-1, -1),
    (0, -1),
    (1, -1),
];

fn neighbor(i: usize, dx: i32, dz: i32) -> Option<usize> {
    let x = (i % W) as i32 + dx;
    let z = (i / W) as i32 + dz;
    ((0..W as i32).contains(&x) && (0..H as i32).contains(&z)).then(|| z as usize * W + x as usize)
}

// Trace toward the solar disk. Opaque construction cuts the direct path.
// Partial crown transmission compounds where crowns overlap.
fn beam(grid: &[Column], i: usize, h: f32, sun: Vec3) -> f32 {
    if sun.y <= 0. {
        return 0.;
    }
    let d = sun * (CELL_M / sun.x.abs().max(sun.z.abs()).max(0.001));
    let mut through = 1.;
    for j in 1..=17 {
        let p = d * j as f32;
        let y = h + p.y;
        if y > 32. {
            break;
        }
        let Some(k) = neighbor(
            i,
            (p.x / CELL_M).round() as i32,
            (p.z / CELL_M).round() as i32,
        ) else {
            break;
        };
        let c = grid[k];
        if c.roof > y {
            return 0.;
        }
        if c.crown > y && y > c.crown * 0.18 {
            through *= 1. - interception(c);
        }
    }
    through
}

fn interception(c: Column) -> f32 {
    // The remaining skeletal branches still intercept a little light.
    0.11 + c.foliage * 0.59
}

fn rgb(data: &mut Vec<u8>, v: Vec3, a: f32) {
    data.extend(
        v.extend(a)
            .clamp(Vec4::ZERO, Vec4::ONE)
            .to_array()
            .map(|x| (x * 255.).round() as u8),
    );
}

pub(super) fn bake(session: &Session, grid: &[Column], pixels: &mut Vec<u8>) {
    let state = &session.snapshot;
    // Deterministic time bins, independent of the camera, refresh rate or seek path.
    let w = state.climate.weather(state.seed, session.shown / 900 * 900);
    let sun = Vec3::from_array(district::solar_direction(w.hour, w.declination));
    let warm = (1. - sun.y.max(0.) * 2.2).max(0.);
    let key = Vec3::new(1., 0.86, 0.67).lerp(Vec3::new(1., 0.44, 0.18), warm)
        * (w.daylight * (1. - w.cloud.powi(2)) * sun.y.clamp(0., 0.16) * 6.25);
    let mut soil = Vec::with_capacity(grid.len());
    for (i, c) in grid.iter().enumerate() {
        let site = &session.map.sites[i];
        let cell = &session.water()[i];
        let cover = (cell.grass + cell.scrub * 0.8).min(1.);
        let mut a = if site.surface.road() {
            Vec3::splat(0.105)
        } else {
            Vec3::new(0.31, 0.27, 0.21)
        };
        a = a.lerp(Vec3::new(0.11, 0.18, 0.052), cover);
        a *= 1. - 0.48 * cell.wet;
        a = a.lerp(Vec3::new(0.75, 0.81, 0.85), (cell.snow / 18.).min(1.));
        soil.push(a);
        if c.crown > c.roof {
            rgb(pixels, c.leaf_colour, c.foliage);
        } else {
            rgb(pixels, c.paint, cover);
        }
    }
    // First angular moment of incoming radiance. A wall facing a sunlit
    // facade sees more reflected light than its sheltered reverse.
    let mut moments = Vec::with_capacity(4 * grid.len());
    let luma = Vec3::new(0.2126, 0.7152, 0.0722);
    let mut first = vec![Vec3::ZERO; grid.len()];
    let mut pass = vec![0.; grid.len()];
    let mut ground = vec![Vec3::ZERO; grid.len()];
    for h in HEIGHT {
        for (i, c) in grid.iter().enumerate() {
            pass[i] = beam(grid, i, h, sun);
            if h == HEIGHT[0] {
                ground[i] = soil[i]
                    * pass[i]
                    * sun.y.max(0.)
                    * if c.crown > 0. {
                        1. - interception(*c)
                    } else {
                        1.
                    };
            }
        }
        for (i, energy) in first.iter_mut().enumerate() {
            // Near-field ground reflection seen by vertical and downward faces.
            let mut gathered = ground[i] * (0.34 / (1. + h * 0.16));
            let mut moment = Vec3::NEG_Y * gathered.dot(luma);
            for (dx, dz) in SPOKES {
                let direction = Vec3::new(dx as f32, 0., dz as f32).normalize();
                let facing = (-sun.dot(direction)).max(0.);
                if facing <= 0. {
                    continue;
                }
                let mut outside = i;
                for k in 1..=6 {
                    let Some(j) = neighbor(i, dx * k, dz * k) else {
                        break;
                    };
                    let hit = grid[j];
                    let extent = hit.roof.max(hit.crown);
                    if extent > h {
                        // A taller, closer wall subtends a larger solid angle.
                        let separation =
                            CELL_M * (k as f32 - 0.5) * ((dx * dx + dz * dz) as f32).sqrt();
                        let ratio = (extent - h) / separation;
                        let form = ratio / (1. + ratio * ratio).sqrt();
                        let material = if hit.crown > hit.roof {
                            hit.leaf_colour * interception(hit)
                        } else {
                            hit.paint
                        };
                        let contribution = material * (0.125 * form * facing * pass[outside]);
                        let axis = (direction + Vec3::Y * (0.45 * ratio).min(1.5)).normalize();
                        moment += axis * contribution.dot(luma);
                        gathered += contribution;
                        break;
                    }
                    outside = j;
                }
            }
            *energy = gathered;
            moments.push(moment / (0.002 + gathered.dot(luma)));
        }
        for (i, c) in grid.iter().enumerate() {
            let mut exchange = Vec3::ZERO;
            for (dx, dz) in SPOKES {
                if let Some(j) = neighbor(i, dx, dz) {
                    let reflectance = if grid[j].roof > h {
                        grid[j].paint
                    } else {
                        soil[j]
                    };
                    exchange += reflectance * first[j] * 0.085;
                }
            }
            let interior = if c.roof > h { 0.35 } else { 1. };
            // Four times gain on storage to preserve dim coloured returns.
            rgb(
                pixels,
                (first[i] + exchange) * key * (4. * interior),
                pass[i],
            );
        }
    }
    for m in moments {
        rgb(pixels, m * 0.5 + Vec3::splat(0.5), m.length());
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn beam_responds_to_orientation_crown_and_removed_roof() {
        let mut grid = vec![Column::default(); W * H];
        let i = H / 2 * W + W / 2;
        let sun = Vec3::new(1., 0.6, 0.).normalize();
        grid[i + 1].roof = 6.;
        assert_eq!(beam(&grid, i, 0.2, sun), 0.);
        assert_eq!(beam(&grid, i, 7., sun), 1.);
        grid[i + 1].roof = 0.;
        grid[i + 1].crown = 7.;
        let dormant = beam(&grid, i, 0.2, sun);
        grid[i + 1].foliage = 1.;
        let summer = beam(&grid, i, 0.2, sun);
        assert!(summer > 0. && summer < dormant && dormant < 1.);
        grid[i + 1].crown = 0.;
        assert_eq!(beam(&grid, i, 0.2, sun), 1.);
    }
}
