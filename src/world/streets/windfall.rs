//! Fresh autumn litter. These are visual samples of what fell recently,
//! distinct from the persistent humus and sediment in each catchment.
use super::*;
use crate::world::botany;
use district::{HALF_X, HALF_Z, Species};

const NEAR: usize = 960;
const MIDDLE: usize = 168;
const GRATES: usize = 192;

/// The two sides share a raised midrib. Broader leaves have a pair of
/// lobes and a short stalk. Use the existing untextured matte batch.
fn blade(m: &mut Canvas, p: Vec3, kind: Species, wet: f32, rng: &mut Rng, near: bool) {
    let (hue, width, length) = match kind {
        Species::Oak => (0xb6692f, 0.53, 0.092),
        Species::Maple => (0xce5322, 0.86, 0.081),
        Species::Birch => (0xe5ac38, 0.67, 0.057),
        Species::Willow => (0xb29b44, 0.21, 0.079),
        Species::Pine => return,
    };
    let tint = ink(hue).lerp(ink(0x623b21), rng.range(0.03, 0.66))
        * rng.range(0.66, 1.18)
        * (1. - 0.44 * wet);
    let d = rng.dir() * length * rng.range(0.71, 1.22);
    let edge = Vec3::Y.cross(d) * width;
    let stem = p - d;
    let tip = p + d + Vec3::Y * rng.range(0.001, 0.014);
    let ridge = p + Vec3::Y * rng.range(0.004, 0.016);
    let broad = matches!(kind, Species::Oak | Species::Maple);
    for side in [-1., 1.] {
        let q = p + edge * side + d * rng.range(-0.31, 0.03);
        let tint = tint * if side < 0. { 0.71 } else { 1. };
        let (a, b) = if side > 0. { (stem, tip) } else { (tip, stem) };
        m.gradient(
            Sign,
            [ridge, b, q, a],
            [tint * 1.24, tint * 0.9, tint, tint * 0.63],
        );
        if near && broad {
            let lobe = q + d * 0.78 + Vec3::Y * 0.009;
            let (a, b) = if side > 0. { (tip, q) } else { (q, tip) };
            m.tri(Sign, a, lobe, b, tint * 0.79);
        }
    }
    if near && broad {
        m.tri(
            Sign,
            stem - d * 0.38,
            stem - edge * 0.06,
            stem + edge * 0.06,
            tint * 0.46,
        );
    }
}

// Align deposits to the actual street section. The same half-step used
// by the paving mesh follows root uplift and the cover of old roadbed.
fn place(
    m: &mut Canvas,
    s: Scene,
    cells: &[district::Cell],
    origin: Vec2,
    p: Vec2,
    kind: Species,
    key: u64,
) {
    let extent = (p - origin).abs().max_element();
    if p.x.abs() >= HALF_X - 0.14 || p.y.abs() >= HALF_Z - 0.14 || (23.61..24.17).contains(&extent)
    {
        return;
    }
    let i = index(p.x, p.y);
    let site = s.map.sites[i];
    let cell = cells[i];
    let mut rng = Rng(key);
    if (!cell.exposed && site.lot.is_some()) || cell.snow >= rng.range(0.1, 22.) {
        return;
    }
    let base = crate::world::terrain::datum(s.map, s.state, p.x, p.y, site.surface.height())
        + lift(s, p.x, p.y);
    let mut delta = (p - Vec2::from_array(center(i))).abs();
    let local = (Vec2::from_array(center(i)) - origin).abs();
    if local.x >= local.y {
        delta = delta.yx();
    }
    let grate = site.drain
        && delta.x < 0.81
        && delta.y < 0.38
        && paving::visible(m, s, vec3(p.x, 0., p.y), 0.29);
    let offset = if grate {
        0.034
    } else if extent < 23.61 && extent > 20. && s.near() {
        0.019
    } else {
        0.009
    };
    let floating = if s.state.version >= 6 && !grate && cell.pool > 0.75 {
        0.011 + cell.pool * 0.001
    } else {
        0.
    };
    let y = base + f32::max(offset, floating) + rng.range(0., 0.009);
    blade(m, vec3(p.x, y, p.y), kind, cell.wet, &mut rng, s.near());
}

