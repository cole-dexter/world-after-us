//! Fixture survival follows local exposure, independent of draw distance.
//! These are effective section allowances, not structural calculations:
//! skins and fasteners fail first, heavier frames and castings last.
use super::*;
use district::{District, Snapshot};

#[derive(Clone, Copy)]
pub(super) struct Condition {
    key: u64,
    /// Fraction of the allowance left between skin and frame failure.
    frame: f32,
    standing: bool,
    cover_m: f32,
    loss_mm: f32,
}

pub(super) fn condition(what: Fixture, base: Vec3, map: &District, state: &Snapshot) -> Condition {
    use Fixture::*;
    let i = index(base.x, base.z);
    let site = state.remains[i];
    // Nominal section loss (mm) for failure of connections and then
    // fragmentation of the remaining mass. The sign loses its hinges.
    let (skin, core, height) = match what {
        Car => (1.23, 3.35, 0.71),
        Tram => (1.96, 5.16, 1.26),
        Post => (2.35, 4.21, 0.86),
        Shelter => (1.48, 3.44, 1.13),
        Hydrant => (3.15, 5.32, 0.57),
        Bench => (0.93, 2.92, 0.47),
        Barrels => (0.85, 1.82, 0.42),
        Bin => (0.73, 1.96, 0.37),
        Bike => (0.71, 1.52, 0.26),
        Sign => (0.42, 0.94, 0.31),
    };
    let key = hash(map.sites[i].key ^ ((what as u64 + 1) * 751));
    let loss_mm = site.loss_mm * (0.86 + sample(key) * 0.32);
    // The chassis rests on its original substrate. Mineral deposition and
    // the accumulating organic horizon can bury a still-coherent bogie.
    // Root heave, cellar subsidence and the initial slope are not deposits.
    let deposit = state.land.bed.get(i).map_or(0., |b| {
        let baseline = if map.sites[i].surface.soil() { 3.3 } else { 0. };
        b.thickness() + (b.humus - baseline).max(0.) * 0.005
    });
    let cover_m = site.cover_mm * 0.001 + deposit;
    let loss = loss_mm + site.breakup * 0.16;
    let standing = loss < skin && cover_m < height;
    let frame = ((core - loss) / (core - skin)).clamp(0., 1.) - cover_m / height;
    Condition {
        key,
        frame: frame.max(0.),
        standing,
        cover_m,
        loss_mm,
    }
}

/// The observations file and the scene deliberately use this same check.
pub(in crate::world) fn vehicles(map: &District, state: &Snapshot) -> Vec<serde_json::Value> {
    let mut rows = Vec::new();
    for block in 0..district::BLOCKS {
        for (n, prop) in super::fixtures(block, map.seed).into_iter().enumerate() {
            if !matches!(prop.what, Fixture::Car | Fixture::Tram) {
                continue;
            }
            let c = condition(prop.what, prop.base, map, state);
            let i = index(prop.base.x, prop.base.z);
            rows.push(serde_json::json!({
                "id":format!("{block}-{n}"),"kind":format!("{:?}",prop.what),
                "site":i,"x_m":prop.base.x,"z_m":prop.base.z,"yaw":prop.angle,
                "loss_mm":c.loss_mm,"cover_m":c.cover_m,"standing":c.standing(),
                "shell":!c.standing() && c.frame>0.055,
                "blocks_walker":c.blocks(prop.what),"frame":c.frame,
                "glass_loss":state.remains[i].glass,"rubber_loss":rubber_wear(state,i)
            }));
        }
    }
    rows
}

pub(super) fn post_standing(m: &Canvas, p: Vec3, s: Scene) -> bool {
    condition(Fixture::Post, m.at(p), s.map, s.state).standing()
}

/// Keep deposits and bodywork on the same chassis as pressure falls.
pub(in crate::world) fn tyre_drop(rubber: f32) -> f32 {
    // Maximum displacement leaves the 200 mm rim 17 mm above the road.
    0.123 * rubber
}

pub(in crate::world) fn rubber_wear(state: &Snapshot, i: usize) -> f32 {
    if state.version >= 5 {
        state.remains[i].rubber
    } else {
        state.cells[i].metal
    }
}

pub(super) fn draw(m: &mut Canvas, s: Scene, prop: &Prop) {
    use Fixture::*;
    if s.far() && !matches!(prop.what, Car | Tram) {
        return;
    }
    if !s.near() && matches!(prop.what, Bike | Sign | Barrels | Bin | Hydrant) {
        return;
    }
    let wear = condition(prop.what, prop.base, s.map, s.state);
    m.local(prop.base, Quat::from_rotation_y(prop.angle), |m| {
        if !wear.standing() {
            wear.wreckage(m, prop.what, s.near());
            return;
        }
        let i = index(prop.base.x, prop.base.z);
        let cell = s.state.cells[i];
        let age = cell.metal;
        let growth = (cell.grass + 0.41 * cell.scrub + 0.25 * cell.litter).min(1.) * age;
        let key = s.map.sites[i].key;
        let rubber = rubber_wear(s.state, i);
        let glass = if s.state.version >= 5 {
            s.state.remains[i].glass
        } else {
            age
        };
        match prop.what {
            Tram => transport::tram(m, age, growth, s.near(), glass),
            Car => transport::car(m, age, growth, s.near(), key, rubber, glass),
            Post => lamp(m, age, s.near(), key),
            Bench => bench(m, age),
            Shelter => shelter(m, age),
            _ => small(m, prop.what, age, key),
        }
    });
}

