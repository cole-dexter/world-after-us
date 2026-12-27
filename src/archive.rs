//! Local-only, restartable saves independent of the install or working directory.
use bevy::prelude::Resource;
use district::{Snapshot, Timeline};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    env, fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Quality {
    Low,
    #[default]
    Medium,
    High,
    Ultra,
    Extreme,
}
impl Quality {
    pub fn advanced(self) -> bool {
        matches!(self, Self::High | Self::Ultra | Self::Extreme)
    }
    pub fn cinematic(self) -> bool {
        matches!(self, Self::Ultra | Self::Extreme)
    }
    pub fn next(self) -> Self {
        match self {
            Self::Low => Self::Medium,
            Self::Medium => Self::High,
            Self::High => Self::Ultra,
            Self::Ultra => Self::Extreme,
            Self::Extreme => Self::Low,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Low => "Low",
            Self::Medium => "Balanced",
            Self::High => "High",
            Self::Ultra => "Ultra",
            Self::Extreme => "Extreme",
        }
    }
}

#[derive(Resource, Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub quality: Quality,
    pub fullscreen: bool,
    pub speed: f32,
    pub sensitivity: f32,
    pub invert_y: bool,
    pub large_text: bool,
    pub motion: bool,
    pub sound: bool,
    pub slot: u8,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            quality: Quality::Medium,
            fullscreen: false,
            speed: 1.,
            sensitivity: 1.,
            invert_y: false,
            large_text: false,
            motion: true,
            sound: true,
            slot: 1,
        }
    }
}

