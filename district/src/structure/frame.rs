//! Vertical load paths connected by horizontal ties. Everything except
//! settlement and recession is a ratio. A check applies locally; all the
//! levels above the first failed member lose their bearing in the same event.
use super::*;
use crate::{Parameters, Snapshot};

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Member {
    #[default]
    Footing,
    Column,
    Beam,
    Wall,
    Connection,
    Slab,
}
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Driver {
    #[default]
    Intact,
    Crack,
    Rot,
    Tie,
    Column,
    Rust,
    Beam,
    Opening,
    Wall,
    Ground,
    Slab,
    Frost,
    Scour,
}
#[derive(Default, Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Audit {
    pub driver: Driver,
    /// Largest single deduction from original unit capacity.
    pub deducted: f32,
    pub unshared: f32,
}
impl Audit {
    fn valid(self) -> bool {
        (0.0..=2.).contains(&self.deducted) && (0.0..=2.).contains(&self.unshared)
    }
}
#[derive(Default, Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Storey {
    pub column: f32,
    pub beam: f32,
    pub wall: f32,
}
#[derive(Default, Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Frame {
    pub settlement_m: f32,
    pub distortion: f32,
    pub storeys: [Storey; 8],
    pub recession_mm: [f32; 8],
    pub critical: Member,
    pub audit: Audit,
    pub level: u8,
    pub return_m: f32,
    pub overhang_m: f32,
    pub anchor: u8,
}
impl Frame {
    pub fn valid(&self, lot: &Lot) -> bool {
        (0.0..=4.).contains(&self.settlement_m)
            && (0.0..=1.).contains(&self.distortion)
            && self.storeys.iter().all(|s| {
                [s.column, s.beam, s.wall]
                    .into_iter()
                    .all(|x| (0.0..=1.).contains(&x))
            })
            && self.recession_mm.iter().all(|d| (0.0..=3000.).contains(d))
            && self.level <= lot.floors
            && self.anchor < 4
            && self.audit.valid()
            && (0.0..=20.).contains(&self.return_m)
            && (0.0..=20.).contains(&self.overhang_m)
    }
}

#[derive(Default, Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Impact {
    pub trapped: bool,
    /// Integration step of the first blocking wall. Zero means no contact.
    pub deflection: u16,
    /// Step and height of up to three contacts with the evolving ground.
    pub hits: [(u16, f32); 3],
}
#[derive(Default, Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fracture {
    pub member: Member,
    pub audit: Audit,
    pub origin: u8,
    pub demand: f32,
    pub capacity: f32,
    pub settlement_m: f32,
    pub impacts: [Impact; PIECES],
}
impl Fracture {
    pub fn valid(self, level: u8) -> bool {
        (1..=level).contains(&self.origin)
            && self.audit.valid()
            && (0.0..=2.).contains(&self.demand)
            && (0.0..=1.).contains(&self.capacity)
            && self.capacity < self.demand
            && (0.0..=4.).contains(&self.settlement_m)
            && self.impacts.iter().all(|impact| {
                let mut last = 0;
                let mut closed = false;
                impact.deflection as usize <= MAX_FALL_STEPS
                    && impact.hits.iter().all(|&(step, plane)| {
                        if step == 0 {
                            closed = true;
                            return plane == 0.;
                        }
                        let valid = !closed
                            && step > last
                            && step as usize <= MAX_FALL_STEPS
                            && (-3.04..=80.).contains(&plane);
                        last = step;
                        valid
                    })
            })
    }
}

