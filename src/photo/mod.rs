//! A still photograph of the exact world on screen, including its current
//! clock, the transient water view, the selected camera and every district
//! block. Runs independently of the window, desktop GPU and simulation clock.
mod bvh;
mod coatings;
mod develop;
mod geometry;
mod plates;
mod sample;
pub mod screen;
mod sky;
mod transport;
use crate::{camera::Observer, clock::Session, exposure::Exposure};
use bevy::prelude::Transform;
use std::{
    io::{self, Write},
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::Instant,
};

#[derive(Clone, Debug)]
pub struct Settings {
    pub width: u32,
    pub height: u32,
    pub samples: u32,
    pub scramble: u32,
    pub plates: Option<std::path::PathBuf>,
    pub focus: Option<f32>,
    pub ev: Option<f32>,
    pub filter: bool,
    pub threads: Option<usize>,
    pub unfiltered: Option<std::path::PathBuf>,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            width: 1280,
            height: 720,
            samples: 32,
            scramble: 0,
            plates: None,
            focus: None,
            ev: None,
            filter: true,
            threads: None,
            unfiltered: None,
        }
    }
}

pub struct Frozen {
    map: Arc<district::District>,
    snapshot: Arc<district::Snapshot>,
    when: u64,
    camera: Transform,
    exposure: Exposure,
    water: Vec<district::Cell>,
}
impl Frozen {
    pub fn new(s: &Session, eye: &Observer) -> Self {
        Self {
            map: s.map.clone(),
            snapshot: Arc::new(s.snapshot_for_save()),
            when: s.shown,
            camera: eye.transform(),
            water: s.shutter_water(),
            exposure: Exposure::at(s.snapshot.climate, s.map.seed, s.generation, s.shown),
        }
    }
}

#[derive(Default)]
pub struct Progress {
    pub stop: AtomicBool,
    pub percent: AtomicUsize,
}
struct Engine {
    settings: Settings,
    library: coatings::Library,
    sky: sky::Sky,
    district: geometry::District,
    lens: transport::Lens,
}

pub fn cores() -> usize {
    std::thread::available_parallelism()
        .map(usize::from)
        .unwrap_or(1)
        .min(64)
}

fn work<T: Send>(
    n: usize,
    workers: usize,
    quit: &AtomicBool,
    task: impl Fn(usize) -> T + Sync,
) -> Option<Vec<T>> {
    let next = AtomicUsize::new(0);
    let ready = Mutex::new(Vec::with_capacity(n));
    std::thread::scope(|scope| {
        for _ in 0..workers.min(n) {
            scope.spawn(|| {
                while !quit.load(Ordering::Relaxed) {
                    let id = next.fetch_add(1, Ordering::Relaxed);
                    if id >= n {
                        break;
                    }
                    let v = task(id);
                    ready.lock().unwrap().push((id, v));
                }
            });
        }
    });
    if quit.load(Ordering::Relaxed) {
        return None;
    }
    let mut items = ready.into_inner().unwrap();
    items.sort_unstable_by_key(|p| p.0);
    Some(items.into_iter().map(|v| v.1).collect())
}

fn expose(
    engine: &Engine,
    progress: &Progress,
    workers: usize,
) -> Option<Vec<transport::Estimate>> {
    let s = &engine.settings;
    let w = s.width as usize;
    let n = w * s.height as usize;
    let mut film = vec![transport::Estimate::default(); n];
    let chunk = (1024 / s.samples as usize).clamp(1, 64);
    let bands = Mutex::new(film.chunks_mut(chunk).enumerate());
    let done = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                while !progress.stop.load(Ordering::Relaxed) {
                    let Some((index, row)) = bands.lock().unwrap().next() else {
                        break;
                    };
                    for (j, pixel) in row.iter_mut().enumerate() {
                        let k = index * chunk + j;
                        *pixel = engine.integrate((k % w) as u32, (k / w) as u32, 0..s.samples);
                    }
                    let p = done.fetch_add(row.len(), Ordering::Relaxed) + row.len();
                    let current = p * 100 / n;
                    let previous = progress.percent.fetch_max(current, Ordering::Relaxed);
                    if previous / 10 < current / 10 {
                        println!("Photograph   {}%", current);
                    }
                }
            });
        }
    });
    (!progress.stop.load(Ordering::Relaxed)).then_some(film)
}

fn save(path: &Path, image: image::RgbImage) -> io::Result<()> {
    let mut bytes = io::Cursor::new(Vec::new());
    image
        .write_to(&mut bytes, image::ImageFormat::Png)
        .map_err(io::Error::other)?;
    let mut out = std::fs::File::create(path)?;
    out.write_all(bytes.get_ref())?;
    out.sync_all()
}

/// Only commit a PNG once the image is complete. The main thread can safely
/// replace the timeline, move or load another world during this calculation.
pub fn render(still: Frozen, s: Settings, path: &Path, progress: &Progress) -> io::Result<()> {
    let start = Instant::now();
    let quit = || io::Error::new(io::ErrorKind::Interrupted, "Photo cancelled");
    let workers = s.threads.unwrap_or_else(cores).clamp(1, 64);
    println!(
        "Photo   {}x{}   {} paths per pixel   {} workers   {} s",
        s.width, s.height, s.samples, workers, still.when
    );
    let (scene, library, sky) = std::thread::scope(|scope| {
        let maps = scope.spawn(|| coatings::Library::load(&still));
        let sky = scope.spawn(|| sky::Sky::new(&still));
        let scene = geometry::District::build(&still, &progress.stop, workers);
        (scene, maps.join().unwrap(), sky.join().unwrap())
    });
    let district = scene.ok_or_else(quit)?;
    let (instances, unique, all) = district.stats();
    let lens = transport::Lens::new(still.camera, &s);
    let setup = start.elapsed().as_secs_f64();
    println!(
        "Geometry   {instances} instances   {unique} stored triangles   {all} placed   {setup:.3} s"
    );
    let engine = Engine {
        lens,
        library,
        sky,
        district,
        settings: s.clone(),
    };
    if let Some(dir) = &s.plates {
        plates::inspect(&engine, dir, progress, workers)?;
    }
    let pixels = expose(&engine, progress, workers).ok_or_else(quit)?;
    let base = engine.sky.base_exposure;
    drop(engine);
    let traced = start.elapsed().as_secs_f64();
    let (image, ev) = develop::film(&pixels, &s, base, &progress.stop, workers).ok_or_else(quit)?;
    if let Some(ref raw) = s.unfiltered {
        let mut direct = s.clone();
        direct.filter = false;
        let (comparison, _) =
            develop::film(&pixels, &direct, base, &progress.stop, workers).ok_or_else(quit)?;
        save(raw, comparison)?;
    }
    if progress.stop.load(Ordering::Relaxed) {
        return Err(quit());
    }
    save(path, image)?;
    let total = start.elapsed().as_secs_f64();
    println!(
        "Still   {}    EV {ev:+.4}   integration {:.3} s   development {:.3} s   total {total:.3} s",
        path.display(),
        traced - setup,
        total - traced
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn jobs_return_in_request_order_and_support_cancellation() {
        let stop = AtomicBool::new(false);
        assert_eq!(
            work(50, 5, &stop, |k| k * 2),
            Some((0..50).map(|i| i * 2).collect())
        );
        stop.store(true, Ordering::Relaxed);
        assert!(work(50, 1, &stop, |i| i).is_none());
    }
}
