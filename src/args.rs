use crate::archive::Quality;
use bevy::prelude::*;
use district::{DAY, DEFAULT_SEED, LIMIT, MAX_YEAR, YEAR};
use std::path::PathBuf;

pub fn help() -> String {
    format!(
        "The World After Us
  --seed N                Choose a deterministic district
  --trial 0..16           Reference or paired parameter perturbation
  --restore FILE.json     Resume a field point or slot, paused
  --field 1..16           Open a saved visit or simulate the same date
  --make-field DIR        Generate visits here. Optional --climate filters them
  --write-point FILE.json Save a new portable point and exit
  --readings FILE.json    Export weather, terrain, vehicles and bays, then exit
  --camera x,y,z,x,y,z    Eye and aim point in metres
  --year 0..{MAX_YEAR}          Start at an anniversary
  --days N                Advance by additional days
  --hours N               Advance by additional hours
  --seconds N             Advance by additional seconds
  --view 1..7             Start at a particular viewpoint
  --size WIDTHxHEIGHT     Window dimensions
  --low | --medium | --high | --ultra | --extreme
  --climate NAME          bellwater (default), portland, warm, highwater, historical,
                          sheltered, exposed, gauge or hourly
  --windowed              Override saved fullscreen
  --paused                Start with time stopped
  --hide-ui               Start in photo mode
  --listen FILE.wav       Save 12 seconds of stereo ambience at this view and exit
  --offscreen             Render capture, sequence or profile into a GPU texture
  --rehearse FILE.json    Replay keyboard input offscreen in a new FILE.run directory
  --capture FILE.png      Save the settled view, then exit
  --photo FILE.png        Trace a still on the CPU, then exit
  --samples N             Paths per photo pixel, 1 to 4096 (default 32)
  --focus METRES          Focus a thin lens at f/2.8, 0.1 to 1000 m
  --ev STOPS              Fixed exposure multiplier in stops, -6 to 6
  --threads N             Photo workers, 1 to 64 (default available cores)
  --unfiltered            Skip photographic noise reduction
  --compare FILE.png      Also save the same samples without noise reduction
  --scramble N            Change only the photo sample sequence (0..4294967295)
  --plates DIR            Inspect centre-ray depth, material and normals in a new folder
  --sequence FILE.json    Record a scripted native camera pass into FILE.frames
  --profile N             Measure N frames after warm-up, then exit
  --trace                 Write frame state as JSON lines to stdout
  --verify                Check model and mesh generation without a display"
    )
}