#[derive(Clone, Copy, Default)]
struct Check {
    load: f32,
    limit: f32,
    member: Member,
    audit: Audit,
}
impl Check {
    fn consider(&mut self, member: Member, load: f32, loss: &[(Driver, f32)]) {
        let limit = unit(1. - loss.iter().map(|l| l.1).sum::<f32>());
        if self.load > 0. && self.limit - self.load <= limit - load {
            return;
        }
        let &(driver, deducted) = loss.iter().max_by(|x, y| x.1.total_cmp(&y.1)).unwrap();
        *self = Self {
            member,
            load,
            limit,
            audit: Audit {
                driver,
                deducted,
                unshared: load,
            },
        };
    }
}
fn level_checks(
    b: &mut Bay,
    lot: &Lot,
    k: usize,
    neighbors: [u8; 2],
    met: Forcing,
    params: Parameters,
) -> [Check; 8] {
    use Driver::*;
    let key = lot.key ^ (43 * (k as u64 + 1));
    let w = &b.weathering;
    let f = &mut b.frame;
    let wood = matches!(lot.style, Style::Market | Style::Terrace);
    let mut checks = [Check::default(); 8];
    let weather = (0.48 + 0.68 * sample(key ^ 793))
        * (0.45 + 0.64 * sample(lot.key ^ 733))
        * params.member_decay
        / 12.;
    let sag = unit(f.settlement_m / 0.19);
    let damage = f.distortion;
    let levels = b.levels as usize;
    let dead = (b.demand - 0.08).clamp(0.10, 1.25);
    for (j, check) in checks.iter_mut().take(levels).enumerate() {
        let gaps = neighbors.iter().filter(|n| usize::from(**n) <= j).count() as f32 * 0.5;
        let member = &mut f.storeys[j];
        let d = w.decks[j];
        let wet = d.damp;
        let frost = met.frost * wet;
        let local = weather * (0.74 + 0.52 * sample(key ^ ((j as u64 + 1) * 739)));
        let wash = wet * (0.03 + 0.085 * b.crack) + 0.075 * frost + 0.034 * b.spall;
        f.recession_mm[j] =
            (f.recession_mm[j] + local * (0.21 + 7.2 * wash + 0.36 * gaps)).min(380.);
        member.column = unit(
            member.column
                + local
                    * (0.00092
                        + 0.007 * b.corrosion
                        + 0.0038 * wet
                        + 0.010 * frost
                        + 0.003 * damage),
        );
        member.beam = unit(
            member.beam
                + local
                    * (0.0012
                        + 0.0054 * wet
                        + 0.004 * d.joint
                        + 0.007 * b.corrosion
                        + if wood { 0.01 * b.rot } else { 0. }),
        );
        member.wall = unit(
            member.wall
                + local
                    * (0.0011
                        + 0.003 * gaps
                        + 0.014 * frost
                        + 0.002 * wet
                        + 0.004 * w.mortar
                        + 0.002 * b.ivy),
        );
        let gravity = 0.08 + dead * (levels - j) as f32 / levels as f32;
        let wind = (0.00023 * met.wind.min(21.).powi(2)) * (1. + 0.8 * gaps);
        let tributary = 0.32 + 0.076 * sample(key ^ 891) + wind + 0.036 * gaps;
        if j == 0 {
            check.consider(
                Member::Footing,
                gravity,
                &[
                    (Ground, 0.45 * w.foundation),
                    (Scour, 0.24 * sag),
                    (Crack, 0.21 * damage),
                    (Rust, 0.11 * b.corrosion),
                ],
            );
        }
        check.consider(
            Member::Column,
            gravity,
            &[
                (Column, 0.53 * member.column),
                (Crack, 0.18 * b.crack),
                (Rust, 0.17 * b.corrosion + 0.09 * b.spall),
                (Ground, 0.10 * damage),
                (Opening, 0.06 * gaps),
            ],
        );
        check.consider(
            Member::Beam,
            tributary,
            &[
                (Beam, 0.59 * member.beam),
                (Rust, 0.14 * b.corrosion),
                (Rot, if wood { 0.32 * b.rot } else { 0.08 * b.rot }),
                (Tie, 0.19 * d.joint),
                (Ground, 0.12 * damage),
            ],
        );
        check.consider(
            Member::Wall,
            0.40 * gravity + 0.6 * tributary,
            &[
                (Wall, 0.44 * member.wall),
                (Opening, 0.13 * gaps),
                (Frost, 0.32 * w.mortar),
                (Ground, 0.18 * damage),
                (Crack, 0.10 * b.crack),
            ],
        );
        check.consider(
            Member::Slab,
            tributary,
            &[
                (Slab, 0.65 * d.slab),
                (Rust, 0.17 * b.corrosion),
                (Tie, 0.17 * d.joint),
                (Ground, 0.10 * damage),
            ],
        );
        check.consider(
            Member::Connection,
            tributary,
            &[
                (Tie, 0.66 * d.joint),
                (Opening, 0.11 * gaps),
                (Ground, 0.17 * damage),
                (Rust, 0.19 * b.corrosion),
            ],
        );
    }
    checks
}

