//! One background photograph at a time. Moving, loading a checkpoint or
//! changing climate cannot change a shutter that has already been released.
use super::{Frozen, Progress, Settings, cores, render};
use crate::{archive::Archive, camera::Observer, clock::Session, controls::Interface};
use bevy::{asset::RenderAssetUsages, prelude::*};
use std::{
    io,
    path::PathBuf,
    sync::{Arc, atomic::Ordering},
    thread::{self, JoinHandle},
    time::{SystemTime, UNIX_EPOCH},
};

struct Job {
    progress: Arc<Progress>,
    handle: JoinHandle<io::Result<PathBuf>>,
}

#[derive(Resource, Default)]
pub struct Studio {
    job: Option<Job>,
    last: Option<PathBuf>,
    overlay: Option<(Entity, Entity, f32)>,
    pub reviewing: bool,
}

impl Drop for Studio {
    fn drop(&mut self) {
        if let Some(job) = self.job.take() {
            job.progress.stop.store(true, Ordering::Relaxed);
            let _ = job.handle.join();
        }
    }
}

fn dimensions(size: UVec2) -> (u32, u32) {
    let scale = (1920. / size.x.max(1) as f32)
        .min(1080. / size.y.max(1) as f32)
        .min(1.);
    let size = (size.as_vec2() * scale)
        .round()
        .as_uvec2()
        .max(UVec2::splat(1));
    (size.x, size.y)
}
fn layout(ratio: f32, size: Vec2) -> Node {
    let h = size.y.min(size.x / ratio);
    Node {
        width: px(h * ratio),
        height: px(h),
        ..default()
    }
}

impl Studio {
    pub fn toggle(
        &mut self,
        archive: &Archive,
        s: &Session,
        eye: &Observer,
        size: UVec2,
    ) -> String {
        if let Some(task) = &self.job {
            task.progress.stop.store(true, Ordering::Relaxed);
            return "Stopping the photograph".into();
        }
        if s.seeking {
            return "Wait for the date to settle".into();
        }
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        let target = archive
            .0
            .join("captures")
            .join(format!("photo-{}-{stamp}.png", s.shown / district::YEAR));
        let (width, height) = dimensions(size);
        let settings = Settings {
            width,
            height,
            threads: Some(cores().saturating_sub(2).max(1)),
            ..default()
        };
        let data = Frozen::new(s, eye);
        let progress = Arc::new(Progress::default());
        let report = progress.clone();
        let started = thread::Builder::new()
            .name("Photograph".into())
            .spawn(move || {
                std::fs::create_dir_all(target.parent().unwrap())?;
                render(data, settings, &target, &report)?;
                Ok(target)
            });
        match started {
            Ok(handle) => {
                self.job = Some(Job { progress, handle });
                "Photograph started   /   F8 to stop".into()
            }
            Err(e) => format!("Could not start photograph   /   {e}"),
        }
    }

    pub fn view(&mut self, ui: &mut Interface) {
        if self.last.is_some() {
            self.reviewing = true;
        } else {
            ui.toast("F8 takes a photograph on this device");
        }
    }
}

/// Keep Bevy and the window on the event loop. Only the finished local PNG
/// is uploaded, and only while the visitor has the review open.
pub fn process(
    mut commands: Commands,
    mut studio: ResMut<Studio>,
    mut ui: ResMut<Interface>,
    mut images: ResMut<Assets<Image>>,
    window: Single<Ref<Window>>,
) {
    ui.photo_percent = studio
        .job
        .as_ref()
        .map(|j| j.progress.percent.load(Ordering::Relaxed));
    if studio
        .job
        .as_ref()
        .is_some_and(|job| job.handle.is_finished())
    {
        let result = studio.job.take().unwrap().handle.join();
        ui.photo_percent = None;
        match result {
            Ok(Ok(path)) => {
                studio.last = Some(path);
                ui.toast("Saved in captures   /   F7 to view");
            }
            Ok(Err(e)) if e.kind() == io::ErrorKind::Interrupted => ui.toast("Photograph stopped"),
            Ok(Err(e)) => ui.toast(format!("Could not save photo   /   {e}")),
            Err(_) => ui.toast("Photo worker stopped"),
        }
    }

    if !studio.reviewing {
        if let Some((id, _, _)) = studio.overlay.take() {
            commands.entity(id).despawn();
        }
        return;
    }
    if let Some((_, picture, ratio)) = studio.overlay {
        if window.is_changed() {
            commands
                .entity(picture)
                .insert(layout(ratio, window.size()));
        }
        return;
    }
    let Some(ref file) = studio.last else {
        studio.reviewing = false;
        return;
    };
    let Ok(bitmap) = ::image::open(file) else {
        studio.reviewing = false;
        ui.toast("Could not reopen the saved photograph");
        return;
    };
    let ratio = bitmap.width() as f32 / bitmap.height() as f32;
    let image = images.add(Image::from_dynamic(
        bitmap,
        true,
        RenderAssetUsages::RENDER_WORLD,
    ));
    let root = commands
        .spawn((
            Node {
                width: percent(100),
                height: percent(100),
                position_type: PositionType::Absolute,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            GlobalZIndex(200),
            BackgroundColor(Color::BLACK),
        ))
        .id();
    let picture = commands
        .spawn((
            layout(ratio, window.size()),
            ImageNode::new(image),
            ChildOf(root),
        ))
        .id();
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            right: px(20.),
            bottom: px(17.),
            padding: UiRect::axes(px(13.), px(7.)),
            ..default()
        },
        Text::new("F7   /   Return to Bellwater"),
        TextFont {
            font_size: FontSize::Px(15.),
            ..default()
        },
        TextColor(Color::srgb(1., 0.93, 0.78)),
        BackgroundColor(Color::srgba(0.04, 0.055, 0.06, 0.80)),
        ChildOf(root),
    ));
    studio.overlay = Some((root, picture, ratio));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn review_limits_and_preserves_aspect_ratio() {
        assert_eq!(dimensions(UVec2::new(1200, 800)), (1200, 800));
        assert_eq!(dimensions(UVec2::new(3840, 2160)), (1920, 1080));
        assert_eq!(dimensions(UVec2::new(1440, 2160)), (720, 1080));
        let node = layout(2., Vec2::new(960., 600.));
        assert_eq!(node.height, px(480.));
        assert_eq!(node.width, px(960.));
    }
}
