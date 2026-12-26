//! Original environmental synthesis. The device callback only ever sees
//! a small mix snapshot. It never owns a world reference or blocks on the UI.
mod field;
use crate::{
    archive::Settings, args::Options, camera::Observer, clock::Session, exposure::Exposure,
};
use bevy::prelude::*;
use cpal::{
    FromSample, SampleFormat, SizedSample, Stream, StreamConfig,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use field::{Field, Mix};
use std::sync::{Arc, Mutex};
type Feed = Arc<Mutex<Mix>>;

fn output<T: SizedSample + FromSample<f32>>(
    device: &cpal::Device,
    config: StreamConfig,
    feed: Feed,
) -> Result<Stream, cpal::Error> {
    let channels = config.channels as usize;
    let mut field = Field::new(config.sample_rate);
    let mut last = Mix::default();
    device.build_output_stream(
        config,
        move |dst: &mut [T], _| {
            if let Ok(next) = feed.try_lock() {
                last = *next;
            }
            for frame in dst.chunks_exact_mut(channels) {
                let [l, r] = field.sample(last);
                if channels == 1 {
                    frame[0] = T::from_sample(0.5 * (l + r));
                } else {
                    frame[0] = T::from_sample(l);
                    frame[1] = T::from_sample(r);
                    frame[2..].fill(T::from_sample(0.));
                }
            }
        },
        |e| warn!("Sound output interrupted ({e})"),
        None,
    )
}

#[derive(Resource, Default)]
struct Ambience {
    feed: Feed,
    stream: Option<Stream>,
    attempted: bool,
    history: Option<(u64, u64, usize)>,
}
impl Ambience {
    fn open(&mut self) -> Result<(), String> {
        let device = cpal::default_host()
            .default_output_device()
            .ok_or("No output device")?;
        let config = device.default_output_config().map_err(|e| e.to_string())?;
        let feed = self.feed.clone();
        let stream = match config.sample_format() {
            SampleFormat::F32 => output::<f32>(&device, config.into(), feed),
            SampleFormat::I16 => output::<i16>(&device, config.into(), feed),
            SampleFormat::I32 => output::<i32>(&device, config.into(), feed),
            SampleFormat::U16 => output::<u16>(&device, config.into(), feed),
            SampleFormat::F64 => output::<f64>(&device, config.into(), feed),
            _ => return Err("Unsupported audio format".into()),
        }
        .map_err(|e| e.to_string())?;
        stream.play().map_err(|e| e.to_string())?;
        self.stream = Some(stream);
        info!("Environmental sound output active");
        Ok(())
    }
}

pub struct Environment;
impl Plugin for Environment {
    fn build(&self, app: &mut App) {
        app.init_resource::<Ambience>()
            .add_systems(Update, listen.after(crate::exposure::adapt));
    }
}

fn listen(
    mut audio: ResMut<Ambience>,
    settings: Res<Settings>,
    args: Res<Options>,
    eye: Res<Observer>,
    session: Res<Session>,
    view: Res<Exposure>,
) {
    if args.sequence.is_some() || args.capture.is_some() || args.profile > 0 {
        return;
    }
    if !settings.sound {
        audio.stream = None;
        audio.attempted = false;
        audio.history = None;
        return;
    }
    if !audio.attempted {
        audio.attempted = true;
        if let Err(e) = audio.open() {
            warn!("Continuing in silence ({e})");
        }
    }
    if audio.stream.is_none() {
        return;
    }
    let now = (
        session.generation,
        session.shown,
        session.snapshot.failures.len(),
    );
    let previous = audio.history.replace(now);
    let mut mix = scene(
        &eye,
        &session,
        &view,
        previous.map(|(g, t, len)| {
            (
                g == now.0 && now.2 > len && now.1 >= t && now.1 - t <= district::YEAR,
                len,
            )
        }),
    );
    if let Ok(mut shared) = audio.feed.lock() {
        if mix.impact > 0. {
            mix.event = shared.event.wrapping_add(1);
        } else {
            mix.event = shared.event;
            mix.impact = shared.impact;
            mix.impact_pan = shared.impact_pan;
        }
        *shared = mix;
    }
}

fn scene(
    eye: &Observer,
    session: &Session,
    view: &Exposure,
    crossing: Option<(bool, usize)>,
) -> Mix {
    let pos = Vec3::from_array(eye.pose.xyz);
    let right = eye.transform().right().as_vec3();
    let w = view.air;
    let mut canopy = 0.;
    let mut walls = 0.;
    let mut drop = 0.;
    let mut drip_pan = 0.;
    let mut bird_pan = 0.;
    let mut mass = 0.;
    let mut hard = 0.;
    let mut under = false;
    let i = district::index(pos.x, pos.z);
    // A small footprint around the listener. Keep stereo positions attached
    // to the district when the listener turns, even while time is stationary.
    for dz in -3..=3 {
        for dx in -3..=3 {
            let k = district::index(pos.x + dx as f32 * 4., pos.z + dz as f32 * 4.);
            let [x, z] = district::center(k);
            let d = Vec3::new(x - pos.x, 0., z - pos.z);
            let weight = 1. / (1. + d.length_squared() * 0.05);
            let pan = d.normalize_or_zero().dot(right);
            let site = &session.map.sites[k];
            let c = &session.water()[k];
            let roof = site.lot.map_or(0., |id| {
                let lot = &session.map.lots[id];
                session.snapshot.buildings[id][lot.bay(x, z)].levels as f32 * district::FLOOR_M
            });
            let wall = roof > pos.y;
            under |= wall && k == i;
            mass += weight;
            let live = weight * c.tree * view.canopy[c.species(site) as usize].leaves;
            canopy += live;
            bird_pan += live * pan;
            walls += weight * f32::from(wall);
            hard += weight
                * f32::from(site.surface.road())
                * (1. - session.snapshot.remains[k].breakup);
            let runoff = weight
                * (0.75 * f32::from(site.drain) * (1. - c.clog)
                    + 0.045 * c.pool.min(12.)
                    + 0.2 * f32::from(wall));
            drop += runoff;
            drip_pan += runoff * pan;
        }
    }
    let local = (1. - (pos.y - 2.).max(0.) / 64.).max(0.);
    let cover = (canopy / mass * 2.5).min(1.);
    let rain = (w.rain_mm_h * 0.45).min(1.) * (1. - district::snow_fraction(w.temp_c));
    let life = local * cover * (1. - rain) * ((w.temp_c - 3.) / 16.).clamp(0., 1.);
    let port = (1. - (district::HALF_X - pos.x).abs() / 65.).max(0.);

    let mut mix = Mix {
        wind: (w.wind_ms / 9.).min(1.) * (1. - walls / mass * 0.7),
        rain,
        hard: hard / mass,
        leaves: cover * local,
        shore: local * port,
        east: right.x,
        drip: local * view.pavement * (drop / mass * 3.).min(1.),
        drip_pan: drip_pan / drop.max(0.01),
        birds: life * w.daylight * (1. - 0.65 * w.sun_height.max(0.)),
        insects: life * (1. - w.daylight * 0.78),
        bird_pan: bird_pan / canopy.max(0.01),
        enclosed: f32::from(under),
        echo: (walls / mass * 1.5).min(1.),
        ..Default::default()
    };
    if let Some((true, count)) = crossing
        && !session.seeking
        && !session.dial.paused
    {
        for failure in &session.snapshot.failures[count..] {
            let [x, z] = session.map.lots[failure.lot].bay_center(failure.bay);
            let v = Vec3::new(x, failure.level as f32 * district::FLOOR_M, z) - pos;
            let power = 1. / (1. + v.length_squared() * 0.0017);
            if power > mix.impact {
                mix.impact = power;
                mix.impact_pan = right.dot(v.normalize_or_zero());
            }
        }
    }
    mix
}

/// Render a fixed listener using the live mixer, including on machines without audio.
pub fn record(
    path: &std::path::Path,
    session: &Session,
    eye: &Observer,
    exposure: &Exposure,
) -> std::io::Result<()> {
    use std::io::{BufWriter, Write};
    const RATE: u32 = 48000;
    const FRAMES: u32 = RATE * 12;
    let mut writer = BufWriter::new(std::fs::File::create_new(path)?);
    writer.write_all(b"RIFF")?;
    writer.write_all(&(36 + FRAMES * 4).to_le_bytes())?;
    writer.write_all(b"WAVEfmt ")?;
    for n in [16u32, 1 | (2 << 16), RATE, RATE * 4, 4 | (16 << 16)] {
        writer.write_all(&n.to_le_bytes())?;
    }
    writer.write_all(b"data")?;
    writer.write_all(&(FRAMES * 4).to_le_bytes())?;
    let mut field = Field::new(RATE);
    let mix = scene(eye, session, exposure, None);
    for i in 0..FRAMES {
        let f = ((FRAMES - i) as f32 / (RATE as f32 * 0.5)).min(1.);
        for channel in field.sample(mix) {
            writer.write_all(&((channel * f * 32767.) as i16).to_le_bytes())?;
        }
    }
    writer.flush()
}
