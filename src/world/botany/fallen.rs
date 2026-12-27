//! Decaying trunks in canopy gaps. Keep their positions stable through
//! recruitment and erosion, using the dying cohort's live-site anchor.
use super::*;

// New stands remember a particular death, the initial wood and heading.
// A log lies across the actual draped ground and stops at intact masonry.
// Standing snags and new recruits can coexist in the same occupied cell.
pub(super) fn remnant(m: &mut Canvas, s: Scene, i: usize, p: Vec3) {
    let b = &s.state.land.bed[i];
    let t = b.stand;
    if t.wood_kg < 1.2 || t.initial_kg <= 0. || t.log_m <= 0. {
        return;
    }
    let mass = (t.wood_kg / t.initial_kg).clamp(0., 1.);
    let r = 0.005 * t.log_dbh_cm * mass.powf(0.39);
    let length = t.log_m * mass.powf(0.22);
    let min = if s.far() {
        if t.upright { 0.107 } else { 0.21 }
    } else if s.near() {
        0.024
    } else {
        0.057
    };
    if r < min {
        return;
    }
    let mut rng = Rng(hash(s.map.sites[i].key ^ (u64::from(t.died) * 563)));
    let (sn, cs) = t.log_heading.sin_cos();
    let run = vec3(cs, 0., sn);
    let side = run.cross(Vec3::Y);
    let mut crown = 0.;
    let greying = (1. - mass + 0.22 * b.fungi).min(1.);
    let bark = ink([0x59483e, 0x695747, 0x54443b, 0x999280, 0x54503d][t.log_species as usize])
        .lerp(ink(0x666358), greying);
    let wood = ink(0xa88454).lerp(ink(0x494339), greying);
    let moss = ink(0x596037).lerp(ink(0x34331e), b.brine);
    let sides = if s.near() {
        9
    } else if s.far() {
        4
    } else {
        6
    };
    let sections = if t.upright {
        4
    } else {
        (length / 1.7).ceil().clamp(2., 12.) as u32
    };
    let start = p + if t.upright {
        side * 0.43 - Vec3::Y * 0.1
    } else {
        run * (r + 0.19) + Vec3::Y * r * 0.87
    };
    let mut a = start;
    let mut radius = r * 1.25;
    for j in 1..=sections {
        let u = j as f32 / sections as f32;
        let shape = 0.91 - 0.74 * u;
        let mut end = if t.upright {
            start + (Vec3::Y + run * 0.083) * length * u
        } else {
            start + run * length * u
        };
        end += side * rng.range(-0.27, 0.39) * r;
        if !t.upright {
            if end.x.abs() >= district::HALF_X || end.z.abs() >= district::HALF_Z {
                break;
            }
            let k = district::index(end.x, end.z);
            if s.map.sites[k].lot.is_some() && !s.state.cells[k].exposed {
                break;
            }
            end.y = crate::world::terrain::datum(
                s.map,
                s.state,
                end.x,
                end.z,
                s.map.sites[k].surface.height(),
            ) + shape * r * 0.79;
        }
        let v = end - a;
        let d = v.normalize_or_zero();
        let end_r = r * shape;
        m.tube(
            Bark,
            a - d * r * 0.08,
            end + d * r * 0.11,
            radius,
            end_r,
            sides,
            bark * rng.range(0.77, 1.14),
        );
        if s.near() && !t.upright && b.fungi > 0.42 {
            let green = r * (0.61 + b.fungi * 0.26);
            m.tube(
                Deadwood,
                a + Vec3::Y * green,
                end + Vec3::Y * green * shape,
                radius * 0.46,
                end_r * 0.36,
                5,
                moss,
            );
        }
        if j > 1 && !s.far() {
            let turn = if j % 2 == 0 { 1. } else { -1. };
            let across = side * turn
                + if t.upright {
                    Vec3::Y * 0.47
                } else {
                    Vec3::Y * 0.6
                };
            let elbow = a + v * 0.31 + across * rng.range(0.11, 0.63) * mass.sqrt();
            m.tube(Bark, a, elbow, radius * 0.41, radius * 0.14, 5, bark);
            if s.near() && mass > 0.45 && j % 3 == 0 {
                m.tube(
                    Bark,
                    elbow,
                    elbow + across * 0.7 + run * 0.24,
                    radius * 0.15,
                    0.008,
                    4,
                    bark,
                );
            }
        }
        a = end;
        radius = end_r;
        crown += v.length();
    }
    if !s.near() || crown < 0.01 {
        return;
    }
    let dir = if t.upright { Vec3::Y } else { -run };
    let hub = if t.upright { a } else { start };
    let cut = if t.upright { radius } else { r };
    m.tube(
        Deadwood,
        hub,
        hub + dir * r * 0.12,
        cut * 0.92,
        cut * 0.89,
        10,
        wood,
    );
    for n in 0..9 {
        let (sn, cs) = (TAU * n as f32 / 9.).sin_cos();
        let q = hub + (side * sn + dir.cross(side) * cs) * cut * 0.79;
        m.tube(
            Deadwood,
            q,
            q + dir * r * rng.range(0.31, 1.77),
            cut * 0.17,
            0.003,
            4,
            wood,
        );
    }
    if !t.upright && t.cause == district::Cause::Wind && t.log_dbh_cm > 16. {
        // The torn plate retains a skirt of lateral roots.
        let root = start - 0.2 * run;
        for j in 0..7 {
            let (sn, cs) = (std::f32::consts::PI * j as f32 / 6.).sin_cos();
            let axis = side * cs + Vec3::Y * sn;
            let toe = root + axis * r * rng.range(1.21, 3.48) - run * r;
            m.tube(Bark, root, toe, r * 0.41, r * 0.17, 5, bark * 0.75);
            m.tube(
                Deadwood,
                toe,
                toe + axis * 0.16 + run * 0.17,
                r * 0.17,
                0.009,
                4,
                wood,
            );
        }
    }
}

