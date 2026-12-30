//! Immutable spatial inputs. A parcel is split into four connected structural bays.
//! Roads and runoff use the same coordinates as the visible paving and walls.

use crate::{hash, sample};

pub const DEFAULT_SEED: u64 = 1979;
pub const BLOCKS_X: usize = 4;
pub const BLOCKS_Z: usize = 5;
pub const BLOCKS: usize = BLOCKS_X * BLOCKS_Z;
pub const CELL_M: f32 = 4.;
pub const PITCH: f32 = 60.;
pub const W: usize = 15 * BLOCKS_X + 1;
pub const H: usize = 15 * BLOCKS_Z + 1;
pub const CELLS: usize = W * H;
pub const HALF_X: f32 = BLOCKS_X as f32 * PITCH * 0.5;
pub const HALF_Z: f32 = BLOCKS_Z as f32 * PITCH * 0.5;
pub const FLOOR_M: f32 = 3.45;
pub const CURB_M: f32 = 0.16;

pub fn block_center(id: usize) -> [f32; 2] {
    [
        (id % BLOCKS_X) as f32 * PITCH - HALF_X + 30.,
        (id / BLOCKS_X) as f32 * PITCH - HALF_Z + 30.,
    ]
}
pub fn block_at(x: f32, z: f32) -> usize {
    (((x + HALF_X) / PITCH) as usize).min(BLOCKS_X - 1)
        + BLOCKS_X * (((z + HALF_Z) / PITCH) as usize).min(BLOCKS_Z - 1)
}
pub fn center(i: usize) -> [f32; 2] {
    [
        (i % W) as f32 * CELL_M - HALF_X,
        (i / W) as f32 * CELL_M - HALF_Z,
    ]
}
pub fn index(x: f32, z: f32) -> usize {
    (((x + HALF_X) / CELL_M).round() as usize).min(W - 1)
        + W * (((z + HALF_Z) / CELL_M).round() as usize).min(H - 1)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Surface {
    Asphalt,
    Tramway,
    Pavement,
    Garden,
    Planter,
    Roof,
}

impl Surface {
    pub fn road(self) -> bool {
        matches!(self, Self::Asphalt | Self::Tramway)
    }
    pub fn soil(self) -> bool {
        matches!(self, Self::Garden | Self::Planter)
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Asphalt => "Asphalt",
            Self::Tramway => "Track bed",
            Self::Pavement => "Paving stone",
            Self::Garden => "Garden",
            Self::Planter => "Tree pit",
            Self::Roof => "Roof",
        }
    }
    pub fn height(self) -> f32 {
        if self.road() { 0. } else { CURB_M }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Exchange,
    Cinema,
    Market,
    Hotel,
    Tenement,
    Foundry,
    Terrace,
    Arcade,
}
impl Style {
    pub fn label(self) -> &'static str {
        match self {
            Self::Exchange => "Tide exchange",
            Self::Cinema => "Oriel cinema",
            Self::Market => "Covered market",
            Self::Hotel => "Hotel Maris",
            Self::Tenement => "Brick tenement",
            Self::Foundry => "Works",
            Self::Terrace => "Terrace",
            Self::Arcade => "Arcade",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Lot {
    pub block: usize,
    pub corner: usize,
    pub x: f32,
    pub z: f32,
    /// Half extents of this building.
    pub w: f32,
    pub d: f32,
    pub floors: u8,
    pub style: Style,
    pub key: u64,
    /// Adjacent ground sample for each corner column.
    pub feet: [usize; 4],
    pub roof: [usize; 4],
}

impl Lot {
    pub fn bay(&self, x: f32, z: f32) -> usize {
        usize::from(x > self.x) + 2 * usize::from(z > self.z)
    }
    pub fn bay_center(&self, k: usize) -> [f32; 2] {
        [
            self.x + sign(k, 1) * self.w * 0.5,
            self.z + sign(k, 2) * self.d * 0.5,
        ]
    }
    pub fn contains(&self, x: f32, z: f32) -> bool {
        (x - self.x).abs() < self.w && (z - self.z).abs() < self.d
    }
}

pub fn sign(k: usize, bit: usize) -> f32 {
    if k & bit == 0 { -1. } else { 1. }
}

fn parcel(seed: u64, block: usize, corner: usize) -> Option<Lot> {
    use Style::*;
    let [bx, bz] = block_center(block);
    let key = hash(seed ^ (((block * 4 + corner) as u64 + 1) * 171_257));
    let typ = hash(key);
    let (style, floors) = match (block, corner) {
        (6, 2) => (Exchange, 6),
        (10, 0) => (Cinema, 3),
        (9, 3) => (Arcade, 4),
        (9, 1) => (Terrace, 5),
        (5, 3) => (Hotel, 7),
        (10, 2) | (5, 1) | (5, 0) | (11, 1) | (11, 3) | (14, 0) | (3, _) => return None,
        (13, 1) => (Market, 2),
        (_, _) if (block == 0 || block == 15 || block == 12) && corner % 2 == 0 => (Foundry, 3),
        _ => match typ % 13 {
            0 if block != 6 && block != 9 && block != 10 => return None,
            1..=2 => (Arcade, 3 + (typ / 19 % 3) as u8),
            3..=6 => (Terrace, 3 + (typ / 19 % 4) as u8),
            7 if block % 4 == 3 => (Foundry, 2),
            _ => (Tenement, 4 + (typ / 19 % 5) as u8),
        },
    };
    let w = if typ & 16 != 0 || matches!(style, Cinema | Exchange | Market) {
        10.
    } else {
        8.
    };
    let d = if typ & 64 != 0 || matches!(style, Cinema | Exchange | Market) {
        10.
    } else {
        8.
    };
    let x = bx + (20. - w) * sign(corner, 1);
    let z = bz + (20. - d) * sign(corner, 2);
    let roof = std::array::from_fn(|k| index(x + (w - 2.) * sign(k, 1), z + (d - 2.) * sign(k, 2)));
    let feet = std::array::from_fn(|k| {
        let sx = sign(k, 1);
        let sz = sign(k, 2);
        if k & 1 == corner & 1 || (w < 10. && k & 2 != corner & 2) {
            index(x + (w + 2.) * sx, z + (d - 2.) * sz)
        } else {
            index(x + (w - 2.) * sx, z + (d + 2.) * sign(corner, 2))
        }
    });
    Some(Lot {
        block,
        corner,
        x,
        z,
        w,
        d,
        floors,
        key,
        style,
        feet,
        roof,
    })
}

#[derive(Clone, Copy, Debug)]
pub struct Site {
    pub surface: Surface,
    pub lot: Option<usize>,
    /// A closed boundary uses self as its ghost neighbour.
    pub neighbors: [usize; 4],
    pub outlet: usize,
    pub drain: bool,
    pub light: f32,
    pub grade: f32,
    /// Relative salt exposure, increasing eastward toward the docks.
    pub salt: f32,
    pub key: u64,
    pub low_point: f32,
    /// Available rooting depth beneath the wearing layer, metres.
    pub depth: f32,
    /// Fraction of buried pipe capacity still open.
    pub pipe: f32,
    /// Salt and waterlogging stress in the current interval.
    pub coastal_stress: f32,
    pub meadow: f32,
    /// Fractional closure above this sample, by species. Rebuilt from
    /// overlapping crowns on the same cadence as the terrain cache.
    pub canopy: [f32; 5],
}

#[derive(Clone, Debug)]
pub struct District {
    pub seed: u64,
    pub lots: Vec<Lot>,
    pub sites: Vec<Site>,
    pub chunks: [Vec<usize>; BLOCKS],
}
impl District {
    pub fn new(seed: u64) -> Self {
        let lots: Vec<_> = (0..BLOCKS)
            .flat_map(|b| (0..4).filter_map(move |c| parcel(seed, b, c)))
            .collect();
        let mut chunks: [Vec<usize>; BLOCKS] = std::array::from_fn(|_| Vec::new());
        let mut sites = Vec::with_capacity(CELLS);
        for i in 0..CELLS {
            let [x, z] = center(i);
            let block = block_at(x, z);
            chunks[block].push(i);
            let [bx, bz] = block_center(block);
            let dx = 30. - (x - bx).abs();
            let dz = 30. - (z - bz).abs();
            let edge = dx.min(dz);
            let key = hash(seed ^ ((i as u64 + 1) * 89_231));
            let lot = lots.iter().position(|l| l.contains(x, z));
            let surface = if lot.is_some() {
                Surface::Roof
            } else if x == 0. {
                Surface::Tramway
            } else if edge < 6. {
                Surface::Asphalt
            } else if edge == 8. && dx.max(dz) >= 16. && (i % 4 == 0 || (x == 8. && z == 10.)) {
                Surface::Planter
            } else if edge == 8. {
                Surface::Pavement
            } else {
                Surface::Garden
            };
            let neighbors = [
                if i.is_multiple_of(W) { i } else { i - 1 },
                if i % W == W - 1 { i } else { i + 1 },
                if i < W { i } else { i - W },
                if i >= CELLS - W { i } else { i + W },
            ];
            // Synthetic crossfall (mm). Street crowns shed to the gutter.
            let low_point = sample(key ^ 1);
            let grade = match surface {
                Surface::Roof => 1_000.,
                Surface::Asphalt | Surface::Tramway => (4. - edge) * 4.,
                _ => CURB_M * 1000.,
            } + 12. * low_point
                - 0.16 * x;
            let drain = edge == 4. && (dx.max(dz) == 8. || i % 9 == 1);
            let light = if let Some(l) = lot {
                0.7 + sample(lots[l].key) * 0.3
            } else {
                (1.02
                    - lots
                        .iter()
                        .map(|l| {
                            let side = (l.x - x).abs() - l.w;
                            let south = l.z - z - l.d;
                            if south > 0. && side < 5. {
                                (l.floors as f32 * FLOOR_M - south).clamp(0., 20.) * 0.028
                            } else {
                                0.
                            }
                        })
                        .fold(0., f32::max)
                    - sample(key) * 0.14)
                    .clamp(0.3, 1.)
            };
            let depth = match surface {
                Surface::Tramway => 0.08 + sample(key ^ 692) * 0.24,
                Surface::Asphalt => 0.19 + sample(key ^ 692).powi(2) * 0.86,
                Surface::Pavement => 0.29 + sample(key ^ 692) * 0.92,
                Surface::Roof => 0.23 + sample(key ^ 692) * 0.78,
                _ => 0.79 + sample(key ^ 692) * 0.69,
            };
            sites.push(Site {
                depth,
                pipe: 1.,
                coastal_stress: 0.,
                meadow: 0.,
                canopy: [0.; 5],
                surface,
                lot,
                neighbors,
                outlet: i,
                drain,
                light,
                grade,
                salt: 1. + 0.31 * x / HALF_X,
                key,
                low_point,
            });
        }
        for i in 0..CELLS {
            let s = sites[i];
            sites[i].outlet = if let Some(l) = s.lot {
                let [x, z] = center(i);
                lots[l].feet[lots[l].bay(x, z)]
            } else {
                let mut target = i;
                for n in s.neighbors {
                    if sites[n].grade < sites[target].grade {
                        target = n;
                    }
                }
                target
            };
        }
        Self {
            seed,
            lots,
            sites,
            chunks,
        }
    }
}