/// A receiver offers at most half of its original spare capacity to each
/// adjacent bay. Always cap the rounded receiver *before* balancing the debit.
fn share(checks: &mut [Check; 4], ties: [f32; 4]) {
    let before = *checks;
    for (k, weak) in before.iter().enumerate() {
        if weak.load <= weak.limit {
            continue;
        }
        let adjacent = [k ^ 1, k ^ 2];
        let shares = adjacent.map(|n| {
            let free = (before[n].limit - before[n].load).max(0.);
            let tie = (1. - ties[k].max(ties[n])).powi(2);
            (0.5 * free).min(0.068 * tie)
        });
        let demand = weak.load - weak.limit;
        let total = shares[0] + shares[1];
        if total <= 0. {
            continue;
        }
        let ratio = ((demand + 0.0001) / total).min(1.);
        for (n, offer) in adjacent.into_iter().zip(shares) {
            if offer <= 0. {
                continue;
            }
            let initial = checks[n].load;
            let raised = (initial + ratio * offer).min(checks[n].limit);
            let moved = (raised - initial).max(0.);
            checks[n].load = raised;
            checks[k].load -= moved;
        }
    }
}

pub(crate) fn update(map: &District, now: &mut Snapshot, met: Forcing, p: Parameters) {
    let first = now.failures.len();
    for (id, lot) in map.lots.iter().enumerate() {
        let bays = &mut now.buildings[id];
        members::age(lot, bays, &now.cells, met);
        let heights = bays.map(|b| b.levels);
        if heights == [0; 4] {
            continue;
        }
        let mut checks = [[Check::default(); 8]; 4];
        for (k, b) in bays.iter_mut().enumerate() {
            if b.levels == 0 {
                continue;
            }
            let soil = &now.land.bed[lot.feet[k]];
            let under = &now.land.bed[lot.roof[k]];
            let contact = now.cells[lot.roof[k]].cycle.basement_mm;
            let saturated = unit(contact / 44. + soil.sea_hours / 45. + soil.brine * 0.34);
            let settlement = (0.00005
                + 0.00046 * b.weathering.foundation
                + 0.0012 * saturated
                + 0.0007 * unit(soil.thickness()))
                * p.settlement;
            let max = 0.20 + 0.56 * sample(lot.key ^ ((k as u64 + 8) * 613));
            b.frame.settlement_m = (b.frame.settlement_m + settlement / 12.)
                .max(under.sag_m)
                .min(max);
            b.weathering.chloride = unit(b.weathering.chloride + soil.brine * 0.0016);
            b.frame.anchor = k as u8;
        }
        let elevation = bays.map(|b| b.frame.settlement_m);
        for (k, b) in bays.iter_mut().enumerate() {
            if b.levels == 0 {
                continue;
            }
            let dif = (elevation[k] - elevation[k ^ 1])
                .abs()
                .max((elevation[k] - elevation[k ^ 2]).abs());
            b.frame.distortion = b
                .frame
                .distortion
                .max(unit(dif / (lot.w.min(lot.d) * 0.008)));
            checks[k] = level_checks(b, lot, k, [heights[k ^ 1], heights[k ^ 2]], met, p);
        }
        // Transfer only across members at the same floor. Columns carry
        // the whole stack overhead, not just the nearest intact deck.
        let mut cut = [None; 4];
        let mut margin = [2.; 4];
        for j in 0..usize::from(lot.floors) {
            let mut layer = checks.map(|v| v[j]);
            let ties = bays.map(|b| {
                if b.levels as usize > j {
                    b.weathering.decks[j].joint
                } else {
                    1.
                }
            });
            share(&mut layer, ties);
            for (k, c) in layer.into_iter().enumerate() {
                if heights[k] as usize <= j || cut[k].is_some() {
                    continue;
                }
                if c.limit - c.load < margin[k] {
                    margin[k] = c.limit - c.load;
                    let b = &mut bays[k];
                    b.capacity = c.limit;
                    b.demand = c.load;
                    b.frame.critical = c.member;
                    b.frame.audit = c.audit;
                    b.frame.level = (j + 1) as u8;
                    if c.limit < c.load {
                        cut[k] = Some((j + 1) as u8);
                    }
                }
            }
        }
        for (k, origin) in cut.into_iter().enumerate() {
            let Some(level) = origin else {
                continue;
            };
            let b = &mut bays[k];
            let key = lot.key ^ (79 * (k as u64 + 1));
            b.frame.return_m = 0.22 + 0.84 * sample(key ^ 507);
            b.frame.overhang_m = (0.13 + 0.44 * sample(key ^ 598)) * (1. - b.spall);
            let fracture = Fracture {
                member: b.frame.critical,
                audit: b.frame.audit,
                origin: level,
                demand: b.demand,
                capacity: b.capacity,
                settlement_m: b.frame.settlement_m,
                ..Fracture::default()
            };
            while b.levels >= level {
                let mut event = Failure::fall(map, now.seconds, id, k, b.levels);
                event.fracture = fracture;
                event.ground(map, &now.land, &now.cells);
                for frag in event.rubble {
                    let i = index(frag.p[0], frag.p[2]);
                    let c = &mut now.cells[i];
                    c.damage = unit(c.damage + 0.12 * frag.radius);
                    c.clog = unit(c.clog + 0.34 * frag.radius);
                    c.grass *= 0.78;
                    let mass = frag.radius.powi(3) * 2350.;
                    let energy = 9.81
                        * mass
                        * (crate::terrace_m(lot.x) + f32::from(b.levels) * FLOOR_M - frag.p[1])
                            .max(0.);
                    if c.tree > 0. {
                        now.land.bed[i].stand.injury(0.15 * energy);
                    }
                    now.remains[i].glass = unit(now.remains[i].glass + 0.42 * unit(energy / 4500.));
                }
                b.weathering.drop_floor(lot, b.levels);
                b.levels -= 1;
                b.ivy *= 0.56;
                let roof = &mut now.cells[lot.roof[k]];
                roof.damage = unit(roof.damage + 0.32);
                roof.seeds = unit(roof.seeds + 0.14);
                now.failures.push(event);
            }
            if b.levels == 0 {
                b.ivy = 0.;
                for &cell in &map.chunks[lot.block] {
                    let [x, z] = crate::center(cell);
                    if map.sites[cell].lot == Some(id) && lot.bay(x, z) == k {
                        now.cells[cell].exposed = true;
                        now.cells[cell].damage = 1.;
                    }
                }
            }
        }
    }
    now.land.receive(map, &now.failures[first..], &now.cells);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_neighbors_can_draw_without_a_single_ulp_of_overload() {
        for i in 0..2048 {
            let capacity = 0.53 + 0.29 * sample(i ^ 672);
            let mut checks = [Check {
                load: capacity + 0.18,
                limit: capacity,
                ..Check::default()
            }; 4];
            for n in [1, 2] {
                checks[n].load = capacity - 0.04 * sample(i ^ ((n as u64 + 3) * 812));
            }
            let total = |v: &[Check; 4]| v.iter().map(|c| f64::from(c.load)).sum::<f64>();
            let before = total(&checks);
            share(&mut checks, [0.; 4]);
            assert!(checks[1].load <= capacity && checks[2].load <= capacity);
            assert!((before - total(&checks)).abs() < 3.2e-7);
        }
    }
    #[test]
    fn a_missing_tie_cannot_take_the_same_share() {
        let mut checks = [Check {
            load: 0.20,
            limit: 0.6,
            ..Check::default()
        }; 4];
        checks[0].load = 0.67;
        let mut no_ties = checks;
        share(&mut checks, [0.; 4]);
        share(&mut no_ties, [1.; 4]);
        assert!(checks[0].load <= 0.6 && no_ties[0].load > 0.6);
    }
}
