//! Smooth only the visual signal during fast travel. A month per second can
//! otherwise alternate bright sun and a storm on consecutive display frames.
//! The inspector and every simulation step always use the unfiltered weather.
use crate::{archive::Settings, clock::Session};
use bevy::prelude::*;
use district::{Weather, weather};

#[derive(Resource, Clone, Copy)]
pub struct Exposure {
    pub air: Weather,
    pub fall: f32,
    pub cloud_x: f32,
    generation: u64,
    when: u64,
    following: bool,
}

impl Exposure {
    pub fn at(seed: u64, generation: u64, seconds: u64) -> Self {
        let air = weather(seed, seconds);
        Self {
            air,
            fall: if air.month >= 7 {
                ((1. - air.summer) * 1.67).min(1.)
            } else {
                0.
            },
            cloud_x: (seconds % 300_000) as f32 * 0.00046,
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
        a.rain_mm_h = mix(a.rain_mm_h, b.rain_mm_h);
        a.summer = mix(a.summer, b.summer);
        a.sun_height = mix(a.sun_height, b.sun_height);
        a.daylight = mix(a.daylight, b.daylight);
        a.wind_ms = mix(a.wind_ms, b.wind_ms);
        self.fall = mix(self.fall, sample.fall);
        if motion && self.when != sample.when {
            self.cloud_x += dt * a.wind_ms * 0.019;
        }
        self.when = sample.when;
        self.following = true;
    }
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
    let target = Exposure::at(session.map.seed, session.generation, session.shown);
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
    fn rapid_light_changes_are_bounded_and_cross_midnight() {
        let mut scene = Exposure::at(DEFAULT_SEED, 0, 0);
        let mut other = Exposure::at(DEFAULT_SEED, 0, DAY);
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
