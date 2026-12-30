//! Reconstruct crown appearance from the current growing season's weather.
//! Replay starts at dormancy in February, even for the opening May scene.
use super::{Climate, DAY, LIMIT, START, YEAR, temperature};
use crate::{Species, declination, solar_direction, unit};

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Phenology {
    /// Fraction of a fully developed crown carrying leaves.
    pub leaves: f32,
    /// Fraction of foliage showing senescent colour.
    pub colour: f32,
    /// Fraction of the full crown shed during the preceding 24 days.
    pub fall: f32,
    /// Visual weight of fresh spring growth.
    pub flush: f32,
}

// Model units at half spring opening, half autumn colour and half leaf
// drop. Oak, maple and birch use 2002–2013 Harvard Forest fits. Pine,
// willow, the daylight gates and transition widths remain illustrative.
const MIDPOINTS: [[f32; 3]; 5] = [
    [177., 17., 33.],  // oak
    [186., 8., 16.],   // maple
    [185., 0., 0.],    // evergreen pine
    [204., 11., 19.],  // birch
    [104., 10.5, 34.], // willow
];
const CRITICAL_HOURS: [f32; 5] = [12.50, 12.85, 0., 13.03, 12.28];

fn ramp(lo: f32, hi: f32, value: f32) -> f32 {
    let x = unit((value - lo) / (hi - lo));
    x * x * (3. - 2. * x)
}

fn daylight(date: u64) -> f32 {
    let dec = declination((date % 360) as f32 + 0.5);
    // Solar height is a cosine about noon. Recover its offset at 06:00
    // and its amplitude from the same sun path used to light the street.
    let offset = solar_direction(6., dec)[1];
    let amplitude = solar_direction(12., dec)[1] - offset;
    let angle = (-offset / amplitude).clamp(-1., 1.).acos();
    24. * angle / std::f32::consts::PI
}

#[derive(Default)]
struct Autumn {
    age: f32,
    loss: f32,
    prior_loss: f32,
}

impl Autumn {
    fn advance(&mut self, light: f32, hours: f32, temp: f32, wind: f32, dt: f32, prior: f32) {
        let short = unit((hours - light) / 1.55);
        let frost = unit(-temp / 3.);
        let ageing = short * (0.64 + 0.54 * unit((16. - temp) / 12.) + 1.6 * frost);
        let stripping = ageing * (1. + 0.48 * unit((wind - 5.) / 4.));
        self.age += ageing * dt;
        self.loss += stripping * dt;
        self.prior_loss += stripping * prior;
    }
}

#[derive(Default)]
struct Season {
    heat: f32,
    autumn: [Autumn; 5],
}

impl Season {
    fn add(&mut self, last: super::Day, day: super::Day, date: u64, now: u64, start: u64) {
        const INTERVAL: u64 = 3 * 3600;
        let recent = now - 24 * DAY;
        let stamp = date * DAY;
        let light = daylight(date);
        let spring = stamp < start + 130 * DAY;
        let gate = ramp(10.5, 12.5, light);
        for i in 0..8 {
            let t = stamp + i * INTERVAL;
            if t >= now {
                break;
            }
            let span = (now - t).min(INTERVAL);
            let dt = span as f32 / DAY as f32;
            let hour = ((t - stamp) as f32 + 0.5 * span as f32) / 3600.;
            let temp = temperature(last, day, hour);
            if spring {
                self.heat += gate * (temp - 5.).max(0.) * dt;
            } else {
                let prior = recent.saturating_sub(t).min(span) as f32 / DAY as f32;
                let wind = last.wind + (day.wind - last.wind) * (hour / 8.).min(1.);
                for (a, critical) in self.autumn.iter_mut().zip(CRITICAL_HOURS) {
                    a.advance(light, critical, temp, wind, dt, prior);
                }
            }
        }
    }
}

