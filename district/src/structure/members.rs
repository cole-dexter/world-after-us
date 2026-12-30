//! Current structural model. Results are dimensionless damage and demand
//! ratios. Member checks describe plausible interactions, not design limits.
use super::*;

// Tallest parcel allowed by the current street generator.
const STOREYS: usize = 8;

#[derive(Clone, Copy, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Deck {
    /// Persistent wetness behind the finish, slab damage and loss of bearing.
    pub damp: f32,
    pub slab: f32,
    pub joint: f32,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Weathering {
    pub carbonation_mm: f32,
    /// Concentration index at reinforcement depth, not a mass percentage.
    pub chloride: f32,
    pub mortar: f32,
    pub foundation: f32,
    pub connection: f32,
    /// Dry mineral inventory originating in this bay. These two reservoirs
    /// exclude timber, furnishings, steel and any pre-existing soil.
    pub rubble_kg: f32,
    pub fines_kg: f32,
    pub decks: [Deck; STOREYS],
}

impl Weathering {
    pub(super) fn valid(&self, lot: &Lot) -> bool {
        let max_mass = mineral_kg(lot) * lot.floors as f32 + 1.;
        (0. ..=500.).contains(&self.carbonation_mm)
            && (0. ..=max_mass).contains(&(self.rubble_kg + self.fines_kg))
            && self.rubble_kg >= 0.
            && self.fines_kg >= 0.
            && [self.chloride, self.mortar, self.foundation, self.connection]
                .into_iter()
                .all(|x| (0. ..=1.).contains(&x))
            && self.decks.iter().all(|d| {
                [d.damp, d.slab, d.joint]
                    .into_iter()
                    .all(|x| (0. ..=1.).contains(&x))
            })
    }

    pub(super) fn drop_floor(&mut self, lot: &Lot, levels: u8) {
        let total = mineral_kg(lot) * (lot.floors + 1 - levels) as f32;
        self.rubble_kg = (total - self.fines_kg).max(0.);
        self.decks[levels as usize - 1] = Deck::default();
        // A falling deck shocks the slab below. It is checked on the next
        // monthly update, preserving the bounded event rate.
        if levels > 1 {
            let lower = &mut self.decks[levels as usize - 2];
            lower.slab = unit(lower.slab + 0.084);
            lower.joint = unit(lower.joint + 0.12);
        }
    }

    fn fragment(&mut self, lot: &Lot, levels: u8, foot: Cell, met: Forcing) {
        let rate = 0.002
            + 0.003 * foot.wet
            + 0.018 * foot.wet * met.frost
            + 0.004 * foot.roots
            + 0.002 * self.mortar;
        let total = mineral_kg(lot) * (lot.floors - levels) as f32;
        self.rubble_kg *= 1. - rate / 12.;
        self.fines_kg = (total - self.rubble_kg).max(0.);
    }
}

/// Dry mineral mass per floor of one bay, converted from plan area and
/// equivalent thickness. The lighter wood buildings retain masonry walls.
pub fn mineral_kg(lot: &Lot) -> f32 {
    let thickness = match lot.style {
        Style::Market | Style::Terrace => 0.115,
        Style::Foundry | Style::Exchange => 0.245,
        _ => 0.185,
    };
    lot.w * lot.d * thickness * 2300.
}

pub(super) fn update(lot: &Lot, bays: &mut [Bay; 4], cells: &[Cell], met: Forcing) {
    age(lot, bays, cells, met);
    redistribute(bays);
}