#[derive(Clone, Copy, Serialize, Deserialize, Debug, PartialEq)]
pub struct Pose {
    pub xyz: [f32; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub fly: bool,
}
impl Pose {
    pub(crate) fn valid(self) -> bool {
        self.xyz[0].abs() <= district::HALF_X
            && self.xyz[2].abs() <= district::HALF_Z
            && (-3.04..=150.).contains(&self.xyz[1])
            && self.yaw.is_finite()
            && self.pitch.abs() <= std::f32::consts::FRAC_PI_2
    }
}

const MAX_POINT: u64 = 24 * 1024 * 1024;
#[derive(Deserialize, Serialize)]
struct Envelope {
    camera: Pose,
    world: Snapshot,
}

#[derive(Resource)]
pub struct Archive(pub PathBuf);
impl Default for Archive {
    fn default() -> Self {
        if let Some(dir) = env::var_os("WORLD_AFTER_US_HOME") {
            return Self(dir.into());
        }
        #[cfg(windows)]
        let base = env::var_os("LOCALAPPDATA").map(PathBuf::from);
        #[cfg(target_os = "macos")]
        let base =
            env::var_os("HOME").map(|p| PathBuf::from(p).join("Library/Application Support"));
        #[cfg(not(any(windows, target_os = "macos")))]
        let base = env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/share")));
        Self(
            base.unwrap_or_else(|| PathBuf::from("."))
                .join("world-after-us"),
        )
    }
}
impl Archive {
    pub fn settings(&self) -> Settings {
        let mut settings: Settings =
            read(&self.0.join("settings.json"), 64 * 1024).unwrap_or_default();
        settings.speed = settings.speed.clamp(0.25, 6.);
        settings.sensitivity = settings.sensitivity.clamp(0.25, 3.);
        settings.slot = settings.slot.clamp(1, 3);
        settings
    }
    pub fn store_settings(&self, settings: &Settings) -> io::Result<()> {
        write(&self.0.join("settings.json"), settings)
    }
    fn slot(&self, n: u8) -> PathBuf {
        self.0.join(format!("point-{n}.json"))
    }
    pub fn describe(&self, n: u8) -> String {
        #[derive(Deserialize)]
        struct Header {
            world: Info,
        }
        #[derive(Deserialize)]
        struct Info {
            seed: u64,
            seconds: u64,
        }
        match read::<Header>(&self.slot(n), MAX_POINT) {
            Ok(h) => format!(
                "Year {}   /   Seed {}",
                h.world.seconds / district::YEAR,
                h.world.seed
            ),
            Err(e) if e.kind() == io::ErrorKind::NotFound => "Empty point".into(),
            Err(_) => "Unreadable point".into(),
        }
    }
    pub fn save(&self, n: u8, camera: Pose, world: Snapshot) -> io::Result<()> {
        if !camera.valid() {
            return Err(io::Error::other("Camera outside map"));
        }
        write(&self.slot(n), &Envelope { camera, world })
    }
    pub fn load(&self, n: u8) -> io::Result<(Timeline, Pose)> {
        Self::restore(&self.slot(n))
    }
    pub fn export(path: &Path, camera: Pose, world: Snapshot) -> io::Result<()> {
        if !camera.valid() {
            return Err(io::Error::other("Camera outside map"));
        }
        let bytes = serde_json::to_vec(&Envelope { camera, world })?;
        if bytes.len() > MAX_POINT as usize {
            return Err(io::Error::other("Oversize archive"));
        }
        if let Some(dir) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            fs::create_dir_all(dir)?;
        }
        let mut file = fs::File::create_new(path)?;
        file.write_all(&bytes)?;
        file.sync_all()
    }
    pub fn restore(path: &Path) -> io::Result<(Timeline, Pose)> {
        let data: Envelope = match read(path, MAX_POINT) {
            Ok(data) => data,
            Err(error) => {
                #[derive(Deserialize)]
                struct Header {
                    world: Version,
                }
                #[derive(Deserialize)]
                struct Version {
                    version: u32,
                }
                if let Ok(header) = read::<Header>(path, MAX_POINT)
                    && matches!(header.world.version, 7 | 8)
                {
                    return Err(io::Error::other(
                        "Use the matching 7 or 8 preview for this experimental history",
                    ));
                }
                return Err(error);
            }
        };
        if !data.camera.valid() {
            return Err(io::Error::other("Invalid camera"));
        }
        Ok((
            Timeline::load(data.world).map_err(io::Error::other)?,
            data.camera,
        ))
    }
}
fn read<T: DeserializeOwned>(path: &Path, limit: u64) -> io::Result<T> {
    let file = fs::File::open(path)?;
    let mut bytes = Vec::new();
    file.take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(io::Error::other("Oversize archive"));
    }
    Ok(serde_json::from_slice(&bytes)?)
}
fn write<T: Serialize>(path: &Path, value: &T) -> io::Result<()> {
    fs::create_dir_all(path.parent().unwrap())?;
    let temp = path.with_extension(format!("{}.tmp", std::process::id()));
    {
        let mut file = fs::File::create(&temp)?;
        file.write_all(&serde_json::to_vec(value)?)?;
        file.sync_all()?;
    }
    fs::rename(temp, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn graphics_cycle_round_trips_the_explicit_extreme_choice() {
        let mut q = Quality::Low;
        for label in ["Low", "Balanced", "High", "Ultra", "Extreme"] {
            assert_eq!(q.name(), label);
            let pref = Settings {
                quality: q,
                ..Settings::default()
            };
            let saved = serde_json::to_string(&pref).unwrap();
            assert_eq!(serde_json::from_str::<Settings>(&saved).unwrap().quality, q);
            q = q.next();
        }
        assert_eq!(q, Quality::Low);
        assert_eq!(Settings::default().quality, Quality::Medium);
    }
    #[test]
    fn writes_replace_and_corrupt_files_are_refused() {
        let a = Archive(env::temp_dir().join(format!("bellwater-archive-{}", std::process::id())));
        let pose = Pose {
            xyz: [0., 1.7, 20.],
            yaw: 1.,
            pitch: 0.,
            fly: false,
        };
        let mut t = Timeline::new(4);
        let config = Settings {
            large_text: true,
            slot: 2,
            ..Settings::default()
        };
        a.store_settings(&config).unwrap();
        assert_eq!(a.settings(), config);
        assert_eq!(a.describe(2), "Empty point");
        a.save(2, pose, t.now.clone()).unwrap();
        let path = a.0.join("copy.json");
        Archive::export(&path, pose, t.now.clone()).unwrap();
        assert!(Archive::export(&path, pose, t.now.clone()).is_err());
        assert!(Archive::restore(&path).unwrap().0.now == t.now);
        assert_eq!(a.describe(2), "Year 0   /   Seed 4");
        t.seek(932_000);
        a.save(2, pose, t.now.clone()).unwrap();
        let (restored, p) = a.load(2).unwrap();
        assert_eq!(pose, p);
        assert!(restored.now == t.now);
        fs::write(a.slot(2), b"{").unwrap();
        assert!(a.load(2).is_err());
        fs::remove_dir_all(a.0).unwrap();
    }
}
