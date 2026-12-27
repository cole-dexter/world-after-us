//! Opt-in smoke tests, native window readback, and wall-clock frame measurements.
//! Nothing is sent anywhere. Traces and sample summaries go only to stdout.
use crate::{
    archive::Settings,
    args::Options,
    camera::Observer,
    clock::Session,
    controls::Interface,
    world::{self, Stream},
};
use bevy::{
    prelude::*,
    render::view::screenshot::{Screenshot, ScreenshotCaptured},
};
use district::{LIMIT, Timeline, YEAR};
use std::{path::PathBuf, time::Instant};

pub fn verify(options: &Options) -> AppExit {
    let mut t = match options.timeline() {
        Ok((history, _)) => history,
        Err(e) => {
            eprintln!("Could not open history ({e})");
            return AppExit::error();
        }
    };
    let data = serde_json::to_vec(&t.now).expect("serialize model");
    let mut copy =
        Timeline::load(serde_json::from_slice(&data).expect("restore data")).expect("valid model");
    let target = (t.now.seconds + YEAR).min(LIMIT);
    t.seek(target);
    while !copy.seek_part(target, 7) {}
    assert!(t.now == copy.now, "model diverged on restore");
    let vertices = world::verify_meshes(&t.map, &t.now);
    println!(
        "VERIFIED  seed {}  {} bytes  {} vertices",
        t.now.seed,
        data.len(),
        vertices
    );
    AppExit::Success
}

/// Elapsed wall time between the first and last main-world schedules.
/// Excludes rendering, platform event handling and time waiting for a present.
/// The sample is consumed in the next Update alongside that frame interval.
#[derive(Resource, Default)]
pub struct MainLoop {
    began: Option<Instant>,
    previous_ms: f64,
}

pub fn begin(args: Res<Options>, mut timings: ResMut<MainLoop>) {
    if args.profile > 0 || args.trace {
        timings.began = Some(Instant::now());
    }
}
pub fn end(mut timings: ResMut<MainLoop>) {
    if let Some(start) = timings.began.take() {
        timings.previous_ms = start.elapsed().as_secs_f64() * 1000.;
    }
}

#[derive(Default)]
pub struct Samples {
    settled: usize,
    last: Option<Instant>,
    ms: Vec<f64>,
    main_ms: Vec<f64>,
    capture_started: bool,
    capture_finished: bool,
}

pub(crate) fn write_png(event: On<ScreenshotCaptured>, path: PathBuf) -> Result<(), String> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let pixels = event
        .image
        .clone()
        .try_into_dynamic()
        .map_err(|e| e.to_string())?;
    pixels.into_rgb8().save(path).map_err(|e| e.to_string())
}

#[derive(Resource, Default)]
pub struct Captures {
    pub completed: bool,
    pub buffer: Option<Handle<Image>>,
}

impl Captures {
    pub fn screenshot(&self) -> Screenshot {
        self.buffer
            .clone()
            .map_or_else(Screenshot::primary_window, Screenshot::image)
    }
}

pub fn capture(commands: &mut Commands, path: PathBuf, one_shot: bool, shot: Screenshot) {
    commands.spawn(shot).observe(
        move |event: On<ScreenshotCaptured>,
              mut ui: ResMut<Interface>,
              mut status: ResMut<Captures>,
              mut exit: MessageWriter<AppExit>| {
            match write_png(event, path.clone()) {
                Ok(()) => {
                    info!("Saved {}", path.display());
                    if one_shot {
                        status.completed = true;
                    } else {
                        ui.toast("Image saved   /   captures");
                    }
                }
                Err(reason) => {
                    error!("Could not save {}: {reason}", path.display());
                    if one_shot {
                        exit.write(AppExit::error());
                    } else {
                        ui.toast("Could not save image");
                    }
                }
            }
        },
    );
}

fn percentile(ordered: &[f64], fraction: f64) -> f64 {
    let rank = (ordered.len() as f64 * fraction).ceil() as usize;
    ordered[rank.saturating_sub(1).min(ordered.len() - 1)]
}