pub(super) fn age(lot: &Lot, bays: &mut [Bay; 4], cells: &[Cell], met: Forcing) {
    let before = *bays;
    for (k, b) in bays.iter_mut().enumerate() {
        let foot = cells[lot.feet[k]];
        let roof = cells[lot.roof[k]];
        if b.levels < lot.floors {
            b.weathering.fragment(lot, b.levels, foot, met);
        }
        if b.levels == 0 {
            continue;
        }
        let key = lot.key ^ ((k as u64 + 1) * 43);
        let exposure = (0.62 + 0.72 * sample(key)) * (0.14 + 0.79 * sample(lot.key ^ 733));
        let time = exposure / 12.;
        let timber = matches!(lot.style, Style::Market | Style::Terrace);
        let wood = if timber { 0.28 } else { 0.15 };
        let neighbors = [before[k ^ 1], before[k ^ 2]];
        let open = neighbors
            .iter()
            .map(|n| b.levels.saturating_sub(n.levels) as f32)
            .sum::<f32>()
            / lot.floors as f32;
        // Stored cellar floodwater raises moisture in the lowest deck and
        // persistent saturation increases frost and footing damage.
        let flooded = unit(roof.cycle.basement_mm / 38.);
        let leak = roof.damage * (0.4 + 0.6 * roof.wet);
        let driven = unit(met.rain / 135.) * unit(met.wind / 9.) * (0.38 + 0.31 * open);
        b.damp = unit(
            0.65 * b.damp
                + 0.35
                    * (foot.wet * 0.48
                        + leak * 0.54
                        + b.ivy * 0.18
                        + met.rain * 0.00145
                        + 0.17 * driven
                        + 0.32 * flooded),
        );
        let vine_access = 0.22 + 0.78 * sample(key ^ 714);
        b.ivy = unit(
            b.ivy
                + (met.growing
                    * vine_access
                    * (0.24 * foot.scrub + 0.09 * foot.grass + 0.3 * b.ivy)
                    * (1. - b.ivy)
                    * (0.38 + b.damp)
                    - 0.008 * b.ivy)
                    / 12.,
        );

        let wet = b.damp;
        let w = &mut b.weathering;
        let marine = 0.5 + (lot.x + 120.) / 240.;
        // Diffusion-front approximation x² = integral(k² dt). Standing
        // water reduces gas exchange. Cracks shorten the path to the bar.
        let cover = (23. + 22. * sample(key ^ 370)) * (1. - 0.56 * b.crack);
        let k_mm = 2.1 + 3.5 * sample(key ^ 153);
        let aeration = 1. - 0.85 * (2. * wet - 1.).powi(2);
        w.carbonation_mm = (w.carbonation_mm.powi(2) + time * k_mm.powi(2) * aeration).sqrt();
        let salt = marine * (0.021 * wet + 0.013 * driven) * (31. / cover).powi(2);
        w.chloride = unit(w.chloride + time * salt * (1. - w.chloride));
        let carbon = unit(3. * (w.carbonation_mm / cover - 0.75));
        let pitting = unit(3. * (w.chloride - 0.25));
        let active = 0.13 + 0.87 * carbon.max(pitting);
        b.corrosion = unit(
            b.corrosion
                + time
                    * active
                    * (0.0007 + marine * wet * (0.008 + 0.018 * b.crack + 0.005 * pitting)),
        );

        let fungal = unit((wet - 0.21) * 2.3) * met.warmth;
        b.rot = unit(b.rot + time * (0.0008 + 0.028 * fungal + 0.002 * wet + 0.004 * b.ivy));
        let wet_thaw = met.frost * wet;
        w.mortar = unit(
            w.mortar
                + time
                    * (0.001 + 0.005 * wet + 0.024 * wet_thaw + 0.004 * w.chloride + 0.002 * b.ivy),
        );
        w.foundation = unit(
            w.foundation
                + time
                    * (0.0013 * foot.wet
                        + 0.0026 * foot.roots
                        + 0.005 * unit(foot.pool / 25.)
                        + 0.015 * foot.wet * met.frost
                        + flooded * (0.006 + 0.018 * met.frost)),
        );
        b.crack = unit(
            b.crack
                + time
                    * (0.0011
                        + 0.003 * foot.roots
                        + 0.017 * wet_thaw
                        + 0.006 * b.corrosion
                        + 0.002 * b.ivy
                        + 0.003 * leak
                        + 0.004 * w.foundation
                        + 0.002 * w.mortar),
        );
        b.spall = unit(
            b.spall
                + time
                    * unit((0.58 * b.crack + 0.42 * b.corrosion - 0.22) * 1.7)
                    * (0.008 + 0.014 * wet + 0.02 * met.frost),
        );

        // Per-storey joints and slabs. Leaks enter at the top and on
        // newly exposed sides, then penetrate damaged layers below.
        let mut seep = leak;
        let mut weakest = 0_f32;
        w.connection = 0.;
        for level in (0..b.levels as usize).rev() {
            let deck = &mut w.decks[level];
            let gaps = neighbors
                .iter()
                .filter(|n| n.levels as usize <= level)
                .count();
            let moisture = seep
                + 0.31 * driven * gaps as f32
                + 0.16 * wet
                + if level == 0 { 0.47 * flooded } else { 0. };
            deck.damp = unit(deck.damp * 0.72 + moisture * 0.28);
            seep = deck.damp * (0.12 + 0.58 * deck.slab + 0.25 * b.crack);
            let vulnerable = 0.84 + 0.32 * sample(key ^ (level + 45) as u64);
            let fungal = met.warmth * unit((deck.damp - 0.25) * 2.);
            let joist = if timber {
                0.023 * fungal
            } else {
                0.006 * fungal
            };
            deck.joint = unit(
                deck.joint
                    + time
                        * vulnerable
                        * (0.0007 + joist + 0.009 * deck.damp + 0.006 * b.corrosion),
            );
            deck.slab = unit(
                deck.slab
                    + time
                        * vulnerable
                        * (0.0008 + deck.damp * (0.007 + 0.017 * met.frost) + 0.007 * b.corrosion),
            );
            w.connection = w.connection.max(deck.joint);
            weakest = weakest.max(0.56 * deck.joint + 0.44 * deck.slab);
        }

        let column = 1.
            - 0.27 * b.crack
            - 0.33 * b.corrosion
            - 0.31 * b.spall
            - wood * b.rot
            - 0.08 * w.mortar
            - 0.08 * w.foundation;
        let bearing = 1. - 0.74 * weakest - 0.16 * w.mortar - 0.14 * w.foundation;
        b.capacity = unit(column.min(bearing));
        // A portion of the collapsed floor inventory remains on the
        // structure. Ice and rain impose comparable load per mm of water.
        let retained = w.rubble_kg / mineral_kg(lot);
        b.demand = 0.08
            + (0.40 + 0.11 * sample(key ^ 41)) * (b.levels as f32 + 0.17 * retained)
                / lot.floors as f32
            + 0.077 * open
            + 0.027 * b.ivy
            + 0.017 * unit(roof.pool / 20.)
            + 0.042 * unit(roof.snow / 160.)
            + 0.00024 * met.wind.min(18.).powi(2);
    }
}