/// Crown state in SPECIES order, derived from seeded weather history.
/// Work is bounded by one year, even for a cold jump to year 1,000.
/// No mass is added to the ecosystem's existing litter inventory.
pub fn phenology(seed: u64, climate: Climate, seconds: u64) -> [Phenology; 5] {
    const DORMANCY: u64 = 40 * DAY;
    let now = START + seconds.min(LIMIT);
    let start = now - (now - DORMANCY) % YEAR;
    let mut season = Season::default();
    let mut last = climate.day(seed, start / DAY - 1);
    for date in start / DAY..now.div_ceil(DAY) {
        let day = climate.day(seed, date);
        season.add(last, day, date, now, start);
        last = day;
    }
    let Season { heat, autumn } = season;
    std::array::from_fn(|i| {
        let [opening, pigment, drop] = MIDPOINTS[i];
        let threshold = opening - 57.;
        let shed = drop - 13.;
        let opened = ramp(threshold, threshold + 114., heat);
        let flush = ramp(threshold, threshold + 71., heat)
            * (1. - ramp(threshold + 100., threshold + 306., heat));
        if i == Species::Pine as usize {
            return Phenology {
                leaves: 1.,
                flush: 0.34 * flush,
                ..Default::default()
            };
        }
        let a = &autumn[i];
        let lost = ramp(shed, shed + 26., a.loss);
        let leaves = opened * (1. - lost);
        let width = pigment.min(8.5);
        Phenology {
            leaves,
            colour: ramp(pigment - width, pigment + width, a.age) * ramp(0., 0.05, leaves),
            fall: opened * (lost - ramp(shed, shed + 26., a.prior_loss)),
            flush,
        }
    })
}

#[cfg(test)]
#[path = "phenology_fit.rs"]
mod fit;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DEFAULT_SEED;

    #[test]
    fn daylight_and_dormancy_follow_the_solar_year() {
        assert!((daylight(80) - 12.).abs() < 0.04);
        assert!(daylight(170) > 15. && daylight(350) < 9.);
        for day in [270, 290, 320, 360, 400] {
            let t = day * DAY - START;
            let before = phenology(DEFAULT_SEED, Climate::Bellwater, t - 1);
            let after = phenology(DEFAULT_SEED, Climate::Bellwater, t);
            for (a, b) in before.into_iter().zip(after) {
                assert!((a.leaves - b.leaves).abs() < 1e-5);
                assert!((a.fall - b.fall).abs() < 1e-5);
                assert!((a.colour - b.colour).abs() < 1e-5);
                assert!((a.flush - b.flush).abs() < 1e-5);
            }
        }
    }

    #[test]
    fn rewind_recovers_the_same_cohorts_and_litter_without_a_save() {
        for climate in [
            Climate::Bellwater,
            Climate::Portland,
            Climate::Warm,
            Climate::HighWater,
            Climate::Historical,
        ] {
            let at = |t| phenology(DEFAULT_SEED, climate, t);
            let early = at(150 * DAY);
            for t in [
                0,
                135 * DAY,
                160 * DAY,
                170 * DAY,
                239 * DAY,
                335 * DAY,
                LIMIT,
            ] {
                for (i, p) in at(t).into_iter().enumerate() {
                    for x in [p.leaves, p.colour, p.fall, p.flush] {
                        assert!((0. ..=1.).contains(&x));
                    }
                    if i == Species::Pine as usize {
                        assert_eq!((p.leaves, p.colour, p.fall), (1., 0., 0.));
                    } else if t == 239 * DAY {
                        assert_eq!(p, Phenology::default());
                    }
                }
            }
            assert_eq!(early, at(150 * DAY));
        }
    }

    #[test]
    fn leaf_out_follows_heat_and_fall_tracks_the_lost_fraction() {
        let at = |c, d| phenology(DEFAULT_SEED, c, d * DAY);
        let projected = at(Climate::Warm, 342);
        let reference = at(Climate::Portland, 342);
        assert!(projected[1].leaves > reference[1].leaves);
        assert_eq!(reference, at(Climate::HighWater, 342));
        let late = at(Climate::Bellwater, 135);
        assert!(late[3].fall > late[0].fall && late[1].colour > 0.9);
        for (new, old) in late.into_iter().zip(at(Climate::Bellwater, 111)) {
            assert!((old.leaves - new.leaves - new.fall).abs() < 0.001);
        }
    }

    #[test]
    fn frost_advances_colour_wind_accelerates_detachment() {
        let mut mild = Autumn::default();
        let mut frost = Autumn::default();
        let mut windy = Autumn::default();
        mild.advance(10., 12., 8., 1., 1., 0.);
        frost.advance(10., 12., -3., 1., 1., 0.);
        windy.advance(10., 12., 8., 10., 1., 0.);
        assert!(frost.age > mild.age);
        assert_eq!(windy.age, mild.age);
        assert!(windy.loss > mild.loss);
    }
}
