//! Revisit points from the same solver and world history as normal play.
//! The packaged JSONs avoid a cold millennium seek. Without them an in-app
//! visit starts the normal time worker and remains cancellable.
use crate::{
    archive::{Archive, Pose},
    camera::Observer,
    clock::Session,
};
use bevy::prelude::*;
use district::{
    Climate::{self, *},
    DAY, DEFAULT_SEED, Timeline, YEAR,
};
use std::{
    io,
    path::{Path, PathBuf},
};

// Discovered by the member solver in seed 1979. Regeneration below checks
// both sides of the discontinuity. This value never triggers a failure.
const BAKERY_DAY: u64 = 16050;
const BREAK: u64 = BAKERY_DAY * DAY;
const QUAY: u64 = 494_443_080;

#[derive(Clone, Copy)]
pub struct Visit {
    pub name: &'static str,
    pub label: &'static str,
    pub copy: &'static str,
    pub climate: Climate,
    pub time: u64,
    shot: usize,
}

const fn stop(
    name: &'static str,
    label: &'static str,
    copy: &'static str,
    climate: Climate,
    time: u64,
    shot: usize,
) -> Visit {
    Visit {
        name,
        label,
        copy,
        climate,
        time,
        shot,
    }
}

pub const VISITS: [Visit; 16] = [
    stop(
        "A last tram",
        "Year 0",
        "Follow the rails past the bicycle and the bread shop. They run north to the clock.",
        Bellwater,
        0,
        0,
    ),
    stop(
        "The corner bakery",
        "Before",
        "Look above the awning. Street walls and floor joints still carry the rooms overhead.",
        Bellwater,
        BREAK - 21_600,
        1,
    ),
    stop(
        "The corner bakery",
        "After",
        "One day on. Inspect the break with I. Pin it with Z and use X to read the load history.",
        Bellwater,
        BREAK + 64_800,
        1,
    ),
    stop(
        "The estate car",
        "Year 70",
        "Look for a split between the wheel arch, thin panel steel and the weight of the frame.",
        Bellwater,
        70 * YEAR,
        2,
    ),
    stop(
        "The tram line",
        "Year 118",
        "Water gathers on the old route. The roots find open joints and lift pieces of the street.",
        Bellwater,
        118 * YEAR,
        0,
    ),
    stop(
        "Oriel from above",
        "Year 171",
        "The outer walls no longer give a reliable outline of the rooms. Read the debris below.",
        Bellwater,
        171 * YEAR,
        3,
    ),
    stop(
        "The new clearings",
        "Year 250",
        "Pockets of light open where heavy floors once stood. Older trees shade the new arrivals.",
        Bellwater,
        250 * YEAR,
        0,
    ),
    stop(
        "The buried rails",
        "Year 1000",
        "At the first viewpoint, a thousand years later. Below the forest floor, the minerals remain.",
        Bellwater,
        1000 * YEAR,
        0,
    ),
    stop(
        "The last ridge",
        "Reference",
        "The next three views share streets and a date. This one uses the original Bellwater climate.",
        Bellwater,
        1000 * YEAR,
        4,
    ),
    stop(
        "The last ridge",
        "Sheltered",
        "A different weather history, drawn from Portland in three-year stretches. Look at the waterline.",
        Sheltered,
        1000 * YEAR,
        4,
    ),
    stop(
        "The last ridge",
        "Exposed",
        "The same weather as the last stop. A higher tide now finds its way inland over the old quay.",
        Exposed,
        1000 * YEAR,
        4,
    ),
    stop(
        "The freight quay",
        "09:42 high",
        "A measured storm tide in April 2007. Compare the crest at the wall with the next stop.",
        Gauge,
        QUAY,
        5,
    ),
    stop(
        "The freight quay",
        "15:54 ebb",
        "Six hours and twelve minutes later. The outfall responds to the pressure on either side.",
        Gauge,
        QUAY + 22_320,
        5,
    ),
    stop(
        "Rain at the quay",
        "Hourly",
        "Same high tide, with station weather. Open the climate page to see where inputs were estimated.",
        Hourly,
        QUAY,
        5,
    ),
    stop(
        "Late snow",
        "27 March",
        "A morning in 1993. Look for the difference between the snow on branches and in the street.",
        Hourly,
        57_272_935,
        0,
    ),
    stop(
        "After the thaw",
        "31 March",
        "Four mornings later. Use F3 and Backspace to return to the world you left.",
        Hourly,
        57_607_386,
        0,
    ),
];

pub fn location() -> PathBuf {
    std::env::current_exe()
        .unwrap_or_default()
        .parent()
        .unwrap_or(Path::new("."))
        .join("Bellwater")
}
pub fn name(id: usize) -> String {
    format!("{:02}.json", id + 1)
}
impl Visit {
    pub fn observe(self, session: &Session) -> Observer {
        let mut eye = match self.shot {
            1 => Observer::looking_at(5, [-1.1, 8.62, 25.], [-10.30, 8.13, 16.6]),
            2 => Observer::looking_at(0, [1.62, 1.15, 15.55], [4.74, 0.76, 11.64]),
            3 => Observer::at(1),
            4 => Observer::looking_at(4, [-28.1, 25.4, 66.3], [-66.4, 4.6, 21.5]),
            5 => Observer::looking_at(4, [118.98, 3.4, 6.89], [130., -1.2, -2.83]),
            _ => Observer::at(0),
        };
        eye.pose.fly = self.shot != 0;
        if self.shot == 0 {
            let [x, _, z] = eye.pose.xyz;
            eye.pose.xyz[1] = crate::camera::eye_height(session, x, z);
        }
        eye.departed = self.shot != 0;
        eye
    }
    pub fn matches(self, t: &Timeline) -> bool {
        t.now.seconds == self.time
            && t.now.climate == self.climate
            && t.now.seed == DEFAULT_SEED
            && t.now.version == district::STRATA
            && t.now.trial == 0
    }
}