impl Condition {
    pub(super) fn standing(self) -> bool {
        self.standing
    }

    pub(super) fn blocks(self, what: Fixture) -> bool {
        self.standing || (matches!(what, Fixture::Car | Fixture::Tram) && self.frame > 0.26)
    }

    pub(super) fn wreckage(self, m: &mut Canvas, what: Fixture, near: bool) {
        use Fixture::*;
        if self.frame > 0.055 {
            match what {
                Car | Tram => transport::shell(m, what == Tram, self.frame, self.key, near),
                _ => self.stump(m, what),
            }
        }
        if near {
            self.fragments(m, what);
        }
    }

    fn stump(self, m: &mut Canvas, what: Fixture) {
        use Fixture::*;
        let mut rng = Rng(self.key);
        let rust = ink(0x73391e);
        let foot = ink(0x433123);
        let h = self.frame;
        let radius = 0.032 + h * 0.051;
        let pole = |m: &mut Canvas, at: Vec3, height: f32| {
            let apex = at + vec3(-0.073, height, 0.055) * h;
            m.tube(Metal, at, apex, radius, radius * 0.67, 8, rust);
            apex
        };
        match what {
            Post | Hydrant => {
                let r = 0.078 + h * 0.105;
                m.tube(
                    Metal,
                    Vec3::ZERO,
                    Vec3::Y * (0.28 * h),
                    r,
                    r * 0.81,
                    9,
                    foot,
                );
                if what == Post {
                    pole(m, Vec3::ZERO, rng.range(0.49, 1.29));
                    let dir = rng.dir();
                    let tip = dir * (h * 2.89) + Vec3::Y * radius;
                    m.tube(Metal, Vec3::Y * (h * 0.21), tip, radius, 0.062 * h, 8, rust);
                    m.tube(
                        Metal,
                        tip,
                        tip + dir * (0.23 * h),
                        0.118 * h,
                        0.061 * h,
                        8,
                        foot,
                    );
                }
            }
            Bench | Shelter => {
                let (x, z) = if what == Bench {
                    (0.81, 0.22)
                } else {
                    (2.31, 0.56)
                };
                for side in [-1., 1.] {
                    let a = pole(m, vec3(x * side, 0., -z), rng.range(0.21, 0.58) * z * 4.);
                    let b = pole(m, vec3(x * side, 0., z), rng.range(0.17, 0.47));
                    if h > 0.48 {
                        m.rod(Metal, a, b, 0.036, foot);
                    }
                }
                // One fallen cross-member, snapped before the opposite pier.
                m.tube(
                    Metal,
                    vec3(-x, 0.12 * h, -z),
                    vec3(x * (1.87 * h - 1.), 0.056 * h, z * 0.8),
                    radius,
                    radius * 0.45,
                    7,
                    foot,
                );
            }
            Bin | Barrels => {
                let mut a = vec3(0.3, 0., 0.);
                for i in 1..=12 {
                    let (sn, cs) = (i as f32 * TAU / 12.).sin_cos();
                    let b = vec3(cs * 0.30, 0., sn * 0.27);
                    let height = rng.range(0.09, 0.57) * h;
                    if rng.f() < h {
                        let top = b + vec3(-0.047, height, 0.);
                        m.tri(Metal, a, b, top, rust);
                        m.tri(Metal, top, b, a, foot);
                    }
                    a = b;
                }
            }
            Bike | Sign => {
                for i in 0..3 {
                    let a = vec3(-0.61, 0.056, i as f32 * 0.097) * h;
                    let b = vec3(rng.range(-0.11, 0.64), 0.032, rng.range(-0.27, 0.23)) * h;
                    m.tube(Metal, a, b, 0.024 * h, 0.017 * h, 5, foot);
                }
            }
            _ => {}
        }
    }

