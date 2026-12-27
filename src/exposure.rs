//! Smooth only the visual signal during fast travel. A month per second can
//! otherwise alternate bright sun and a storm on consecutive display frames.
//! The inspector and every simulation step always use the unfiltered weather.
use crate::{archive::Settings, clock::Session};
use bevy::prelude::*;
use district::{Climate, Weather};

// A sub-tick optical response. Reconstruct from the same rain as the
// district. The minimum drying rate removes a full film within eight hours.
const FILM_MM: f32 = 0.45;
fn film_step(mm: f32, w: Weather, hours: f32) -> f32 {
    let liquid = w.rain_mm_h * (1. - w.solid_fraction);
    let drying = 0.06
        + 0.018 * w.wind_ms
        + w.sun_height.max(0.) * (1. - 0.64 * w.cloud) * (0.12 + w.temp_c.max(0.) * 0.012);
    (mm + (liquid - drying) * hours).clamp(0., FILM_MM)
}

fn road_film(scenario: Climate, seed: u64, seconds: u64) -> f32 {
    let mut t = seconds.saturating_sub(8 * 3600);
    let mut mm = 0.;
    while t < seconds {
        let next = (t - t % 300 + 300).min(seconds);
        mm = film_step(
            mm,
            scenario.weather(seed, t.midpoint(next)),
            (next - t) as f32 / 3600.,
        );
        t = next;
    }
    mm / FILM_MM
}

#[derive(Resource, Clone, Copy)]
pub struct Exposure {
    pub air: Weather,
    pub canopy: [district::Phenology; 5],
    pub pavement: f32,
    pub cloud_x: f32,
    generation: u64,
    when: u64,
    following: bool,
}

impl Exposure {
    pub fn at(scenario: Climate, seed: u64, generation: u64, seconds: u64) -> Self {
        let air = scenario.weather(seed, seconds);
        Self {
            air,
            pavement: road_film(scenario, seed, seconds),
            canopy: district::phenology(seed, scenario, seconds),
            // Project the lower layer 505 m above the street. A west
            // wind carries the cloud shadow east (about 4.25 m/s).
            cloud_x: -((seconds % 11_232) as f32) * (138. / 11_232.),
            generation,
            when: seconds,
            following: false,
        }
    }

    pub(crate) fn track(&mut self, sample: Self, elapsed: f32, motion: bool) {
        if self.generation != sample.generation {
            *self = sample;
            return;
        }
        let dt = elapsed.min(0.18);
        let blend = 1. - (-dt * if motion { 2.6 } else { 1.7 }).exp();
        let mix = |a: f32, b: f32| a + (b - a) * blend;
        let a = &mut self.air;
        let b = sample.air;
        // Hour is circular. The path from 23:59 to 00:01 crosses midnight.
        let delta = (b.hour - a.hour + 12.).rem_euclid(24.) - 12.;
        a.hour = (a.hour + delta * blend).rem_euclid(24.);
        a.cloud = mix(a.cloud, b.cloud);
        a.temp_c = mix(a.temp_c, b.temp_c);
        // Match the humidity-dependent phase already used by the solver.
        // Blending the rates separately keeps dry time from diluting snow.
        let solid_rate = mix(
            a.rain_mm_h * a.solid_fraction,
            b.rain_mm_h * b.solid_fraction,
        );
        a.rain_mm_h = mix(a.rain_mm_h, b.rain_mm_h);
        a.solid_fraction = if a.rain_mm_h > 1e-5 {
            (solid_rate / a.rain_mm_h).clamp(0., 1.)
        } else {
            b.solid_fraction
        };
        a.summer = mix(a.summer, b.summer);
        a.sun_height = mix(a.sun_height, b.sun_height);
        a.declination = mix(a.declination, b.declination);
        a.daylight = mix(a.daylight, b.daylight);
        a.wind_ms = mix(a.wind_ms, b.wind_ms);
        self.pavement = mix(self.pavement, sample.pavement);
        for (prev, next) in self.canopy.iter_mut().zip(sample.canopy) {
            prev.leaves = mix(prev.leaves, next.leaves);
            prev.colour = mix(prev.colour, next.colour);
            prev.fall = mix(prev.fall, next.fall);
            prev.flush = mix(prev.flush, next.flush);
        }
        if motion && self.when != sample.when {
            self.cloud_x = -(-self.cloud_x + dt * a.wind_ms * (1.46 / 505.)).rem_euclid(138.);
        }
        self.when = sample.when;
        self.following = true;
    }
}