pub fn record(
    mut commands: Commands,
    mut samples: Local<Samples>,
    captures: Res<Captures>,
    stream: Res<Stream>,
    light: Res<crate::irradiance::Field>,
    moving: Query<(), With<world::Flight>>,
    timings: Res<MainLoop>,
    args: Res<Options>,
    settings: Res<Settings>,
    session: Res<Session>,
    eye: Res<Observer>,
    ui: Res<Interface>,
    window: Single<&Window>,
    mut exit: MessageWriter<AppExit>,
) {
    let now = Instant::now();
    if args.trace {
        let mut state = serde_json::json!({
            "focused":window.focused, "ready":ui.ready, "pending":stream.pending,
            "active":stream.active, "completed":stream.completed, "vertices":stream.vertices,
            "main_ms":timings.previous_ms, "airborne":moving.iter().len(), "failures":session.snapshot.failures.len(),"resident":stream.resident,"building":stream.tasks,"uploads":stream.uploads,
            "trial":session.snapshot.trial, "age":session.shown, "target":session.dial.target, "seed":session.map.seed,"climate":session.snapshot.climate,"sound":settings.sound,
            "rate":session.dial.rate, "paused":session.dial.paused, "seeking":session.seeking,
            "pose":eye.pose, "captured":eye.captured, "view": eye.view+1, "quality":settings.quality,
            "menu":format!("{:?}",ui.page), "slot":settings.slot, "tour":ui.tour,"field":ui.visit,"field_row":ui.selected,"can_return":ui.can_return,
            "inspect":ui.inspect, "layer":ui.lens.label(), "hide":ui.hide, "motion":settings.motion,
            "fullscreen":settings.fullscreen, "large_text":settings.large_text,
            "message":ui.message, "scenario":ui.scenario,"seed_input":ui.seed_input, "compile_ms":stream.compiled_ms
        });
        state["local_light"] = serde_json::json!({"pending":light.pending,"occupied":light.occupied,"uploads":light.uploads,"elapsed_ms":light.cost_ms});
        state["report"] = ui.meter.into();
        state["photo_percent"] = ui.photo_percent.into();
        state["speed"] = settings.speed.into();
        state["invert_y"] = settings.invert_y.into();
        state["sensitivity"] = settings.sensitivity.into();
        state["pin"] = ui.pin.map(|v| format!("{v:?}")).into();
        println!("FRAME {state}");
    }
    if !ui.ready
        || (samples.last.is_none() && (session.seeking || stream.pending > 0 || light.pending))
    {
        samples.settled = 0;
        return;
    }
    if samples.last.is_none() {
        samples.settled += 1;
        if samples.settled < 5 {
            return;
        }
        info!(
            "READY {} vertices {} batches {} trees {:.2} ms summed mesh work",
            stream.vertices, stream.batches, stream.trees, stream.compiled_ms
        );
        samples.last = Some(now);
    } else if args.profile > samples.ms.len() {
        let last = samples.last.replace(now).unwrap();
        samples
            .ms
            .push(now.duration_since(last).as_secs_f64() * 1000.);
        samples.main_ms.push(timings.previous_ms);
        if samples.ms.len() == args.profile {
            samples.ms.sort_by(f64::total_cmp);
            samples.main_ms.sort_by(f64::total_cmp);
            let ms = &samples.ms;
            let main = &samples.main_ms;
            println!(
                "PROFILE  frames={}  mean={:.2}ms  p50={:.2}ms  p95={:.2}ms  max={:.2}ms  main_p50={:.3}ms  main_p95={:.3}ms  active={}  static_vertices={}  static_batches={}  trees={}  blocks_built={}  mesh_elapsed_sum={:.2}ms",
                ms.len(),
                ms.iter().sum::<f64>() / ms.len() as f64,
                percentile(ms, 0.5),
                percentile(ms, 0.95),
                ms.last().unwrap(),
                percentile(main, 0.5),
                percentile(main, 0.95),
                stream.active,
                stream.vertices,
                stream.batches,
                stream.trees,
                stream.completed,
                stream.compiled_ms
            );
        }
    }
    if args.profile == 0 && args.capture.is_none() {
        return;
    }
    if args.profile > samples.ms.len() {
        return;
    }
    if let Some(path) = &args.capture {
        if !samples.capture_started {
            capture(&mut commands, path.clone(), true, captures.screenshot());
            samples.capture_started = true;
        }
        if !captures.completed {
            return;
        }
    }
    if !samples.capture_finished {
        samples.capture_finished = true;
        exit.write(AppExit::Success);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn frame_percentiles_are_nearest_rank() {
        assert_eq!(percentile(&[42.], 0.95), 42.);
        assert_eq!(percentile(&[1., 3., 9., 21.], 0.5), 3.);
        assert_eq!(percentile(&[1., 3., 9., 21.], 0.95), 21.);
    }
}
