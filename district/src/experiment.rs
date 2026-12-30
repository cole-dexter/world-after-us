//! Matched perturbations. Odd trials reduce a single factor, even trials
//! increase the same factor. Climate, materials, geometry and seed stay paired.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Parameters {
    pub member_decay: f32,
    pub steel: f32,
    pub settlement: f32,
    pub wash: f32,
    pub pipe: f32,
    pub crown: f32,
    pub rot: f32,
    pub transport: f32,
    pub supply: f32,
}

pub const FACTORS: [&str; 9] = [
    "Member weathering",
    "Steel penetration",
    "Consolidation",
    "Mineral wash",
    "Pipe degradation",
    "Tree increment",
    "Wood respiration",
    "Seepage rate",
    "Tidal sediment",
];
pub const TRIALS: u8 = 18;

impl Parameters {
    pub fn trial(n: u8) -> Self {
        let mut p = [1.; 9];
        if (1..=TRIALS).contains(&n) {
            let slot = ((n - 1) / 2) as usize;
            let range = [0.22, 0.35, 0.30, 0.50, 0.40, 0.24, 0.38, 0.40, 0.50][slot];
            p[slot] += if n.is_multiple_of(2) { range } else { -range };
        }
        let [
            member_decay,
            steel,
            settlement,
            wash,
            pipe,
            crown,
            rot,
            transport,
            supply,
        ] = p;
        Self {
            member_decay,
            steel,
            settlement,
            wash,
            pipe,
            crown,
            rot,
            transport,
            supply,
        }
    }
    pub fn label(n: u8) -> String {
        if !(1..=TRIALS).contains(&n) {
            return "Reference".into();
        }
        format!(
            "{} {}",
            FACTORS[((n - 1) / 2) as usize],
            if n.is_multiple_of(2) { "high" } else { "low" }
        )
    }
}