/// Blocks and local reflection probes share a five-day cache key. Their
/// leaves must be independent of when the observer entered that interval.
pub(crate) fn mesh_canopy(snapshot: &district::Snapshot) -> [district::Phenology; 5] {
    let start = snapshot.seconds / district::STEP * district::STEP;
    district::phenology(snapshot.seed, snapshot.climate, start)
}

pub fn adapt(
    session: Res<Session>,
    time: Res<Time<Real>>,
    settings: Res<Settings>,
    mut view: ResMut<Exposure>,
    track: Res<crate::sequence::Sequence>,
) {
    if let Some(frame) = track.sky() {
        *view = frame;
        return;
    }
    let rapid = session.seeking || (!session.dial.paused && session.dial.rate >= 3);
    if !rapid
        && !view.following
        && view.when == session.shown
        && view.generation == session.generation
    {
        return;
    }
    let target = Exposure::at(
        session.snapshot.climate,
        session.map.seed,
        session.generation,
        session.shown,
    );
    if rapid {
        view.track(target, time.delta_secs(), settings.motion);
    } else {
        // A paused frame, including a photograph or a restored save, is
        // reproducible without running the visual history that preceded it.
        *view = target;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use district::{DAY, DEFAULT_SEED};
    #[test]
    fn wet_sheen_lingers_after_rain_and_dries_faster_in_sun() {
        let mut air = district::weather(DEFAULT_SEED, 0);
        air.temp_c = -3.;
        air.solid_fraction = district::snow_fraction(air.temp_c);
        air.rain_mm_h = 2.;
        assert_eq!(film_step(0., air, 0.5), 0.);
        air.temp_c = 18.;
        air.solid_fraction = district::snow_fraction(air.temp_c);
        let wet = film_step(0., air, 0.5);
        assert_eq!(wet, FILM_MM);
        air.rain_mm_h = 0.;
        air.sun_height = 0.;
        let shade = film_step(wet, air, 0.25);
        air.sun_height = 0.8;
        let sun = film_step(wet, air, 0.25);
        assert!(0. < sun && sun < shade && shade < wet);
        assert_eq!(film_step(wet, air, 8.), 0.);
    }
    #[test]
    fn blended_weather_mixes_precipitation_mass_and_tracks_changing_phase() {
        let mut dry = Exposure::at(Climate::Hourly, DEFAULT_SEED, 0, 0);
        dry.air.rain_mm_h = 0.;
        dry.air.solid_fraction = 0.;
        let mut snow = dry;
        snow.air.solid_fraction = 0.85;
        snow.air.rain_mm_h = 4.;
        dry.track(snow, 0.12, true);
        assert!(dry.air.rain_mm_h > 0. && (dry.air.solid_fraction - 0.85).abs() < 1e-5);
        let mut rain = snow;
        rain.air.solid_fraction = 0.;
        rain.air.rain_mm_h = 0.1;
        snow.track(rain, 0.12, true);
        assert!((0.83..0.85).contains(&snow.air.solid_fraction));
        assert!(film_step(0., snow.air, 1.) > 0.);
        for _ in 0..100 {
            snow.track(rain, 0.12, true);
        }
        assert!(snow.air.solid_fraction < 0.001);
    }

    #[test]
    fn rapid_light_changes_are_bounded_and_cross_midnight() {
        let mut scene = Exposure::at(Climate::default(), DEFAULT_SEED, 0, 0);
        let mut other = Exposure::at(Climate::default(), DEFAULT_SEED, 0, DAY);
        scene.air.hour = 23.9;
        scene.air.daylight = 0.;
        other.air.hour = 0.2;
        other.air.daylight = 1.;
        let cloud = scene.cloud_x;
        scene.track(other, 1. / 60., false);
        assert!(scene.air.hour > 23.9 && scene.air.hour < 24.);
        assert!(scene.air.daylight > 0. && scene.air.daylight < 0.04);
        assert_eq!(cloud, scene.cloud_x);
        scene.track(other, 2., true);
        assert!(scene.air.daylight < 0.45);
        other.generation = 1;
        scene.track(other, 0.01, true);
        assert_eq!(scene.air.hour, other.air.hour);
        assert_eq!(scene.air.daylight, 1.);
        assert!(!scene.following);
    }
}