/// Draw material where runoff actually left it. Dry mass survives after
/// the source tree has gone. A smooth saturating count keeps individual
/// blades stable as water moves. Species of transported fragments is unknown.
pub(in crate::world) fn stored(m: &mut Canvas, s: Scene, cells: &[district::Cell]) {
    if s.far() {
        return;
    }
    let origin = Vec2::from_array(block_center(s.block));
    let chunk = &s.map.chunks[s.block];
    let weight = |kg: f32| kg / (0.39 + kg);
    let loose: f32 = chunk
        .iter()
        .map(|&i| weight(cells[i].cycle.leaves_kg))
        .sum();
    let trapped: f32 = chunk.iter().map(|&i| weight(cells[i].cycle.grate_kg)).sum();
    if loose + trapped == 0. {
        return;
    }
    let rate = if s.near() {
        (NEAR as f32 / loose.max(1.)).min(128.)
    } else {
        (MIDDLE as f32 / loose.max(1.)).min(22.)
    };
    let bars = if s.near() {
        GRATES as f32 / trapped.max(1.)
    } else {
        0.
    };
    for &i in chunk {
        let c = &cells[i];
        let site = s.map.sites[i];
        let pos = Vec2::from_array(center(i));
        let axis = (pos - origin).abs();
        for grate in [false, true] {
            let count = if grate {
                bars * weight(c.cycle.grate_kg)
            } else {
                rate * weight(c.cycle.leaves_kg)
            };
            if count < 1. || (grate && !paving::visible(m, s, vec3(pos.x, 0., pos.y), 0.29)) {
                continue;
            }
            for j in 0..count as u64 {
                let key = hash(site.key ^ (j + if grate { 3730 } else { 13931 }));
                let mut rng = Rng(key);
                let delta = if grate {
                    let side = if sample(site.key ^ 824) < 0.5 {
                        -1.
                    } else {
                        1.
                    };
                    let v = vec2(rng.range(-0.72, 0.72), side * rng.range(-0.22, 0.43));
                    if axis.x >= axis.y { v.yx() } else { v }
                } else {
                    let mut patch = Rng(hash(site.key ^ (j % 6 + 119)));
                    vec2(
                        patch.range(-1.23, 1.23) + rng.range(-0.59, 0.59),
                        patch.range(-1.15, 1.15) + rng.range(-0.64, 0.64),
                    )
                };
                let species = if !grate && c.tree > 0. && c.species(&site) != Species::Pine {
                    c.species(&site)
                } else {
                    [
                        Species::Oak,
                        Species::Birch,
                        Species::Willow,
                        Species::Maple,
                    ][(key % 4) as usize]
                };
                place(m, s, cells, origin, pos + delta, species, hash(key));
            }
        }
    }
}

pub(super) fn build(m: &mut Canvas, s: Scene) {
    // The new model supplies a storm-resolved overlay instead.
    if s.far() || s.state.version >= 6 {
        return;
    }
    let seasons = crate::exposure::mesh_canopy(s.state);
    let supply = seasons.map(|phase| (phase.fall * 1.6).clamp(0., 1.).sqrt());
    if !supply.iter().any(|v| *v > 0.) {
        return;
    }
    scatter(m, s, supply);
}

