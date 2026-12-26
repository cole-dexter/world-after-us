//! A single worker owns model history. Input overwrites a one-place mailbox
//! and fresh results replace older ones, so scrubbing cannot queue years of work.
use bevy::prelude::Resource;
use district::{DAY, District, LIMIT, MONTH, STEP, Snapshot, Timeline, YEAR};
use std::{
    sync::{Arc, Condvar, Mutex},
    thread::{self, JoinHandle},
};

pub const RATES: [(&str, u64, u64); 7] = [
    ("Real time", 1, 1),
    ("1 min / s", 60, 1),
    ("1 hour / s", 3600, 1),
    ("1 day / s", DAY, 60),
    ("1 month / s", MONTH, DAY),
    ("1 year / s", YEAR, STEP),
    ("10 years / s", YEAR * 10, YEAR),
];

#[derive(Default, Debug)]
pub struct Dial {
    pub target: u64,
    pub rate: usize,
    pub paused: bool,
    fraction: f64,
}
impl Dial {
    pub fn tick(&mut self, dt: f64) {
        if self.paused {
            return;
        }
        let (_, factor, quantum) = RATES[self.rate];
        self.fraction += dt * factor as f64;
        let increment = (self.fraction / quantum as f64).floor() as u64 * quantum;
        self.fraction -= increment as f64;
        self.target = (self.target + increment).min(LIMIT);
        if self.target == LIMIT {
            self.paused = true;
        }
    }
    pub fn select(&mut self, rate: usize) {
        self.rate = rate.min(RATES.len() - 1);
        self.fraction = 0.;
        self.paused = false;
    }
    pub fn jump(&mut self, delta: i64) {
        self.target = self.target.saturating_add_signed(delta).min(LIMIT);
        self.fraction = 0.;
        self.paused = true;
    }
}

#[derive(Default)]
struct Mailbox {
    request: Option<(u64, u64)>,
    result: Option<(u64, Arc<Snapshot>)>,
    stop: bool,
}
struct Worker {
    slot: Arc<(Mutex<Mailbox>, Condvar)>,
    handle: Option<JoinHandle<()>>,
}
impl Worker {
    fn new(mut history: Timeline) -> Self {
        let slot = Arc::new((Mutex::new(Mailbox::default()), Condvar::new()));
        let inbox = Arc::clone(&slot);
        let handle = thread::Builder::new()
            .name("bellwater".into())
            .spawn(move || {
                let (lock, notify) = &*inbox;
                let mut todo = None;
                let mut last = std::time::Instant::now();
                loop {
                    let mut m = lock.lock().unwrap();
                    while !m.stop && todo.is_none() && m.request.is_none() {
                        m = notify.wait(m).unwrap();
                    }
                    if m.stop {
                        return;
                    }
                    let (seq, target) = m.request.take().or(todo.take()).unwrap();
                    drop(m);
                    let done = history.seek_part(target, 12);
                    if !done {
                        todo = Some((seq, target));
                    }
                    if done || last.elapsed().as_millis() >= 42 {
                        let snap = Arc::new(history.now.clone());
                        lock.lock().unwrap().result = Some((seq, snap));
                        last = std::time::Instant::now();
                    }
                }
            })
            .expect("simulation worker");
        Self {
            slot,
            handle: Some(handle),
        }
    }
    fn request(&self, seq: u64, target: u64) {
        let (lock, notify) = &*self.slot;
        lock.lock().unwrap().request = Some((seq, target));
        notify.notify_one();
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        let (lock, notify) = &*self.slot;
        lock.lock().unwrap().stop = true;
        notify.notify_one();
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

#[derive(Resource)]
pub struct Session {
    pub map: Arc<District>,
    pub snapshot: Arc<Snapshot>,
    pub shown: u64,
    pub dial: Dial,
    pub generation: u64,
    pub seeking: bool,
    worker: Worker,
    sequence: u64,
    requested: u64,
}
impl Session {
    pub fn new(t: Timeline) -> Self {
        let seconds = t.now.seconds;
        Self {
            map: t.map.clone(),
            snapshot: Arc::new(t.now.clone()),
            shown: seconds,
            dial: Dial {
                target: seconds,
                ..Default::default()
            },
            generation: 0,
            seeking: false,
            worker: Worker::new(t),
            sequence: 0,
            requested: seconds,
        }
    }
    pub fn replace(&mut self, t: Timeline) {
        let next = self.generation + 1;
        *self = Self::new(t);
        self.dial.paused = true;
        self.generation = next;
    }
    pub fn snapshot_for_save(&self) -> Snapshot {
        let mut snap = (*self.snapshot).clone();
        snap.seconds = self.shown;
        snap
    }
    /// Direct seeks invalidate in-flight replies. Normal playback can accept
    /// intermediate states while the dial continues to move.
    pub fn seek(&mut self, delta: i64) {
        self.sequence += 1;
        self.dial.jump(delta);
        self.requested = u64::MAX;
    }
    pub fn update(&mut self, dt: f64) {
        self.dial.tick(dt);
        let target = self.dial.target;
        if let Some((seq, snap)) = self.worker.slot.0.lock().unwrap().result.take()
            && seq == self.sequence
        {
            self.snapshot = snap;
        }
        let same_tick = self.snapshot.seconds / STEP == target / STEP;
        if (self.requested / STEP != target / STEP || self.requested == u64::MAX)
            && (!same_tick || self.seeking)
        {
            self.worker.request(self.sequence, target);
            self.requested = target;
        }
        self.shown = if same_tick {
            target
        } else {
            self.snapshot.seconds
        };
        self.seeking = !same_tick;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dial_pauses_and_preserves_anniversaries() {
        let mut d = Dial::default();
        for _ in 0..120 {
            d.tick(0.125);
        }
        assert_eq!(d.target, 15);
        d.select(6);
        for _ in 0..120 {
            d.tick(1. / 120.);
        }
        assert_eq!(d.target, 10 * YEAR + 15);
        d.jump(490 * YEAR as i64);
        d.select(6);
        d.tick(1.);
        assert_eq!(d.target, 510 * YEAR + 15);
        assert!(!d.paused);
        d.jump(489 * YEAR as i64);
        d.select(6);
        d.tick(1.);
        assert!(d.paused);
        assert_eq!(d.target, LIMIT);
        d.jump(-(YEAR as i64));
        assert_eq!(d.target, LIMIT - YEAR);
        d.jump(100 * YEAR as i64);
        assert_eq!(d.target, LIMIT);
        d.jump(i64::MIN);
        d.tick(10.);
        assert_eq!(d.target, 0);
    }

    #[test]
    fn scrub_replaces_pending_work_and_saves_visible_state() {
        let mut s = Session::new(Timeline::new(545));
        s.seek(LIMIT as i64);
        s.update(0.);
        s.seek(9 * (DAY as i64) - LIMIT as i64);
        let start = std::time::Instant::now();
        loop {
            s.update(0.);
            if !s.seeking {
                break;
            }
            assert!(start.elapsed().as_secs() < 10);
            std::thread::yield_now();
        }
        let mut reference = Timeline::new(545);
        reference.seek(9 * DAY);
        assert!(s.snapshot_for_save() == reference.now);
    }
}
