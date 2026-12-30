//! Geometry derives from the same immutable snapshot read by the inspector.
//! A block compiles on the async pool. Entities own strong references only
//! while their block (and relevant level of detail) is resident.
pub(crate) mod architecture;
mod botany;
mod debris;
mod drift;
pub use drift::flutter;
mod harbour;
mod headlands;
mod horizon;
mod letters;
mod mesh;
pub(crate) mod observations;
mod snow;
mod streaming;
mod streets;
pub(crate) mod surfaces;
mod terrain;
pub use debris::{Flight, play};
pub(crate) use mesh::FINISHES;
pub use mesh::{Canvas, Finish, ink};
pub use streaming::*;
pub use surfaces::Palette;
pub(crate) use terrain::datum as footing;

use bevy::prelude::*;
use district::{District, Snapshot};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Detail {
    Near,
    Middle,
    #[default]
    Far,
}
#[derive(Clone, Copy)]
pub struct Scene<'a> {
    pub block: usize,
    pub detail: Detail,
    pub map: &'a District,
    pub state: &'a Snapshot,
}
impl Scene<'_> {
    fn near(self) -> bool {
        self.detail == Detail::Near
    }
    fn far(self) -> bool {
        self.detail == Detail::Far
    }
}

/// Walkers slide against facades and the same street fixtures, trunks and
/// rubble used by the renderer. Flight deliberately has no such restrictions.
pub fn blocked(map: &District, state: &Snapshot, x: f32, z: f32) -> bool {
    use district::{HALF_X, HALF_Z, block_at, index};
    const R: f32 = 0.24;
    if x.abs() > HALF_X - 0.9 || z.abs() > HALF_Z - 0.9 {
        return true;
    }
    let block = block_at(x, z);
    for (id, l) in map
        .lots
        .iter()
        .enumerate()
        .filter(|(_, l)| l.block == block)
    {
        if (x - l.x).abs() < l.w + R
            && (z - l.z).abs() < l.d + R
            && state.buildings[id][l.bay(x, z)].levels > 0
        {
            return true;
        }
    }
    // A tram straddles the x=0 boundary. Sample the same prop (and the
    // same weathered frame) even when approaching from the western block.
    let hits = |id| {
        streets::fixtures(id, map.seed).iter().any(|p| {
            (x - p.base.x).abs() < p.half.x + R
                && (z - p.base.z).abs() < p.half.y + R
                && streets::solid(p, map, state)
        })
    };
    if hits(block) || (x < 0. && x > -1.31 - R && hits(block_at(0., z))) {
        return true;
    }
    let i = index(x, z);
    let c = &state.cells[i];
    let tree = botany::root(i, map.sites[i]);
    let (solid, radius) = state
        .land
        .bed
        .get(i)
        .map_or((c.tree > 0.18, botany::growth(c) * 0.25), |b| {
            (b.stand.dbh_cm >= 5., b.stand.dbh_cm * 0.0055)
        });
    if solid && (x - tree.x).hypot(z - tree.z) < R + radius {
        return true;
    }
    state
        .failures
        .iter()
        .rev()
        .filter(|e| map.lots[e.lot].block == block)
        .any(|e| {
            e.rubble.iter().enumerate().any(|(j, piece)| {
                if piece.radius <= 0.37
                    || (piece.p[0] - x).abs() >= piece.radius + R
                    || (piece.p[2] - z).abs() >= piece.radius + R
                {
                    return false;
                }
                debris::settled_fragment(state, e, j).is_some_and(|(p, radius)| {
                    let h = p.y - state.land.elevation(x, z) - map.sites[i].surface.height();
                    radius > 0.37
                        && h < 1.
                        && h + 0.63 * radius > 0.14
                        && (p.x - x).hypot(p.z - z) < radius + R
                })
            })
        })
}

#[cfg(test)]
mod decay_tests {
    use super::*;
    use district::{BLOCKS, DEFAULT_SEED, LIMIT, Timeline, index};

    #[test]
    fn both_sides_of_tram_and_parked_car_clear_as_their_frames_fail() {
        let mut t = Timeline::new(DEFAULT_SEED);
        for (x, z) in [(0., -9.8), (4.64, 11.72)] {
            for offset in [-0.24, 0.24] {
                assert!(blocked(&t.map, &t.now, x + offset, z));
            }
            let wear = &mut t.now.remains[index(x, z)];
            wear.loss_mm = 9.;
            wear.cover_mm = 230.;
            for offset in [-0.24, 0.24] {
                assert!(!blocked(&t.map, &t.now, x + offset, z));
            }
        }
    }

    #[test]
    fn millennium_keeps_the_history_but_releases_the_street() {
        let mut t = Timeline::new(DEFAULT_SEED);
        t.seek(LIMIT);
        let mut vehicles = 0;
        for block in 0..BLOCKS {
            for prop in streets::fixtures(block, DEFAULT_SEED) {
                if matches!(prop.what, streets::Fixture::Car | streets::Fixture::Tram) {
                    vehicles += 1;
                    assert!(
                        !streets::solid(&prop, &t.map, &t.now),
                        "{:?} frame at {:?}",
                        prop.what,
                        prop.base
                    );
                }
            }
        }
        let road: Vec<_> = t
            .map
            .sites
            .iter()
            .zip(&t.now.remains)
            .filter(|(s, _)| s.surface.road())
            .collect();
        let broken = road.iter().filter(|(_, r)| r.breakup > 0.95).count();
        let obstructions = t
            .now
            .failures
            .iter()
            .flat_map(|e| {
                e.rubble
                    .iter()
                    .enumerate()
                    .filter_map(|(j, _)| debris::settled_fragment(&t.now, e, j))
            })
            .filter(|(_, r)| *r > 0.37)
            .count();
        println!(
            "{vehicles} retired vehicles, {broken}/{} road cells over 95% fragmented, {obstructions} large fragments",
            road.len()
        );
        assert!(vehicles > 20);
        assert!(broken * 100 > road.len() * 95);
        assert_eq!(t.now.statistics().standing, 0);
        assert!(t.now.failures.len() > 1000);
        assert_eq!(obstructions, 0);
    }
}