#[derive(Resource, Debug)]
pub struct Options {
    pub seed: u64,
    pub climate: district::Climate,
    pub field: Option<usize>,
    pub make_field: Option<PathBuf>,
    pub explicit_climate: bool,
    pub trial: u8,
    pub restore: Option<PathBuf>,
    pub write_point: Option<PathBuf>,
    pub readings: Option<PathBuf>,
    pub custom_view: bool,
    pub camera: Option<([f32; 3], [f32; 3])>,
    pub t: u64,
    pub view: usize,
    pub size: (u32, u32),
    pub quality: Option<Quality>,
    pub windowed: bool,
    pub paused: bool,
    pub hide: bool,
    pub offscreen: bool,
    pub rehearse: Option<PathBuf>,
    pub photo: Option<PathBuf>,
    pub exposure: crate::photo::Settings,
    pub capture: Option<PathBuf>,
    pub listen: Option<PathBuf>,
    pub sequence: Option<PathBuf>,
    pub profile: usize,
    pub verify: bool,
    pub trace: bool,
}
impl Options {
    pub fn timeline(&self) -> Result<(district::Timeline, Option<crate::archive::Pose>), String> {
        if let Some(id) = self.field {
            return crate::field::load(id);
        }
        if let Some(p) = self.restore.as_deref() {
            let (t, pose) = crate::archive::Archive::restore(p).map_err(|e| e.to_string())?;
            return Ok((t, Some(pose)));
        }
        let mut t = district::Timeline::trial(self.seed, self.climate, self.trial)?;
        t.seek(self.t);
        Ok((t, None))
    }
    pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Self, String> {
        let mut args = args.into_iter();
        let mut out = Self {
            seed: DEFAULT_SEED,
            climate: district::Climate::default(),
            custom_view: false,
            field: None,
            make_field: None,
            explicit_climate: false,
            trial: 0,
            restore: None,
            write_point: None,
            readings: None,
            camera: None,
            t: 0,
            view: 0,
            size: (1280, 720),
            quality: None,
            windowed: false,
            paused: false,
            hide: false,
            offscreen: false,
            rehearse: None,
            photo: None,
            exposure: Default::default(),
            capture: None,
            listen: None,
            sequence: None,
            profile: 0,
            verify: false,
            trace: false,
        };
        let mut photo_options = false;
        let mut history = false;
        let mut viewpoint = false;
        while let Some(flag) = args.next() {
            history |= matches!(
                flag.as_str(),
                "--year" | "--days" | "--hours" | "--seconds" | "--trial" | "--seed" | "--climate"
            );
            viewpoint |= flag == "--view";
            photo_options |= matches!(
                flag.as_str(),
                "--samples"
                    | "--threads"
                    | "--ev"
                    | "--focus"
                    | "--unfiltered"
                    | "--compare"
                    | "--scramble"
                    | "--plates"
            );
            let mut next = || {
                args.next()
                    .ok_or_else(|| format!("Missing value after {flag}"))
            };
            let number = |v: String| {
                v.parse::<u64>()
                    .map_err(|_| format!("Invalid number after {flag}"))
            };
            match flag.as_str() {
                "--field" => {
                    let id = number(next()?)?;
                    if !(1..=crate::field::VISITS.len() as u64).contains(&id) {
                        return Err("Visit outside 1 to 16".into());
                    }
                    out.field = Some(id as usize - 1);
                    out.paused = true;
                }
                "--make-field" => out.make_field = Some(next()?.into()),
                "--trial" => {
                    let n = number(next()?)?;
                    if n > u64::from(district::TRIALS) {
                        return Err("Trial outside 0 to 16".into());
                    }
                    out.trial = n as u8;
                }
                "--restore" | "--write-point" | "--readings" => {
                    let p = PathBuf::from(next()?);
                    if p.extension()
                        .is_none_or(|x| !x.eq_ignore_ascii_case("json"))
                    {
                        return Err("Expected .json point".into());
                    }
                    if flag == "--restore" {
                        out.restore = Some(p);
                        out.paused = true;
                    } else if flag == "--readings" {
                        out.readings = Some(p);
                        out.paused = true;
                    } else {
                        out.write_point = Some(p);
                    }
                }
                "--camera" => {
                    let coords = next()?
                        .split(',')
                        .map(|v| v.trim().parse::<f32>())
                        .collect::<Result<Vec<_>, _>>()
                        .map_err(|_| "Expected six numbers")?;
                    let [x, y, z, a, b, c]: [f32; 6] =
                        coords.try_into().map_err(|_| "Expected six numbers")?;
                    let d = vec3(a - x, b - y, c - z);
                    if !d.length_squared().is_finite()
                        || d.length_squared() < 1e-6
                        || x.abs() > district::HALF_X
                        || z.abs() > district::HALF_Z
                        || !(-3.04..=150.).contains(&y)
                    {
                        return Err("Invalid camera or aim".into());
                    }
                    out.camera = Some(([x, y, z], [a, b, c]));
                }
                "--climate" => {
                    out.explicit_climate = true;
                    out.climate = match next()?.as_str() {
                        "bellwater" => district::Climate::Bellwater,
                        "portland" => district::Climate::Portland,
                        "warm" => district::Climate::Warm,
                        "highwater" => district::Climate::HighWater,
                        "historical" => district::Climate::Historical,
                        "sheltered" => district::Climate::Sheltered,
                        "exposed" => district::Climate::Exposed,
                        "gauge" => district::Climate::Gauge,
                        "hourly" => district::Climate::Hourly,
                        _ => {
                            return Err(
                                "Expected bellwater, portland, warm, highwater, historical, sheltered, exposed, gauge or hourly"
                                    .into(),
                            );
                        }
                    }
                }
                "--ultra" => out.quality = Some(Quality::Ultra),
                "--extreme" => out.quality = Some(Quality::Extreme),
                "--low" => out.quality = Some(Quality::Low),
                "--medium" => out.quality = Some(Quality::Medium),
                "--high" => out.quality = Some(Quality::High),
                "--year" => out.t = out.t.saturating_add(number(next()?)?.saturating_mul(YEAR)),
                "--days" => out.t = out.t.saturating_add(number(next()?)?.saturating_mul(DAY)),
                "--hours" => out.t = out.t.saturating_add(number(next()?)?.saturating_mul(3600)),
                "--seconds" => out.t = out.t.saturating_add(number(next()?)?),
                "--seed" => out.seed = number(next()?)?,
                "--view" => {
                    let n = number(next()?)?;
                    if !(1..=crate::camera::VIEWS.len() as u64).contains(&n) {
                        return Err("View outside 1 to 7".into());
                    }
                    out.view = n as usize - 1;
                }
                "--size" => {
                    let v = next()?;
                    let (w, h) = v.split_once('x').ok_or("Expected WIDTHxHEIGHT")?;
                    let (w, h) = (number(w.into())?, number(h.into())?);
                    if !(32..=7680).contains(&w) || !(32..=4320).contains(&h) {
                        return Err("Size outside 32x32 to 7680x4320".into());
                    }
                    out.size = (w as u32, h as u32);
                }
                "--offscreen" => out.offscreen = true,
                "--rehearse" => {
                    out.rehearse = Some(PathBuf::from(next()?));
                    out.offscreen = true;
                    out.trace = true;
                    out.paused = true;
                }
                "--paused" => out.paused = true,
                "--windowed" => out.windowed = true,
                "--hide-ui" => out.hide = true,
                "--verify" => out.verify = true,
                "--trace" => out.trace = true,
                "--profile" => out.profile = number(next()?)?.clamp(1, 100_000) as usize,
                "--sequence" => {
                    out.sequence = Some(PathBuf::from(next()?));
                    out.paused = true;
                }
                "--listen" => {
                    let p = PathBuf::from(next()?);
                    if p.extension()
                        .is_none_or(|ext| !ext.eq_ignore_ascii_case("wav"))
                    {
                        return Err("Expected .wav path".into());
                    }
                    out.listen = Some(p);
                }
                "--scramble" => {
                    out.exposure.scramble = u32::try_from(number(next()?)?)
                        .map_err(|_| "Expected a 32-bit photo scramble")?;
                }
                "--plates" => out.exposure.plates = Some(next()?.into()),
                "--samples" => {
                    let n = number(next()?)?;
                    if !(1..=4096).contains(&n) {
                        return Err("Expected 1 to 4096 photo samples per pixel".into());
                    }
                    out.exposure.samples = n as u32;
                }
                "--threads" => {
                    let n = number(next()?)?;
                    if !(1..=64).contains(&n) {
                        return Err("Expected 1 to 64 workers".into());
                    }
                    out.exposure.threads = Some(n as usize);
                }
                "--focus" | "--ev" => {
                    let v = next()?
                        .parse::<f32>()
                        .map_err(|_| format!("Invalid number after {flag}"))?;
                    if flag == "--ev" {
                        if !(-6.0..=6.).contains(&v) {
                            return Err("Exposure outside -6 to 6 stops".into());
                        }
                        out.exposure.ev = Some(v);
                    } else {
                        if !(0.10..=1000.).contains(&v) {
                            return Err("Focus outside 0.1 to 1000 m".into());
                        }
                        out.exposure.focus = Some(v);
                    }
                }
                "--unfiltered" => out.exposure.filter = false,
                "--photo" | "--compare" | "--capture" => {
                    let file = PathBuf::from(next()?);
                    if file
                        .extension()
                        .is_none_or(|e| !e.eq_ignore_ascii_case("png"))
                    {
                        return Err("Expected .png path".into());
                    }
                    out.paused = true;
                    match flag.as_str() {
                        "--photo" => out.photo = Some(file),
                        "--compare" => out.exposure.unfiltered = Some(file),
                        _ => out.capture = Some(file),
                    }
                }
                _ => return Err(format!("Unknown option {flag}")),
            }
        }
        if out.readings.is_some()
            && (out.photo.is_some()
                || out.make_field.is_some()
                || out.offscreen
                || out.write_point.is_some()
                || out.verify
                || out.profile > 0
                || out.capture.is_some()
                || out.sequence.is_some()
                || out.listen.is_some())
        {
            return Err("Export readings as a separate operation".into());
        }
        if out.photo.is_some() {
            if out.make_field.is_some()
                || out.verify
                || out.offscreen
                || out.capture.is_some()
                || out.sequence.is_some()
                || out.profile > 0
                || out.write_point.is_some()
                || out.listen.is_some()
            {
                return Err("Take a CPU photograph as a separate operation".into());
            }
            if let Some(path) = &out.exposure.unfiltered
                && (!out.exposure.filter || out.photo.as_ref() == Some(path))
            {
                return Err("Comparison requires reconstruction and a different PNG path".into());
            }
            if let Some(dir) = &out.exposure.plates
                && (out.photo.as_ref() == Some(dir)
                    || out.exposure.unfiltered.as_ref() == Some(dir))
            {
                return Err("Choose a new folder separate from the photographs".into());
            }
            (out.exposure.width, out.exposure.height) = out.size;
        } else if photo_options {
            return Err("Photo controls require --photo FILE.png".into());
        } else if out.size.0 < 800 || out.size.1 < 450 {
            return Err("Windows require at least 800x450".into());
        }
        if out.make_field.is_some()
            && (out.seed != DEFAULT_SEED
                || out.trial != 0
                || out.t != 0
                || viewpoint
                || out.camera.is_some()
                || out.restore.is_some()
                || out.field.is_some()
                || out.write_point.is_some()
                || out.capture.is_some()
                || out.sequence.is_some()
                || out.listen.is_some()
                || out.verify
                || out.profile > 0)
        {
            return Err("Generate field points as a separate operation".into());
        }
        if out.field.is_some() && out.restore.is_some() {
            return Err("Choose a visit or a saved point".into());
        }
        if (out.restore.is_some() || out.field.is_some()) && (history || out.sequence.is_some()) {
            return Err("A point supplies its own seed, climate, trial and time".into());
        }
        out.custom_view = viewpoint || out.camera.is_some();
        if viewpoint && out.camera.is_some() {
            return Err("Choose a landmark or camera coordinates".into());
        }
        if out.write_point.is_some()
            && (out.sequence.is_some()
                || out.capture.is_some()
                || out.listen.is_some()
                || out.profile > 0
                || out.verify)
        {
            return Err("Writing a point is a standalone operation".into());
        }
        if out.rehearse.is_some() {
            if out.capture.is_some()
                || out.sequence.is_some()
                || out.profile > 0
                || out.make_field.is_some()
                || out.write_point.is_some()
                || out.readings.is_some()
                || out.listen.is_some()
                || out.verify
            {
                return Err("Rehearse as a separate operation".into());
            }
        } else if out.offscreen
            && out.capture.is_none()
            && out.sequence.is_none()
            && out.profile == 0
        {
            return Err("Offscreen mode needs a capture, sequence or profile".into());
        }
        if out.listen.is_some()
            && (out.sequence.is_some() || out.capture.is_some() || out.profile > 0 || out.verify)
        {
            return Err("Field recording is a standalone output mode".into());
        }
        if out.t > LIMIT {
            return Err(format!("Time outside 0 to {MAX_YEAR} years"));
        }
        if out.verify && (out.capture.is_some() || out.profile > 0) {
            return Err("--verify runs without a window and cannot capture or profile".into());
        }
        if out.sequence.is_some()
            && (out.verify
                || out.profile > 0
                || out.capture.is_some()
                || out.t != 0
                || viewpoint
                || out.camera.is_some())
        {
            return Err("A camera sequence supplies its own view, time and capture mode".into());
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rehearsal_is_isolated_paused_and_display_free() {
        let parse = |s: &str| Options::parse(s.split_whitespace().map(String::from));
        let a = parse("--rehearse keys.json --low").unwrap();
        assert!(a.offscreen && a.paused && a.trace);
        for other in [
            "--photo a.png",
            "--verify",
            "--profile 1",
            "--capture a.png",
            "--sequence a.json",
            "--readings a.json",
            "--write-point a.json",
            "--listen sound.wav",
            "--make-field folder",
        ] {
            assert!(
                parse(&format!("--rehearse keys.json {other}")).is_err(),
                "{other}"
            );
        }
    }

    #[test]
    fn photographic_controls_check_units_combinations_and_bounds() {
        let parse = |s: &str| Options::parse(s.split_whitespace().map(String::from));
        for invalid in [
            "--photo a.png --threads 0",
            "--photo a.png --scramble 4294967296",
            "--photo a.png --plates a.png",
            "--scramble 1979",
            "--plates x",
            "--photo x.png --ev NaN",
            "--focus 3",
            "--photo x.png --focus inf",
            "--photo x.png --compare x.png",
            "--photo x.png --capture y.png",
            "--photo x.png --samples 0",
            "--photo file.jpg",
            "--photo img.png --threads 65",
            "--photo img.png --samples 4097",
        ] {
            assert!(parse(invalid).is_err(), "{invalid}");
        }
        let set=parse("--photo x.png --field 14 --ev -0.4 --focus 7.2 --threads 3 --compare y.png --size 80x45 --samples 512 --scramble 1922 --plates p").unwrap();
        assert_eq!(set.exposure.height, 45);
        assert_eq!(set.exposure.ev, Some(-0.4));
        assert_eq!(set.exposure.threads, Some(3));
        assert_eq!(set.exposure.scramble, 1922);
        assert_eq!(set.exposure.plates, Some("p".into()));
        assert!(set.paused);
    }

    #[test]
    fn cli_bounds_and_capture_are_explicit() {
        let parse = |line: &str| Options::parse(line.split_whitespace().map(String::from));
        for invalid in [
            "--size 799x450",
            "--size 1920x",
            "--year 1001",
            "--year 1000 --days 1",
            "--year 1000 --seconds 1",
            "--seed -1",
            "--view 8",
            "--year",
            "--capture sample.jpg",
            "--capture sample.png --verify",
            "--web",
            "--offscreen",
            "--camera 0,0,0,0,0,0",
            "--camera NaN,0,0,2,2,2",
            "--camera 1,0,0,0,0,0 --view 3",
            "--restore old.json --year 1",
            "--trial 17",
            "--field 17",
            "--field 0",
            "--field 5 --restore a.json",
            "--field 1 --seed 2",
            "--make-field . --trial 7",
            "--write-point point.json --verify",
            "--write-point a.bin",
            "--readings a.txt",
            "--readings a.json --write-point b.json",
            "--readings a.json --photo b.png",
            "--climate mars",
            "--listen music.txt",
            "--listen scene.wav --verify",
        ] {
            assert!(parse(invalid).is_err(), "{invalid}");
        }
        assert_eq!(parse("--year 500 --days 1").unwrap().t, 500 * YEAR + DAY);
        assert_eq!(
            parse("--climate historical").unwrap().climate,
            district::Climate::Historical
        );
        assert_eq!(
            parse("--ultra --climate portland").unwrap().climate,
            district::Climate::Portland
        );
        assert_eq!(parse("--year 501").unwrap().t, 501 * YEAR);
        assert_eq!(parse("--year 1000").unwrap().t, LIMIT);
        let o =
            parse("--low --size 800x450 --seed 42 --year 1 --days 4 --view 6 --capture photo.png")
                .unwrap();
        assert!(o.paused);
        assert_eq!(
            (o.seed, o.t, o.view, o.quality),
            (42, YEAR + 4 * DAY, 5, Some(Quality::Low))
        );
    }
}
