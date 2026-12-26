#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
#![allow(clippy::too_many_arguments)]
mod archive;
mod args;
mod camera;
mod clock;
mod controls;
mod hud;
mod inspect;
mod light;
mod world;
use archive::Archive;
use args::Options;
use bevy::{prelude::*, window::WindowResolution};
use clock::Session;
use district::Timeline;
fn main() -> AppExit {
    let args = std::env::args().skip(1);
    if std::env::args().any(|s| s == "--help" || s == "-h") {
        println!("{}", args::HELP);
        return AppExit::Success;
    }
    let options = match Options::parse(args) {
        Ok(o) => o,
        Err(error) => {
            eprintln!("{error}\n{}", args::HELP);
            return AppExit::error();
        }
    };
    let archive = Archive::default();
    let mut settings = archive.settings();
    if let Some(q) = options.quality {
        settings.quality = q;
    }
    if options.windowed {
        settings.fullscreen = false;
    }
    let mut history = Timeline::new(options.seed);
    history.seek(options.t);
    let mut session = Session::new(history);
    session.dial.paused = options.paused;
    let (w, h) = options.size;
    let eye = camera::Observer::at(options.view);
    let ui = controls::Interface::new(&options);
    App::new()
        .insert_resource(session)
        .insert_resource(ui)
        .insert_resource(eye)
        .insert_resource(settings)
        .insert_resource(archive)
        .insert_resource(options)
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "The World After Us".into(),
                mode: controls::window_mode(settings.fullscreen),
                resize_constraints: bevy::window::WindowResizeConstraints {
                    min_width: 800.,
                    min_height: 450.,
                    ..default()
                },
                resolution: WindowResolution::new(w, h),
                ..default()
            }),
            ..default()
        }))
        .add_plugins(light::Atmospherics)
        .add_systems(Startup, (world::init, hud::init))
        .add_systems(
            Update,
            (
                controls::input,
                camera::sync,
                world::stream,
                world::wind,
                inspect::overlay,
                hud::draw,
                record,
            )
                .chain(),
        )
        .run()
}
fn record(
    mut commands: Commands,
    mut frames: Local<usize>,
    stream: Res<world::Stream>,
    args: Res<Options>,
    mut exit: MessageWriter<AppExit>,
) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    if stream.pending == 0 {
        *frames += 1;
        if *frames == 4 {
            info!(
                "READY {} vertices {} batches {} trees {} ms",
                stream.vertices, stream.batches, stream.trees, stream.compiled_ms
            );
            if let Some(path) = &args.capture {
                commands
                    .spawn(Screenshot::primary_window())
                    .observe(save_to_disk(path.clone()));
            }
        }
        if *frames == 8 && args.capture.is_some() {
            exit.write(AppExit::Success);
        }
    }
}
