//! Tidal turf. Each site owns a stable set of rooting points. Expanding
//! low and high marsh recruit from opposite ends of one ranking, so they
//! can share the same mudflat without putting two clumps on one point.
//! Foliage is a seasonal proxy. All persistent cover is owned by district.
use super::*;

#[derive(Clone, Copy)]
struct Culm {
    height: f32,
    green: f32,
    flowering: f32,
    lean: f32,
}

fn ramp(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn culm(tall: bool, flooded: f32, day: f32, vigour: f32) -> Culm {
    // Annual shoots elongate later than green-up. In winter the old culms
    // stand as straw, lodging progressively until new growth overtakes them.
    let start = if tall { 105. } else { 90. };
    let flush = ramp(start, start + 54., day);
    let elongation = ramp(start + 5., start + 115., day);
    let brown = ramp(235., 305., day);
    let straw = if day < 180. {
        0.74 - 0.43 * ramp(0., start + 38., day)
    } else {
        1. - 0.26 * ramp(285., 360., day)
    };
    let standing = if day < 180. {
        straw.max(elongation)
    } else {
        elongation * straw
    };
    // Frequent inundation favours tall smooth cordgrass along creeks,
    // but deep, prolonged submergence suppresses its shoots too.
    let h = if tall {
        let bank = ramp(0., 0.31, flooded) * (1. - ramp(0.48, 0.96, flooded));
        1.08 + 0.59 * bank + 0.33 * vigour
    } else {
        0.32 + 0.28 * vigour - 0.12 * ramp(0.05, 0.38, flooded)
    };
    let green = flush * (1. - brown);
    Culm {
        height: h * standing,
        green,
        flowering: ramp(192., 228., day) * (1. - ramp(268., 344., day)),
        lean: if tall { 0.12 } else { 0.53 } + 0.32 * (1. - green) + flooded * 0.28,
    }
}

/// Integrated colour beneath the individual shoots. Distant meshes
/// retain the same seasonal signal even below a pixel per blade.
pub(in crate::world) fn thatch(turf: district::Marsh, day: f32) -> Tone {
    let straw = ink(0xad864c);
    let growing = |tall, tone| straw.lerp(ink(tone), culm(tall, turf.hydroperiod, day, 0.5).green);
    growing(false, 0xa8ab52).lerp(growing(true, 0x779143), turf.tall / turf.cover().max(0.001))
}

fn placement(key: u64, n: usize) -> (Vec2, f32) {
    // Low-discrepancy positions make the first few clumps a usable distant
    // stand. Neither thinning nor changing the LOD moves the survivors.
    let offset = vec2(sample(key ^ 185), sample(key ^ 390));
    let uv = offset + vec2(0.754_877_7, 0.569_840_3) * n as f32;
    let rank = (sample(key ^ 151) + 0.618_034 * n as f32).fract();
    ((uv - uv.floor()) * 2. - Vec2::ONE, rank)
}

pub(super) fn patch(m: &mut Canvas, s: Scene, i: usize, center: Vec3, rim: bool, day: f32) {
    let site = s.map.sites[i];
    let turf = &s.state.land.bed[i].marsh;
    let extent = if rim { 0.85 } else { 1.93 };
    let (count, width) = match s.detail {
        Detail::Near => (26, 0.93),
        Detail::Middle => (13, 1.29),
        Detail::Far => (5, 1.87),
    };
    let key = hash(site.key ^ 0x47da);
    for n in 0..count {
        let (uv, rank) = placement(key, n);
        let tall = rank < turf.tall;
        if !tall && rank < 1. - turf.short {
            continue;
        }
        let mut rng = Rng(hash(key ^ (n as u64 * 97)));
        let x = center.x + uv.x * extent;
        let z = center.z + uv.y * extent;
        // Streaming applies the deformation field to the batch afterwards.
        let y = crate::world::terrain::datum(s.map, s.state, x, z, site.surface.height());
        let p = vec3(x, y - 0.036, z);
        let v = culm(tall, turf.hydroperiod, day, rng.f());
        let straw = ink(0x997443).lerp(ink(0xe1c58b), rng.f());
        let live = if tall { ink(0x89a64e) } else { ink(0xb4af55) };
        let tone = straw.lerp(live, v.green) * rng.range(0.76, 1.19);
        // Bent, matted high marsh and straighter fringe plants. Coherent
        // runs of blades lean across site boundaries in the same direction.
        let a = 0.71 * x + 0.16 * z + 1.73 * (z * 0.41).cos() + rng.range(-0.45, 0.45);
        let lean = vec3(a.sin(), 0., a.cos()) * (v.lean * v.height);
        let across = rng.dir();
        let h = v.height + 0.036;
        let w = width * rng.range(0.81, 1.17) * if tall { 1. } else { 0.85 };
        let spread = across * w;
        let upper = (spread + Vec3::Y.cross(across) * rng.range(-0.39, 0.39) * w) * 0.54;
        let top = p + Vec3::Y * h + lean;
        let q = [
            p - spread * 0.42,
            p + spread * 0.42,
            top + upper,
            top - upper,
        ];
        m.square(
            Herb,
            q,
            q.map(|r| (Vec3::Y * h + r - p).normalize()),
            stamp(0, 2),
            [tone * 0.31, tone * 0.38, tone * 1.36, tone * 1.21],
        );
        if s.near() {
            blades(m, p, h, lean, tone, &mut rng);
            if rng.f() < v.flowering * 0.53 {
                // Seed spikes are conspicuous even in dry, senescent stands.
                let stalk = p + Vec3::Y * h * 0.85 + lean * 0.64;
                let tip = top - lean * 0.13;
                let width = across * if tall { 0.008 } else { 0.004 };
                for d in [width, width.cross(Vec3::Y)] {
                    m.quad(Sign, [p - d, p + d, stalk + d, stalk - d], tone * 0.78);
                    m.tri(Sign, stalk - d * 2.1, stalk + d * 2.1, tip, straw * 1.33);
                }
            }
        }
    }
}

fn blades(m: &mut Canvas, p: Vec3, h: f32, lean: Vec3, tone: Tone, rng: &mut Rng) {
    let angle = rng.f() * TAU;
    for j in 0..4 {
        let (sn, cs) = (angle + j as f32 * 2.4).sin_cos();
        let out = vec3(sn, 0., cs);
        let side = Vec3::Y.cross(out) * rng.range(0.006, 0.013);
        let root = p + out * rng.range(0.035, 0.15);
        let node = root + (Vec3::Y * rng.range(0.44, 0.78) + out * 0.071) * h + lean * 0.29;
        let tip = node + out * (0.32 * h) + lean * 0.59 + Vec3::Y * rng.range(-0.13, 0.18) * h;
        let tint = tone * rng.range(0.77, 1.21);
        // Two-sided ribbons. The tip folds forward in its own radial plane.
        for d in [side, -side] {
            m.gradient(
                Sign,
                [root - d, root + d, node + d, node - d],
                [tint * 0.28, tint * 0.38, tint, tint * 1.13],
            );
            m.tri(Sign, node - d, node + d, tip, tint * 1.18);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cordgrass_height_tracks_inundation_and_annual_shoot_age() {
        let fringe = culm(true, 0.35, 225., 1.);
        let exposed = culm(true, 0., 225., 1.);
        let submerged = culm(true, 0.98, 225., 1.);
        assert!(fringe.height > exposed.height && fringe.height > submerged.height);
        assert!((1.95..=2.).contains(&fringe.height));
        assert!(fringe.flowering > 0.9);
        for tall in [true, false] {
            let summer = culm(tall, 0.12, 225., 0.59);
            let winter = culm(tall, 0.12, 30., 0.59);
            let spring = culm(tall, 0.12, 128., 0.59);
            assert!(summer.height > winter.height && winter.height > spring.height);
            assert!(summer.green > spring.green && spring.green > winter.green);
            assert_eq!(winter.flowering, 0.);
            if !tall {
                assert!((0.2..=0.6).contains(&summer.height));
            }
        }
    }

    #[test]
    fn tidal_turf_draws_without_upland_grass_and_has_bounded_geometry() {
        let mut map = district::District::new(district::DEFAULT_SEED);
        let mut state = district::Snapshot::fresh(&map);
        let i = district::index(0., 0.);
        let block = district::block_at(0., 0.);
        map.chunks[block] = vec![i];
        state.cells[i].grass = 0.;
        state.cells[i].scrub = 0.;
        state.cells[i].exposed = true;
        state.seconds = 93 * district::DAY;
        let compile = |state: &district::Snapshot, detail| {
            let mut m = Canvas::default();
            understory(
                &mut m,
                Scene {
                    map: &map,
                    state,
                    block,
                    detail,
                },
            );
            m.bake()
        };
        let bed = &mut state.land.bed[i];
        bed.marsh.tall = 0.4;
        bed.marsh.short = 0.6;
        bed.marsh.hydroperiod = 0.16;
        let mut anchor = Vec::new();
        for (detail, count) in [(Detail::Near, 26), (Detail::Middle, 13), (Detail::Far, 5)] {
            let parts = compile(&state, detail);
            let herb = parts.iter().find(|p| p.0 == Herb).unwrap();
            assert_eq!(herb.1.count_vertices(), count * 4);
            let Some(bevy::mesh::VertexAttributeValues::Float32x3(pos)) =
                herb.1.attribute(Mesh::ATTRIBUTE_POSITION)
            else {
                unreachable!()
            };
            for (j, sheet) in pos.as_chunks::<4>().0.iter().enumerate() {
                let root = (Vec3::from(sheet[0]) + Vec3::from(sheet[1])) * 0.5;
                if detail == Detail::Near {
                    anchor.push(root);
                } else {
                    assert!(root.distance(anchor[j]) < 1e-5);
                }
            }
            let verts = parts
                .iter()
                .map(|(_, mesh)| mesh.count_vertices())
                .sum::<usize>();
            assert!(verts <= count * 74);
            if detail != Detail::Near {
                assert_eq!(parts.len(), 1);
            }
        }
        state.land.bed[i].marsh = default();
        assert!(compile(&state, Detail::Near).is_empty());
    }
}
