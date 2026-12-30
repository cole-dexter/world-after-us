//! Local regression harness. Feed the same KeyboardInput messages as the
//! desktop backend into Bevy *before* its input systems run. No alternate
//! dispatch, camera, clock, synthetic success path or access to player slots.
use crate::{
    archive::Archive, clock::Session, controls::Interface, irradiance::Field, world::Stream,
};
use bevy::{
    input::{
        ButtonState, InputSystems,
        keyboard::{Key, KeyboardInput, NativeKey},
    },
    prelude::*,
    window::PrimaryWindow,
};
use std::{io::Read, path::Path};

#[derive(Default, Resource)]
pub struct Rehearsal {
    sequence: Vec<(String, Vec<KeyCode>)>,
    step: usize,
    release: Vec<KeyCode>,
    ready: usize,
}

fn parse(script: &[u8]) -> Result<Rehearsal, String> {
    use KeyCode::*;
    let keys = [
        Escape,
        Enter,
        Space,
        Backspace,
        Tab,
        Home,
        Period,
        Comma,
        Minus,
        Equal,
        BracketLeft,
        BracketRight,
        ArrowDown,
        ArrowLeft,
        ArrowRight,
        ArrowUp,
        ShiftLeft,
        ControlLeft,
        Digit0,
        Digit1,
        Digit2,
        Digit3,
        Digit4,
        Digit5,
        Digit6,
        Digit7,
        Digit8,
        Digit9,
        KeyA,
        KeyB,
        KeyC,
        KeyD,
        KeyE,
        KeyF,
        KeyG,
        KeyH,
        KeyI,
        KeyJ,
        KeyK,
        KeyL,
        KeyM,
        KeyN,
        KeyO,
        KeyP,
        KeyQ,
        KeyR,
        KeyS,
        KeyT,
        KeyU,
        KeyV,
        KeyW,
        KeyX,
        KeyY,
        KeyZ,
        F1,
        F2,
        F3,
        F5,
        F6,
        F7,
        F8,
        F9,
        F11,
        F12,
    ];
    let labels: Vec<_> = keys.iter().map(|k| format!("{k:?}")).collect();
    let entries: Vec<String> = serde_json::from_slice(script).map_err(|e| e.to_string())?;
    if !(1..=512).contains(&entries.len()) {
        return Err("Expected 1 to 512 key presses".into());
    }
    let mut sequence = vec![];
    for (i, text) in entries.iter().enumerate() {
        let mut chord = vec![];
        if text != "Wait" {
            for name in text.split('+') {
                let j = labels
                    .iter()
                    .position(|v| v == name)
                    .ok_or_else(|| format!("Unknown key at step {}", i + 1))?;
                if chord.contains(&keys[j]) || chord.len() >= 3 {
                    return Err("Invalid chord".into());
                }
                chord.push(keys[j]);
            }
        }
        if (chord.contains(&ControlLeft) && chord.contains(&KeyQ)) != (i + 1 == entries.len()) {
            return Err("Only the final step must quit with ControlLeft+KeyQ".into());
        }
        sequence.push((text.clone(), chord));
    }
    Ok(Rehearsal {
        sequence,
        ..default()
    })
}

impl Rehearsal {
    pub fn load(file: Option<&Path>) -> Result<(Self, Archive), String> {
        let Some(file) = file else {
            return Ok((Self::default(), Archive::default()));
        };
        let mut bytes = vec![];
        std::fs::File::open(file)
            .and_then(|f| f.take(65_537).read_to_end(&mut bytes))
            .map_err(|e| e.to_string())?;
        if bytes.len() > 65_536 {
            return Err("Keyboard script exceeds 64 KiB".into());
        }
        let replay = parse(&bytes)?;
        let dir = file.with_extension("run");
        std::fs::create_dir(&dir)
            .map_err(|e| format!("Need a new directory {} ({e})", dir.display()))?;
        Ok((replay, Archive(dir)))
    }
}

pub fn plugin(app: &mut App) {
    if !app.world().resource::<Rehearsal>().sequence.is_empty() {
        app.add_systems(PreUpdate, deliver.before(InputSystems));
    }
}

fn deliver(
    mut replay: ResMut<Rehearsal>,
    ui: Res<Interface>,
    session: Res<Session>,
    stream: Res<Stream>,
    light: Res<Field>,
    window: Single<Entity, With<PrimaryWindow>>,
    mut keyboard: MessageWriter<KeyboardInput>,
    mut exit: MessageWriter<AppExit>,
) {
    let mut push = |code: KeyCode, state: ButtonState| {
        let name = format!("{code:?}");
        let text = name
            .strip_prefix("Digit")
            .or_else(|| name.strip_prefix("Key"));
        let logical_key = text.map_or(Key::Unidentified(NativeKey::Unidentified), |s| {
            Key::Character(s.into())
        });
        keyboard.write(KeyboardInput {
            key_code: code,
            logical_key,
            state,
            text: if state == ButtonState::Pressed {
                text.map(Into::into)
            } else {
                None
            },
            repeat: false,
            window: *window,
        });
    };
    if replay.step == replay.sequence.len() {
        // The ordinary Ctrl+Q handler was expected to end the previous frame.
        eprintln!("Quit was not handled");
        exit.write(AppExit::error());
        return;
    }
    if !replay.release.is_empty() {
        for key in replay.release.drain(..).rev() {
            push(key, ButtonState::Released);
        }
        return;
    }
    if !ui.ready || session.seeking || stream.pending > 0 || light.pending {
        replay.ready = 0;
        return;
    }
    replay.ready += 1;
    if replay.step == 0 && replay.ready < 4 {
        return;
    }
    let (label, chord) = &replay.sequence[replay.step];
    println!("INPUT {} {label}", replay.step + 1);
    for &key in chord {
        push(key, ButtonState::Pressed);
    }
    replay.release = chord.clone();
    replay.step += 1;
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_bounded_list_of_local_input_events_is_accepted() {
        for invalid in [
            "[]",
            r#"["f"]"#,
            r#"["ControlLeft+KeyQ","ControlLeft+KeyQ"]"#,
            r#"["Digit9+Digit9","ControlLeft+KeyQ"]"#,
            r#"["Wait",2]"#,
            r#"["dir","ControlLeft+KeyQ"]"#,
        ] {
            assert!(parse(invalid.as_bytes()).is_err());
        }
        let test = parse(br#"["Wait","Digit7","ShiftLeft+KeyY","ControlLeft+KeyQ"]"#).unwrap();
        assert_eq!(test.sequence[2].1, [KeyCode::ShiftLeft, KeyCode::KeyY]);
    }
}
