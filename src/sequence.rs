//! Optional native window readback for a scripted camera pass. The only
//! inputs are observer poses and clock positions. Every frame waits for
//! live model and mesh work, including the last distant block, to complete.
use crate::{
    camera::{Observer, VIEWS},
    clock::Session,
    controls::Interface,
    diagnostics::write_png,
    exposure::Exposure,
    world::Stream,
};
use bevy::{prelude::*, render::view::screenshot::ScreenshotCaptured};
use district::{HALF_X, HALF_Z, LIMIT};
use serde::Deserialize;
use std::{
    io::Read,
    path::{Path, PathBuf},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Pose {
    seconds: u64,
    view: usize,
    eye: [f32; 3],
    focus: [f32; 3],
}

impl Pose {
    fn valid(&self) -> bool {
        let a = Vec3::from_array(self.eye);
        let b = Vec3::from_array(self.focus);
        self.seconds <= LIMIT
            && (1..=VIEWS.len()).contains(&self.view)
            && a.x.abs() <= HALF_X
            && a.z.abs() <= HALF_Z
            && (0.52..=134.).contains(&a.y)
            && b.is_finite()
            && b.abs().max_element() <= 2048.
            && (a - b).xz().length_squared() > 0.0001
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Track {
    fps: u32,
    frames: Vec<Pose>,
}

struct Frame {
    pose: Pose,
    sky: Exposure,
}

#[derive(Resource, Default)]
pub struct Sequence {
    frames: Vec<Frame>,
    output: PathBuf,
    fps: u32,
    cursor: usize,
    warm: u8,
    pending: usize,
}

impl Sequence {
    pub fn load(
        file: Option<&Path>,
        seed: u64,
        climate: district::Climate,
    ) -> Result<Self, String> {
        let Some(file) = file else {
            return Ok(Self::default());
        };
        let mut bytes = Vec::new();
        std::fs::File::open(file)
            .and_then(|f| f.take(8 * 1024 * 1024 + 1).read_to_end(&mut bytes))
            .map_err(|e| e.to_string())?;
        if bytes.len() > 8 * 1024 * 1024 {
            return Err("Camera track is larger than 8 MiB".into());
        }
        let data: Track = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        if !(1..=120).contains(&data.fps)
            || !(1..=36_000).contains(&data.frames.len())
            || !data.frames.iter().all(Pose::valid)
        {
            return Err("Invalid frame count, rate, view or camera coordinates".into());
        }
        let fps = data.fps;
        let mut last: Option<(usize, Exposure)> = None;
        let frames = data
            .frames
            .into_iter()
            .map(|pose| {
                let weather = Exposure::at(climate, seed, 0, pose.seconds);
                let sky = if let Some((view, mut air)) = last
                    && view == pose.view
                {
                    air.track(weather, 1. / fps as f32, true);
                    air
                } else {
                    weather
                };
                last = Some((pose.view, sky));
                Frame { pose, sky }
            })
            .collect();
        // Refuse to mix frames or overwrite a previous recording.
        let output = file.with_extension("frames");
        std::fs::create_dir(&output)
            .map_err(|e| format!("Could not create {} ({e})", output.display()))?;
        Ok(Self {
            frames,
            output,
            fps,
            ..default()
        })
    }
    pub fn enabled(&self) -> bool {
        !self.frames.is_empty()
    }
    pub fn time(&self) -> Option<f32> {
        if self.enabled() {
            Some(self.cursor as f32 / self.fps as f32)
        } else {
            None
        }
    }
    pub fn sky(&self) -> Option<Exposure> {
        self.frames.get(self.cursor).map(|f| f.sky)
    }
    pub fn advance(&self, session: &mut Session, eye: &mut Observer) {
        let Some(frame) = self.frames.get(self.cursor) else {
            return;
        };
        let p = &frame.pose;
        if session.dial.target != p.seconds {
            session.seek(p.seconds as i64 - session.dial.target as i64);
        }
        session.update(0.);
        *eye = Observer::looking_at(p.view - 1, p.eye, p.focus);
    }
}

/// Each request has its own observer, so driver readbacks can finish out
/// of order. Bound the number of outstanding pixel buffers on slow systems.
pub fn photograph(
    mut commands: Commands,
    mut seq: ResMut<Sequence>,
    captures: Res<crate::diagnostics::Captures>,
    live: Res<Session>,
    ui: Res<Interface>,
    blocks: Res<Stream>,
    light: Res<crate::irradiance::Field>,
    mut exit: MessageWriter<AppExit>,
) {
    if !seq.enabled() {
        return;
    }
    if seq.cursor == seq.frames.len() {
        if seq.pending == 0 {
            info!(
                "Recorded {} frames at {} frames per second",
                seq.cursor, seq.fps
            );
            exit.write(AppExit::Success);
        }
        return;
    }
    if !ui.ready
        || live.seeking
        || live.shown != seq.frames[seq.cursor].pose.seconds
        || blocks.pending > 0
        || light.pending
        || seq.pending >= 4
    {
        return;
    }
    if seq.warm < 5 {
        seq.warm += 1;
        return;
    }
    let i = seq.cursor;
    let path = seq.output.join(format!("{i:06}.png"));
    commands.spawn(captures.screenshot()).observe(
        move |event: On<ScreenshotCaptured>,
              mut seq: ResMut<Sequence>,
              mut exit: MessageWriter<AppExit>| {
            seq.pending -= 1;
            if let Err(reason) = write_png(event, path.clone()) {
                error!("Could not record frame {i} ({reason})");
                exit.write(AppExit::error());
            } else if i.is_multiple_of(seq.fps as usize) || i + 1 == seq.frames.len() {
                info!("Recorded frame {} of {}", i + 1, seq.frames.len());
            }
        },
    );
    seq.pending += 1;
    seq.cursor += 1;
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn camera_track_is_bounded_and_never_overwrites_a_capture() {
        let path = std::env::temp_dir().join(format!("bellwater-move-{}.json", std::process::id()));
        let mut pose = Pose {
            seconds: 0,
            view: 1,
            eye: [0., 1.7, 10.],
            focus: [0., 1.7, -5.],
        };
        assert!(pose.valid());
        pose.seconds = LIMIT + 1;
        assert!(!pose.valid());
        pose.seconds = LIMIT;
        assert!(pose.valid());
        pose.focus = pose.eye;
        assert!(!pose.valid());
        std::fs::write(
            &path,
            r#"{"fps":24,"frames":[{"seconds":0,"view":1,"eye":[0,2,1],"focus":[1,2,0]}]}"#,
        )
        .unwrap();
        let seq = Sequence::load(Some(&path), 1, district::Climate::default()).unwrap();
        assert_eq!(seq.time(), Some(0.));
        assert!(Sequence::load(Some(&path), 1, district::Climate::default()).is_err());
        std::fs::remove_dir(seq.output).unwrap();
        std::fs::remove_file(path).unwrap();
    }
}
