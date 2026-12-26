//! Decaying trunks in canopy gaps. Keep their positions stable through
//! recruitment and erosion, using the dying cohort's live-site anchor.
use super::*;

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
