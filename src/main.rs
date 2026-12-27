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
mod field;
mod hud;
mod inspect;
mod irradiance;
mod light;
mod meter;
mod photo;
mod reflections;
mod rehearsal;
mod sequence;
mod sound;
mod swell;
mod world;
use archive::Archive;
use args::Options;
use bevy::{prelude::*, window::WindowResolution};
use clock::Session;
fn main() -> AppExit {
    let args = std::env::args().skip(1);
    if std::env::args().any(|s| s == "--help" || s == "-h") {
        println!("{}", args::help());
        return AppExit::Success;
    }
    let mut options = match Options::parse(args) {
        Ok(o) => o,
        Err(error) => {
            eprintln!("{error}\n{}", args::help());
            return AppExit::error();
        }
    };
    if let Some(path) = &options.make_field {
        return match field::write_points(path, options.explicit_climate.then_some(options.climate))
        {
            Ok(()) => AppExit::Success,
            Err(e) => {
                eprintln!("Could not generate field points ({e})");
                AppExit::error()
            }
        };
    }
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
    let (replay, archive) = match rehearsal::Rehearsal::load(options.rehearse.as_deref()) {
        Ok(pair) => pair,
        Err(e) => {
            eprintln!("Could not start keyboard rehearsal ({e})");
            return AppExit::error();
        }
    };
    let mut settings = archive.settings();
    if let Some(q) = options.quality {
        settings.quality = q;
    }
    if options.offscreen {
        settings.sound = false;
    }
    if options.windowed || options.offscreen {
        settings.fullscreen = false;
    }
    let (history, pose) = match options.timeline() {
        Ok(world) => world,
        Err(e) => {
            eprintln!("Could not open point ({e})");
            return AppExit::error();
        }
    };
    options.seed = history.now.seed;
    options.climate = history.now.climate;
    options.trial = history.now.trial;
    options.t = history.now.seconds;
    let mut session = Session::new(history);
    session.dial.paused = options.paused || options.photo.is_some();
    session.update(0.);
    let (w, h) = options.size;
    let mut eye = camera::Observer::at(options.view);
    if let Some((origin, aim)) = options.camera {
        eye = camera::Observer::looking_at(0, origin, aim);
        eye.pose.fly = true;
        eye.departed = true;
    } else if let Some(pose) = pose.filter(|_| !options.custom_view) {
        eye.pose = pose;
        eye.departed = true;
    } else if let Some(id) = options.field.filter(|_| !options.custom_view) {
        eye = field::VISITS[id].observe(&session);
    } else if !eye.pose.fly {
        let [x, _, z] = eye.pose.xyz;
        eye.pose.xyz[1] = camera::eye_height(&session, x, z);
    }
    if let Some(path) = &options.readings {
        return match world::observations::write(&session, path) {
            Ok(()) => AppExit::Success,
            Err(e) => {
                eprintln!("Could not write readings ({e})");
                AppExit::error()
            }
        };
    }
    if let Some(path) = &options.write_point {
        return match Archive::export(path, eye.pose, session.snapshot_for_save()) {
            Ok(()) => {
                println!("Saved {}", path.display());
                AppExit::Success
            }
            Err(e) => {
                eprintln!("Could not write point ({e})");
                AppExit::error()
            }
        };
    }
    if let Some(path) = &options.photo {
        return match photo::render(
            photo::Frozen::new(&session, &eye),
            options.exposure,
            path,
            &photo::Progress::default(),
        ) {
            Ok(()) => AppExit::Success,
            Err(e) => {
                eprintln!("Could not develop photograph ({e})");
                AppExit::error()
            }
        };
    }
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
    let plugins = if options.offscreen {
        // Keep the window component as a size and input source. Never create
        // a platform window or surface. The same render graph draws to RGBA.
        #[cfg(not(any(target_os = "macos", windows)))]
        let plugins =
            plugins.disable::<bevy::render::pipelined_rendering::PipelinedRenderingPlugin>();
        plugins
            .disable::<bevy::gilrs::GilrsPlugin>()
            .disable::<bevy::winit::WinitPlugin>()
            .add(bevy::app::ScheduleRunnerPlugin::run_loop(
                std::time::Duration::ZERO,
            ))
    } else {
        plugins
    };
    let status = App::new()
        .insert_resource(track)
        .insert_resource(replay)
        .insert_resource(visual_weather)
        .insert_resource(session)
        .insert_resource(ui)
        .insert_resource(eye)
        .insert_resource(settings)
        .insert_resource(archive)
        .insert_resource(options)
        .init_resource::<field::ReturnPoint>()
        .init_resource::<photo::screen::Studio>()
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
            rehearsal::plugin,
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
                photo::screen::process,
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