pub(super) fn nurse_log(m: &mut Canvas, s: Scene, i: usize, p: Vec3) {
    let c = &s.state.cells[i];
    let mass = c.cohort.deadwood;
    if s.far() || mass < 0.11 || (!s.near() && mass < 0.34) {
        return;
    }
    let mut rng = Rng(hash(s.map.sites[i].key ^ 0x51ead));
    let heading = rng.range(-1.35, 1.35);
    let (sin, cos) = heading.sin_cos();
    let axis = vec3(cos, 0., sin);
    let side = axis.cross(Vec3::Y);
    let r = mass.sqrt() * rng.range(0.13, 0.23);
    let above = Vec3::Y * r;
    let a = p + axis * 0.36 + above * 0.92;
    let b = a + axis * (0.71 + 1.48 * mass) - above * 0.34;
    let end = b + axis * (0.59 + mass * 1.58) + side * rng.range(-0.34, 0.34) - above * 0.26;
    let moss = (c.wet * (0.73 + c.litter) * (1. - 0.41 * mass)).min(1.);
    let wood = ink(0x584130).lerp(ink(0x494927), moss);
    let broken = ink(0x976f4b).lerp(ink(0x53412e), 1. - mass);
    let sides = if s.near() { 9 } else { 5 };
    m.tube(Bark, a, b, r, 0.76 * r, sides, wood);
    m.tube(
        Bark,
        b - axis * 0.05,
        end,
        0.78 * r,
        0.38 * r,
        sides,
        wood * 0.86,
    );
    if !s.near() {
        return;
    }
    // Fractured heartwood biscuit and the splinters still attached to it.
    m.tube(Stone, a - axis * 0.006, a, r * 0.83, r * 0.83, 10, broken);
    for j in 0..6 {
        let (sn, cs) = (j as f32 * TAU / 6.).sin_cos();
        let out = side * sn + Vec3::Y * cs;
        let base = a + out * r * 0.75;
        let tip = base - axis * r * rng.range(0.22, 1.31);
        m.tube(Bark, base, tip, 0.19 * r, 0.013 * r, 3, broken);
    }
    m.shade(p + Vec3::Y * 0.03, 1.56, 1.56, 0.69);
    for j in 0..4 {
        let f = rng.range(0.08, 0.94);
        let out = if j % 2 == 0 { side } else { -side };
        let start = if j < 2 { a.lerp(b, f) } else { b.lerp(end, f) };
        let tip = start + out * r * rng.range(1.16, 2.6) + above * rng.range(1.27, 3.82);
        m.tube(Bark, start, tip, 0.31 * r, 0.11 * r, 4, wood * 0.91);
        m.shade(start.with_y(p.y + 0.02), r * 4.8, r * 4.8, 0.61);
    }
    if moss > 0.31 {
        // Small staggered brackets, lighter margins and a darker underside.
        for j in 0..3 {
            let d = j as f32;
            let anchor = a.lerp(b, 0.28 + 0.097 * d) + side * r * 0.69 + above * (0.54 - 0.19 * d);
            let radius = rng.range(0.41, 0.74) * r;
            let rim = ink(0xc4a47c);
            let mut prev = anchor + axis * radius;
            for n in 1..=6 {
                let (sn, cs) = (n as f32 * TAU / 12.).sin_cos();
                let edge = anchor + (side * sn + axis * cs) * radius;
                m.tri(Stone, anchor + above * 0.09, edge, prev, ink(0x865d3d));
                m.quad(
                    Stone,
                    [prev, edge, edge - above * 0.058, prev - above * 0.058],
                    rim,
                );
                prev = edge;
            }
        }
    }
}