// Each supporting node has at most two adjacent requests. Allocate no more
// than half of its pre-transfer reserve to each, without counting it twice.
fn redistribute(bays: &mut [Bay; 4]) {
    let initial = *bays;
    for (k, bay) in initial.iter().enumerate() {
        if bay.levels == 0 || bay.demand <= bay.capacity {
            continue;
        }
        let shares = [k ^ 1, k ^ 2].map(|n| {
            let support = initial[n];
            if support.levels < bay.levels {
                return 0.;
            }
            let continuity = 1. - bay.weathering.connection.max(support.weathering.connection);
            let reserve = (support.capacity - support.demand).max(0.);
            (0.5 * reserve).min(0.088 * continuity * continuity)
        });
        let total = shares[0] + shares[1];
        if total <= 0. {
            continue;
        }
        let ratio = ((bay.demand - bay.capacity + 0.0001) / total).min(1.);
        for (n, share) in [k ^ 1, k ^ 2].into_iter().zip(shares) {
            let moved = ratio * share;
            bays[k].demand -= moved;
            bays[n].demand += moved;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DEFAULT_SEED, District, Snapshot};

    #[test]
    fn overload_is_conserved_and_lenders_cannot_promise_the_same_reserve_twice() {
        let map = District::new(DEFAULT_SEED);
        let mut tied = Snapshot::fresh(&map).buildings[0];
        for (i, b) in tied.iter_mut().enumerate() {
            b.capacity = 0.50;
            b.demand = if i == 0 || i == 3 { 0.78 } else { 0.45 };
        }
        let mut broken = tied;
        broken[1].weathering.connection = 1.;
        redistribute(&mut broken);
        let load = |bays: &[Bay; 4]| bays.iter().map(|b| b.demand).sum::<f32>();
        let before = load(&tied);
        redistribute(&mut tied);
        assert!(tied[0].demand < broken[0].demand);
        assert_eq!(broken[1].demand, 0.45);
        assert!(tied[1].demand <= tied[1].capacity + 1e-6);
        assert!((load(&tied) - before).abs() < 1e-6 && (load(&broken) - before).abs() < 1e-6);
    }

    #[test]
    fn leak_descends_and_snow_load_adds_demand() {
        let map = District::new(DEFAULT_SEED);
        let lot = &map.lots[0];
        let mut state = Snapshot::fresh(&map);
        let roof = &mut state.cells[lot.roof[0]];
        roof.wet = 1.;
        roof.damage = 1.;
        let met = Forcing {
            warmth: 1.,
            ..Default::default()
        };
        for _ in 0..36 {
            update(lot, &mut state.buildings[0], &state.cells, met);
        }
        let mut clear = state.buildings[0];
        let deck = &clear[0].weathering.decks;
        assert!(deck[lot.floors as usize - 1].joint > deck[0].joint);
        assert!(deck[0].damp > 0. && clear[0].weathering.chloride > 0.);
        assert!(clear[0].weathering.carbonation_mm > 0.);
        update(lot, &mut clear, &state.cells, met);
        state.cells[lot.roof[0]].snow = 80.;
        update(lot, &mut state.buildings[0], &state.cells, met);
        assert!(state.buildings[0][0].demand > clear[0].demand);
    }

    #[test]
    fn no_mineral_mass_disappears_between_falls_or_during_fragmentation() {
        let map = District::new(DEFAULT_SEED);
        let lot = &map.lots[0];
        let mut w = Weathering::default();
        for level in (1..=lot.floors).rev() {
            w.drop_floor(lot, level);
            let expected = (lot.floors + 1 - level) as f32 * mineral_kg(lot);
            let rubble = w.rubble_kg;
            for _ in 0..600 {
                w.fragment(lot, level - 1, Cell::default(), Forcing::default());
                assert!(w.valid(lot));
                assert!((w.rubble_kg + w.fines_kg - expected).abs() < 0.1);
            }
            assert!(w.rubble_kg < rubble);
        }
    }
}