    // Stable per-fragment elevations above grade. Enough humus hides
    // the last shards, including the nonmetallic pieces that don't rust.
    fn fragments(self, m: &mut Canvas, what: Fixture) {
        use Fixture::*;
        let (width, length, count) = match what {
            Tram => (1.43, 5.69, 68),
            Car => (1.06, 2.19, 34),
            Shelter => (2.4, 0.92, 28),
            Bench => (1.12, 0.47, 12),
            _ => (0.46, 0.46, 6),
        };
        if self.cover_m >= 0.16 {
            return;
        }
        for j in 0..count {
            let mut rng = Rng(hash(self.key ^ (j + 127)));
            let p = vec3(rng.range(-width, width), 0., rng.range(-length, length));
            let glass = matches!(what, Tram | Car | Shelter | Post) && j % 5 == 1;
            let depth = rng.range(0.022, 0.159);
            let left = (1. - self.cover_m / depth).max(0.);
            let iron = (1. - self.loss_mm / rng.range(3.1, 9.4)).max(0.);
            let exposed = if glass { left * 0.33 } else { left * iron };
            if exposed < 0.045 {
                continue;
            }
            let dir = rng.dir() * rng.range(0.072, 0.24) * exposed;
            let v = Vec3::Y.cross(dir) * 0.69;
            let h = Vec3::Y * depth * exposed;
            let (f, c) = if glass {
                (Glass, ink(0x638481))
            } else {
                (Stone, rgb(&[0x844021, 0x532d1c, 0x544338], rng.0))
            };
            let a = p - dir - v * 0.45;
            let b = p + dir - v;
            let d = p + v * 0.71;
            m.tri(f, a, b, p + h, c);
            m.tri(f, b, d, p + h, c * 0.63);
            m.tri(f, d, a, p + h, c * 0.84);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::Detail;
    use district::{DEFAULT_SEED, Timeline, block_at};

    #[test]
    fn chassis_and_collision_follow_exposure_at_every_detail_level() {
        let mut t = Timeline::new(DEFAULT_SEED);
        let block = block_at(0., 0.);
        let props = super::super::fixtures(block, DEFAULT_SEED);
        for (what, loss) in [(Fixture::Car, 1.8), (Fixture::Tram, 2.55)] {
            let prop = props.iter().find(|p| p.what == what).unwrap();
            let i = index(prop.base.x, prop.base.z);
            let vertices = |t: &Timeline, detail| {
                let scene = Scene {
                    map: &t.map,
                    state: &t.now,
                    block,
                    detail,
                };
                let mut canvas = Canvas::default();
                draw(&mut canvas, scene, prop);
                canvas
                    .bake()
                    .iter()
                    .map(|(_, m)| m.count_vertices())
                    .sum::<usize>()
            };
            // The early cosmetic finish alone cannot remove the frame.
            t.now.cells[i].metal = 1.;
            assert!(solid(prop, &t.map, &t.now));
            assert!(condition(what, prop.base, &t.map, &t.now).standing());
            t.now.remains[i].loss_mm = loss;
            assert!(!condition(what, prop.base, &t.map, &t.now).standing());
            assert!(solid(prop, &t.map, &t.now));
            for detail in [Detail::Near, Detail::Middle, Detail::Far] {
                assert!(vertices(&t, detail) > 0);
            }
            // The castings are gone. Trace glass is visible only up close.
            t.now.remains[i].loss_mm = 12.;
            assert!(!solid(prop, &t.map, &t.now));
            assert!(vertices(&t, Detail::Near) > 0);
            assert_eq!(vertices(&t, Detail::Middle), 0);
            assert_eq!(vertices(&t, Detail::Far), 0);
            t.now.remains[i].cover_mm = 230.;
            assert_eq!(vertices(&t, Detail::Near), 0);
        }
    }

    #[test]
    fn deposits_bury_a_frame_while_relative_terrain_motion_does_not() {
        let mut t = Timeline::new(DEFAULT_SEED);
        let p = vec3(0., 0., 103.);
        let i = index(p.x, p.z);
        t.now.remains[i].loss_mm = 3.6;
        let frame = |t: &Timeline| condition(Fixture::Tram, p, &t.map, &t.now);
        let first = frame(&t);
        assert!(first.blocks(Fixture::Tram));
        t.now.land.bed[i].rise_m = 1.;
        assert_eq!(frame(&t).frame, first.frame);
        t.now.land.bed[i].sand_kg = 32_000.;
        assert!(!frame(&t).blocks(Fixture::Tram));
    }

    #[test]
    fn thick_fittings_outlast_light_frames_in_the_same_cell() {
        let mut t = Timeline::new(DEFAULT_SEED);
        let p = vec3(4.64, 0., 11.72);
        let i = index(p.x, p.z);
        t.now.remains[i].loss_mm = 2.;
        assert!(!condition(Fixture::Bike, p, &t.map, &t.now).standing());
        assert!(condition(Fixture::Hydrant, p, &t.map, &t.now).standing());
        t.now.remains[i].loss_mm = 8.;
        t.now.remains[i].cover_mm = 200.;
        for what in [
            Fixture::Post,
            Fixture::Bench,
            Fixture::Hydrant,
            Fixture::Bike,
            Fixture::Sign,
            Fixture::Barrels,
            Fixture::Bin,
            Fixture::Shelter,
        ] {
            let wear = condition(what, p, &t.map, &t.now);
            assert!(!wear.blocks(what));
            let mut canvas = Canvas::default();
            wear.wreckage(&mut canvas, what, true);
            assert!(canvas.bake().is_empty());
        }
    }
}
