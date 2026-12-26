#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
#![allow(clippy::too_many_arguments)]
mod air;
mod archive;
mod args;
mod camera;
mod clock;
mod controls;
mod diagnostics;
mod exposure;
mod hud;
mod inspect;
mod irradiance;
mod light;
mod reflections;
mod sequence;
mod sound;
mod world;
use archive::Archive;
use args::Options;
use bevy::{prelude::*, window::WindowResolution};
use clock::Session;
use district::Timeline;
fn main() -> AppExit {
    let args = std::env::args().skip(1);
    if std::env::args().any(|s| s == "--help" || s == "-h") {
        println!("{}", args::help());
        return AppExit::Success;
    }
    let options = match Options::parse(args) {
        Ok(o) => o,
        Err(error) => {
            eprintln!("{error}\n{}", args::help());
            return AppExit::error();
        }
    };
    if options.verify {
        return diagnostics::verify(&options);
    }
    let track = match sequence::Sequence::load(
        options.sequence.as_deref(),
        options.seed,
        options.climate,
    ) {
        Ok(track) => track,
        Err(reason) => {
            eprintln!("Could not start camera sequence ({reason})");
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
    let mut history = Timeline::scenario(options.seed, options.climate);
    history.seek(options.t);
    let mut session = Session::new(history);
    session.dial.paused = options.paused;
    let (w, h) = options.size;
    let eye = camera::Observer::at(options.view);
    let ui = controls::Interface::new(&options);
    let visual_weather = exposure::Exposure::at(
        options.climate,
        options.seed,
        session.generation,
        session.shown,
    );
    if let Some(path) = &options.listen {
        return match sound::record(path, &session, &eye, &visual_weather) {
            Ok(()) => AppExit::Success,
            Err(e) => {
                eprintln!("Could not write field recording ({e})");
                AppExit::error()
            }
        };
    }
    let plugins = DefaultPlugins.build();
    // Keep native surface presentation and teardown on the event-loop thread
    // for AppKit and Win32, including the final frame after a readback.
    // The simulation, mesh workers and multithreaded ECS stay independent.
    #[cfg(any(target_os = "macos", windows))]
    let plugins = plugins.disable::<bevy::render::pipelined_rendering::PipelinedRenderingPlugin>();
    let status = App::new()
        .insert_resource(track)
        .insert_resource(visual_weather)
        .insert_resource(session)
        .insert_resource(ui)
        .insert_resource(eye)
        .insert_resource(settings)
        .insert_resource(archive)
        .insert_resource(options)
        .init_resource::<diagnostics::Captures>()
        .init_resource::<diagnostics::MainLoop>()
        .add_systems(First, diagnostics::begin)
        .add_systems(Last, diagnostics::end)
        .add_plugins(plugins.set(WindowPlugin {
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
        .add_plugins((
            light::Atmospherics,
            air::Air,
            irradiance::LocalLight,
            sound::Environment,
        ))
        .add_systems(Startup, (world::init, hud::init, window_icon))
        .add_systems(
            Update,
            (
                controls::input,
                exposure::adapt,
                camera::sync,
                world::stream,
                world::play,
                world::wind,
                world::flutter,
                inspect::overlay,
                hud::draw,
                diagnostics::record,
                sequence::photograph,
            )
                .chain(),
        )
        .run();
    info!("Window and simulation closed");
    status
}

// Window handles live on the main thread. The emblem is embedded so a shortcut
// or a file manager can launch the application from any working directory.
fn window_icon(_main: bevy::ecs::system::NonSendMarker) {
    let image = ::image::load_from_memory_with_format(
        include_bytes!("../assets/bellwater.png"),
        ::image::ImageFormat::Png,
    )
    .expect("embedded emblem")
    .into_rgba8();
    let (w, h) = image.dimensions();
    let icon = ::winit::window::Icon::from_rgba(image.into_raw(), w, h).expect("RGBA icon");
    bevy::winit::WINIT_WINDOWS.with_borrow(|windows| {
        for window in windows.windows.values() {
            window.set_window_icon(Some(icon.clone()));
        }
    });
}