fn scatter(m: &mut Canvas, s: Scene, supply: [f32; 5]) {
    let chunk = &s.map.chunks[s.block];
    let origin = Vec2::from_array(block_center(s.block));
    let mut crowns = chunk
        .iter()
        .filter_map(|&i| {
            let site = s.map.sites[i];
            let c = s.state.cells[i];
            let kind = c.species(&site);
            if c.tree < 0.1 || kind == Species::Pine {
                return None;
            }
            let amount = supply[kind as usize] * (c.tree * 2.2).min(1.);
            let seed = site.key ^ (u64::from(c.cohort.generation.saturating_sub(1)) * 4553);
            Some((botany::root(i, site).xz(), kind, amount, seed))
        })
        .collect::<Vec<_>>();
    if crowns.is_empty() {
        return;
    }
    let budget = if s.near() { NEAR } else { MIDDLE };
    if crowns.len() > budget {
        crowns.sort_unstable_by_key(|v| v.3);
        crowns.truncate(budget);
    }
    let drains = chunk.iter().copied().filter(|&i| s.map.sites[i].drain);
    let grate_budget = GRATES / drains.clone().count().max(1);
    let limit = (budget / crowns.len()).min(160);
    for &(root, kind, amount, seed) in &crowns {
        let count = (limit as f32 * amount).round() as usize;
        let local = root - origin;
        let axis = usize::from(local.y.abs() > local.x.abs());
        let kerb = local[axis].abs() > 18. && local[axis].abs() < 27.;
        // Each source has several stable pockets. New leaves collect in
        // the same pockets through the fall, biased toward the prevailing
        // easterly drift. The kerb catches a narrower, denser strip.
        let pockets = if s.near() { 7 } else { 3 };
        for j in 0..count {
            let k = j % pockets;
            let mut patch = Rng(hash(seed ^ (195 + k as u64)));
            let key = hash(seed ^ (7631 + j as u64));
            let mut rng = Rng(key);
            let mut p =
                root + patch.dir().xz() * patch.range(0.81, 3.63) + Vec2::X * patch.range(0.2, 2.5);
            p += rng.dir().xz() * rng.range(0.02, 1.14) * vec2(1.12, 0.58);
            if kerb && k.is_multiple_of(3) {
                p[axis] = origin[axis] + local[axis].signum() * (24.18 + 0.69 * rng.f().powi(2));
            }
            if (p - origin).abs().max_element() < 30. {
                place(m, s, &s.state.cells, origin, p, kind, hash(key));
            }
        }
    }
    if !s.near() {
        return;
    }
    // A grate can trap washed leaves from a nearby tree. Do not add
    // them to the model's clog state a second time.
    for i in drains {
        let p = Vec2::from_array(center(i));
        if !paving::visible(m, s, vec3(p.x, 0., p.y), 0.29) {
            continue;
        }
        let source = crowns
            .iter()
            .map(|&(q, kind, amount, _)| {
                let weight = amount * (1. - p.distance(q) / 13.).max(0.);
                (kind, weight)
            })
            .max_by(|a, b| a.1.total_cmp(&b.1));
        let Some((kind, weight)) = source else {
            continue;
        };
        let catch = weight * (1. + s.state.cells[i].clog);
        let seed = s.map.sites[i].key;
        let edge = if sample(seed ^ 866) < 0.5 { -1. } else { 1. };
        for j in 0..(grate_budget as f32 * catch.min(1.)).round() as usize {
            let key = hash(seed ^ (735 + j as u64));
            let mut rng = Rng(key);
            let mut delta = vec2(rng.range(-0.72, 0.72), edge * rng.range(0.23, 0.48));
            if (p - origin).x.abs() >= (p - origin).y.abs() {
                delta = delta.yx();
            }
            place(m, s, &s.state.cells, origin, p + delta, kind, hash(key));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Detail;
    use bevy::mesh::VertexAttributeValues;
    use district::{DEFAULT_SEED, District, Snapshot};

    fn vertices(s: Scene) -> Vec<[f32; 3]> {
        let mut canvas = Canvas::default();
        scatter(&mut canvas, s, [1.; 5]);
        let mut batches = canvas.bake();
        if let Some((finish, mesh)) = batches.pop() {
            assert_eq!(finish, Sign);
            assert!(batches.is_empty());
            let Some(VertexAttributeValues::Float32x3(p)) =
                mesh.attribute(Mesh::ATTRIBUTE_POSITION)
            else {
                panic!("expected positions")
            };
            for tri in mesh
                .indices()
                .unwrap()
                .iter()
                .collect::<Vec<_>>()
                .as_chunks::<3>()
                .0
            {
                let [a, b, c] = [tri[0], tri[1], tri[2]].map(|i| Vec3::from_array(p[i]));
                assert!((b - a).cross(c - a).y > 0.);
            }
            p.clone()
        } else {
            vec![]
        }
    }

    #[test]
    fn transported_leaves_follow_grate_storage_without_a_live_tree() {
        let map = District::new(DEFAULT_SEED);
        let state = Snapshot::fresh(&map);
        let mut water = state.cells.clone();
        for c in &mut water {
            c.tree = 0.;
            c.cycle = Default::default();
        }
        let i = index(116., 2.);
        assert!(map.sites[i].drain);
        let block = district::block_at(116., 2.);
        let count = |cells: &[district::Cell]| {
            let mut m = Canvas::default();
            stored(
                &mut m,
                Scene {
                    state: &state,
                    map: &map,
                    block,
                    detail: Detail::Near,
                },
                cells,
            );
            m.bake()
                .into_iter()
                .map(|(_, mesh)| mesh.count_vertices())
                .sum::<usize>()
        };
        assert_eq!(count(&water), 0);
        water[i].cycle.grate_kg = 1.5;
        let heavy = count(&water);
        assert!(heavy > 0 && heavy <= 17 * GRATES);
        water[i].cycle.grate_kg = 0.04;
        assert!(count(&water) < heavy);
        water[i].cycle.grate_kg = 0.;
        assert_eq!(count(&water), 0);
    }

    #[test]
    fn reloading_late_in_a_tick_preserves_the_drift() {
        let map = District::new(DEFAULT_SEED);
        let mut state = Snapshot::fresh(&map);
        let i = index(8., 10.);
        for c in &mut state.cells {
            c.tree = 0.;
        }
        state.cells[i].tree = 0.7;
        state.cells[i].cohort.species = Species::Maple;
        state.cells[i].cohort.generation = 1;
        state.version = 5;
        let count = |state: &Snapshot| {
            let mut m = Canvas::default();
            build(
                &mut m,
                Scene {
                    map: &map,
                    state,
                    block: district::block_at(8., 10.),
                    detail: Detail::Near,
                },
            );
            m.bake()
                .into_iter()
                .map(|(_, mesh)| mesh.count_vertices())
                .sum::<usize>()
        };
        assert_eq!(count(&state), 0);
        state.seconds = 130 * district::DAY;
        let n = count(&state);
        assert!(n > 0);
        state.seconds += district::STEP - 1;
        assert_eq!(n, count(&state));
        state.seconds += 1;
        assert!(count(&state) > n);
    }

    #[test]
    fn dense_forest_has_one_bounded_batch_and_snow_hides_the_leaves() {
        let map = District::new(DEFAULT_SEED);
        let mut state = Snapshot::fresh(&map);
        for c in &mut state.cells {
            c.tree = 0.62;
            c.cohort.species = Species::Maple;
            c.cohort.generation = 1;
        }
        let near = Scene {
            block: 9,
            detail: Detail::Near,
            map: &map,
            state: &state,
        };
        let p = vertices(near);
        assert!(!p.is_empty() && p.len() <= 17 * (NEAR + GRATES));
        let q = vertices(Scene {
            detail: Detail::Middle,
            ..near
        });
        assert!(!q.is_empty() && q.len() <= 8 * MIDDLE);
        for c in &mut state.cells {
            c.snow = 40.;
        }
        assert!(
            vertices(Scene {
                block: 9,
                detail: Detail::Near,
                map: &map,
                state: &state
            })
            .is_empty()
        );
    }

    #[test]
    fn seasonal_drifts_need_a_deciduous_source_and_follow_the_ground() {
        let map = District::new(DEFAULT_SEED);
        let mut state = Snapshot::fresh(&map);
        let i = index(8., 10.);
        let block = district::block_at(8., 10.);
        for c in &mut state.cells {
            c.tree = 0.;
        }
        state.cells[i].tree = 0.5;
        state.cells[i].cohort.generation = 1;
        state.cells[i].cohort.species = Species::Pine;
        let sample = |state: &Snapshot| {
            vertices(Scene {
                block,
                detail: Detail::Near,
                map: &map,
                state,
            })
        };
        assert!(sample(&state).is_empty());
        state.cells[i].cohort.species = Species::Birch;
        let flat = sample(&state);
        assert!(!flat.is_empty());
        assert_eq!(flat, sample(&state));
        for b in &mut state.land.bed {
            b.rise_m += 0.2;
        }
        let raised = sample(&state);
        assert_eq!(raised.len(), flat.len());
        for (p, q) in raised.iter().zip(flat) {
            assert!((p[1] - q[1] - 0.2).abs() < 0.00001);
        }
    }
}
