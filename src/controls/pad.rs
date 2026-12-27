//! One optional controller. Keep analog input out of menus so returning from
//! a field cannot also move the observer on the same frame.
use super::{Action as A, Interface, Page};
use bevy::{prelude::GamepadButton as Pad, prelude::*};

fn digits(pad: &Gamepad, value: &mut String) {
    if pad.just_pressed(Pad::DPadLeft) {
        value.pop();
    } else if pad.just_pressed(Pad::DPadRight) {
        if value.len() < 20 {
            value.push('0');
        }
    } else if pad.just_pressed(Pad::DPadUp) || pad.just_pressed(Pad::DPadDown) {
        let current = value.pop().unwrap_or('0') as u8 - b'0';
        let offset = if pad.just_pressed(Pad::DPadUp) { 1 } else { 9 };
        value.push(char::from(b'0' + (current + offset) % 10));
    }
}

pub fn read(
    pad: &Gamepad,
    dt: f32,
    ui: &mut Interface,
    actions: &mut Vec<A>,
) -> (Vec3, Vec2, bool) {
    if ui.page != Page::World {
        if pad.just_pressed(Pad::East) || pad.just_pressed(Pad::Start) {
            actions.push(A::Page(Page::World));
        } else if ui.page == Page::Field {
            let n = crate::field::VISITS.len();
            if pad.just_pressed(Pad::DPadDown) {
                ui.selected = (ui.selected + 1) % n;
            }
            if pad.just_pressed(Pad::DPadUp) {
                ui.selected = (ui.selected + n - 1) % n;
            }
            if pad.just_pressed(Pad::DPadLeft) || pad.just_pressed(Pad::DPadRight) {
                ui.selected = (ui.selected + n / 2) % n;
            }
            if pad.just_pressed(Pad::South) {
                actions.push(A::Visit(ui.selected));
            }
            if pad.just_pressed(Pad::West) {
                actions.push(A::Return);
            }
        } else if matches!(ui.page, Page::Year | Page::Seed) {
            digits(pad, &mut ui.seed_input);
            if ui.page == Page::Seed && pad.just_pressed(Pad::West) {
                actions.push(A::Trial);
            }
            if ui.page == Page::Seed && pad.just_pressed(Pad::North) {
                actions.push(A::Scenario);
            }
            if pad.just_pressed(Pad::South) {
                actions.push(A::Confirm);
            }
        } else {
            if pad.just_pressed(Pad::DPadUp) || pad.just_pressed(Pad::DPadDown) {
                ui.focus_next(pad.just_pressed(Pad::DPadUp));
            }
            if pad.just_pressed(Pad::DPadLeft) || pad.just_pressed(Pad::DPadRight) {
                actions.push(ui.page_in_direction(pad.just_pressed(Pad::DPadLeft)));
            }
            if pad.just_pressed(Pad::South)
                && let Some((_, action)) = ui.focused()
            {
                actions.push(action);
            }
        }
        return (Vec3::ZERO, Vec2::ZERO, false);
    }
    let stick = |v: Vec2| {
        if v.length() > 0.17 {
            Vec2::new(v.x, -v.y)
        } else {
            Vec2::ZERO
        }
    };
    let left = stick(pad.left_stick());
    let rise = pad.get(Pad::RightTrigger2).unwrap_or(0.) - pad.get(Pad::LeftTrigger2).unwrap_or(0.);
    let pan = stick(pad.right_stick()) * dt * 2.18;
    for (button, action) in [
        (
            Pad::South,
            if ui.tour.is_some() || ui.visit.is_some() {
                A::Next
            } else {
                A::Pause
            },
        ),
        (Pad::North, A::Fly),
        (Pad::RightThumb, A::Report(false)),
        (Pad::Mode, A::Pin),
        (Pad::West, A::Inspect),
        (Pad::East, A::Compare),
        (Pad::Start, A::ToggleMenu),
        (Pad::Select, A::NextView),
        (Pad::DPadUp, A::ChangeRate(1)),
        (Pad::DPadDown, A::ChangeRate(-1)),
        (Pad::DPadLeft, A::Jump(-10)),
        (Pad::DPadRight, A::Jump(10)),
        (Pad::LeftTrigger, A::Jump(-100)),
        (Pad::RightTrigger, A::Jump(100)),
    ] {
        if pad.just_pressed(button) {
            actions.push(action);
        }
    }
    (
        Vec3::new(left.x, rise, left.y),
        pan,
        pad.pressed(Pad::LeftThumb),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(ui: &mut Interface, button: Pad) -> Vec<A> {
        let mut pad = Gamepad::default();
        pad.digital_mut().press(button);
        let mut actions = Vec::new();
        read(&pad, 0.016, ui, &mut actions);
        actions
    }

    #[test]
    fn sticks_triggers_and_world_shortcuts() {
        let mut ui = Interface::default();
        let mut pad = Gamepad::default();
        pad.analog_mut().set(GamepadAxis::LeftStickY, 0.72);
        pad.analog_mut().set(GamepadAxis::RightStickX, 0.1);
        pad.analog_mut().set(Pad::RightTrigger2, 0.36);
        pad.digital_mut().press(Pad::LeftThumb);
        let mut actions = Vec::new();
        assert_eq!(
            read(&pad, 0.1, &mut ui, &mut actions),
            (Vec3::new(0., 0.36, -0.72), Vec2::ZERO, true)
        );
        pad.analog_mut().set(GamepadAxis::RightStickX, 0.75);
        assert!(read(&pad, 0.1, &mut ui, &mut actions).1.x > 0.);
        assert_eq!(press(&mut ui, Pad::South), [A::Pause]);
        assert_eq!(press(&mut ui, Pad::RightTrigger), [A::Jump(100)]);
        assert_eq!(press(&mut ui, Pad::North), [A::Fly]);
        ui.tour = Some(0);
        assert_eq!(press(&mut ui, Pad::South), [A::Next]);
        ui.page = Page::Time;
        assert_eq!(
            read(&pad, 0.1, &mut ui, &mut actions),
            (Vec3::ZERO, Vec2::ZERO, false)
        );
        assert!(actions.is_empty());
        assert_eq!(press(&mut ui, Pad::DPadRight), [A::Page(Page::Options)]);
    }

    #[test]
    fn controller_can_edit_years_and_seeds_without_typing() {
        for page in [Page::Year, Page::Seed] {
            let mut ui = Interface { page, ..default() };
            for key in [
                Pad::DPadUp,
                Pad::DPadRight,
                Pad::DPadDown,
                Pad::DPadRight,
                Pad::DPadLeft,
            ] {
                assert!(press(&mut ui, key).is_empty());
            }
            assert_eq!(ui.seed_input, "19");
            assert_eq!(press(&mut ui, Pad::South), [A::Confirm]);
            for _ in 0..32 {
                press(&mut ui, Pad::DPadRight);
            }
            assert_eq!(ui.seed_input.len(), 20);
            press(&mut ui, Pad::DPadUp);
            assert!(ui.seed_input.ends_with('1'));
            assert_eq!(press(&mut ui, Pad::East), [A::Page(Page::World)]);
        }
    }
}