pub fn cached(directory: &Path, id: usize) -> io::Result<(Timeline, Pose)> {
    let (t, p) = Archive::restore(&directory.join(name(id)))?;
    if !VISITS[id].matches(&t) {
        return Err(io::Error::other(
            "Field point belongs to a different stop or solver",
        ));
    }
    Ok((t, p))
}
pub fn load(id: usize) -> Result<(Timeline, Option<Pose>), String> {
    let v = VISITS[id];
    match cached(&location(), id) {
        Ok((t, p)) => Ok((t, Some(p))),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            let mut t = Timeline::scenario(DEFAULT_SEED, v.climate);
            t.seek(v.time);
            Ok((t, None))
        }
        Err(e) => Err(e.to_string()),
    }
}

#[derive(Resource, Default)]
pub struct ReturnPoint(Option<Box<(Session, Observer)>>);

impl ReturnPoint {
    pub fn available(&self) -> bool {
        self.0.is_some()
    }

    pub fn open(
        &mut self,
        active: &mut Session,
        eye: &mut Observer,
        id: usize,
        dir: &Path,
    ) -> io::Result<bool> {
        let stop = VISITS[id];
        let (mut next, camera) = match cached(dir, id) {
            Ok((world, camera)) => (Session::new(world), Some(camera)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                let mut s = Session::new(Timeline::scenario(DEFAULT_SEED, stop.climate));
                s.seek(stop.time as i64);
                (s, None)
            }
            Err(e) => return Err(e),
        };
        next.dial.paused = true;
        next.update(0.);
        next.generation = active.generation + 1;
        let mut observer = stop.observe(&next);
        if let Some(pose) = camera {
            observer.pose = pose;
        }
        std::mem::swap(&mut next, active);
        std::mem::swap(&mut observer, eye);
        if self.0.is_none() {
            next.seek(next.shown as i64 - next.dial.target as i64);
            next.update(0.);
            observer.captured = false;
            observer.velocity = Vec3::ZERO;
            self.0 = Some(Box::new((next, observer)));
        }
        Ok(camera.is_some())
    }

    pub fn restore(&mut self, active: &mut Session, eye: &mut Observer) -> bool {
        if let Some(home) = self.0.take() {
            let (mut world, original) = *home;
            world.generation = active.generation + 1;
            *active = world;
            *eye = original;
            true
        } else {
            false
        }
    }
}

/// Generate points in chronological order per climate so the same history
/// is advanced only once. Each file is read back by the ordinary loader.
pub fn write_points(directory: &Path, only: Option<Climate>) -> io::Result<()> {
    if only.is_some_and(|c| !VISITS.iter().any(|s| s.climate == c)) {
        return Err(io::Error::other("No field visits use that scenario"));
    }
    for climate in [Hourly, Gauge, Bellwater, Sheltered, Exposed] {
        if only.is_some_and(|c| c != climate) {
            continue;
        }
        let mut t = Timeline::scenario(DEFAULT_SEED, climate);
        let mut ids: Vec<_> = (0..VISITS.len())
            .filter(|&i| VISITS[i].climate == climate)
            .collect();
        ids.sort_by_key(|&i| VISITS[i].time);
        for id in ids {
            let v = VISITS[id];
            t.seek(v.time);
            if id == 1 || id == 2 {
                let first = t
                    .now
                    .failures
                    .iter()
                    .find(|e| {
                        let l = &t.map.lots[e.lot];
                        (l.block, l.corner) == (9, 3)
                    })
                    .map(|e| e.time);
                if first != (id == 2).then_some(BREAK) {
                    return Err(io::Error::other("The bakery's simulated failure has moved"));
                }
            }
            let file = directory.join(name(id));
            let copy = Timeline::load(t.now.clone()).map_err(io::Error::other)?;
            let mut session = Session::new(copy);
            session.dial.paused = true;
            session.update(0.);
            let eye = v.observe(&session);
            Archive::export(&file, eye.pose, t.now.clone())?;
            let (read, pose) = cached(directory, id)?;
            if read.now != t.now || pose != eye.pose {
                return Err(io::Error::other("Field point did not round trip"));
            }
            println!(
                "Verified {}  {}  {}  {} s",
                file.display(),
                v.name,
                v.label,
                v.time
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_visit_preserves_the_original_world_and_rejects_mislabeled_points() {
        let dir = std::env::temp_dir().join(format!("bellwater-visit-{}", std::process::id()));
        let mut book = ReturnPoint::default();
        let mut source = Timeline::trial(49, Hourly, 12).unwrap();
        source.seek(2734705);
        let before = source.now.clone();
        let mut s = Session::new(source);
        let mut eye = Observer::at(2);
        let home = eye.pose;
        assert!(!book.open(&mut s, &mut eye, 0, &dir).unwrap());
        Archive::export(&dir.join(name(0)), eye.pose, s.snapshot_for_save()).unwrap();
        Archive::export(&dir.join(name(1)), eye.pose, s.snapshot_for_save()).unwrap();
        assert!(book.open(&mut s, &mut eye, 0, &dir).unwrap());
        assert!(book.open(&mut s, &mut eye, 1, &dir).is_err());
        assert!(book.restore(&mut s, &mut eye));
        assert!(s.snapshot_for_save() == before);
        assert_eq!(eye.pose, home);
        assert!(s.dial.paused && !book.available());
        assert!(!book.restore(&mut s, &mut eye));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
