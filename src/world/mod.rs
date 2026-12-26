//! Geometry derives from the same immutable snapshot read by the inspector.
//! A block compiles on the async pool. Entities own strong references only
//! while their block (and relevant level of detail) is resident.
mod architecture;
mod botany;
mod debris;
mod harbour;
mod horizon;
mod letters;
mod mesh;
mod snow;
mod streaming;
mod streets;
pub(crate) mod surfaces;
pub use debris::{Flight, play};
pub use mesh::{Canvas, Finish, ink};
pub use streaming::*;
pub use surfaces::Palette;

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
    for p in streets::fixtures(block, map.seed) {
        if (x - p.base.x).abs() < p.half.x + R && (z - p.base.z).abs() < p.half.y + R {
            return true;
        }
    }
    // The tram straddles the block boundary at x=0.
    if x.abs() < 1.31 + R && streets::TRAMS.iter().any(|p| (z - p).abs() < 5.73 + R) {
        return true;
    }
    let i = index(x, z);
    let c = &state.cells[i];
    let tree = botany::root(i, map.sites[i]);
    if c.tree > 0.18 && (x - tree.x).hypot(z - tree.z) < R + botany::growth(c) * 0.25 {
        return true;
    }
    state
        .failures
        .iter()
        .rev()
        .filter(|e| map.lots[e.lot].block == block)
        .any(|e| {
            e.rubble.iter().any(|piece| {
                piece.radius > 0.37
                    && piece.p[1] < 1.
                    && (piece.p[0] - x).hypot(piece.p[2] - z) < piece.radius + R
            })
        })
}
