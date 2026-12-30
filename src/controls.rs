mod pad;
use crate::{
    archive::{Archive, Settings},
    args::Options,
    camera::{Observer, VIEWS},
    clock::{RATES, Session},
    world::Stream,
};
use bevy::{
    ecs::system::SystemParam,
    input::{
        keyboard::KeyboardInput,
        mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll},
    },
    math::vec3,
    prelude::*,
    window::{CursorGrabMode, CursorOptions, MonitorSelection, WindowMode},
};
use district::{LIMIT, MAX_YEAR, Timeline, YEAR};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub enum Page {
    #[default]
    World,
    Explore,
    Time,
    Options,
    Field,
    Seed,
    Year,
}
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub enum Lens {
    #[default]
    Off,
    Moisture,
    Roots,
    Damage,
    Ground,
    Salt,
    Humus,
}
impl Lens {
    fn next(self) -> Self {
        match self {
            Self::Off => Self::Moisture,
            Self::Moisture => Self::Roots,
            Self::Roots => Self::Damage,
            Self::Damage => Self::Ground,
            Self::Ground => Self::Salt,
            Self::Salt => Self::Humus,
            Self::Humus => Self::Off,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Moisture => "Moisture",
            Self::Roots => "Roots",
            Self::Damage => "Damage",
            Self::Ground => "Ground",
            Self::Salt => "Salt",
            Self::Humus => "Humus",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Page(Page),
    ToggleMenu,
    Grab,
    Fly,
    Speed(i32),
    View(usize),
    NextView,
    Pause,
    Dial(usize),
    ChangeRate(i32),
    Jump(i32),
    Season(bool),
    Compare,
    Reset,
    Guide,
    Visit(usize),
    Return,
    Trial,
    Next,
    Back,
    Inspect,
    Report(bool),
    Pin,
    Lens,
    Hide,
    Save,
    Load,
    Slot,
    Confirm,
    Graphics,
    Fullscreen,
    LargeText,
    Sensitivity,
    Invert,
    Motion,
    Sound,
    Scenario,
    Quit,
    Capture,
    Photograph,
    Review,
    None,
}
pub const TOUR: [(usize, u64, &str, &str); 6] = [
    (
        0,
        0,
        "The last service",
        "Look down the rails toward the clock. No one is coming to move the tram.",
    ),
    (
        0,
        12,
        "The first footholds",
        "Watch the wet edges of the street. Seeds settle in open joints between paving stones.",
    ),
    (
        0,
        46,
        "Under the surface",
        "Roots lift the road. Leaves collect in the gutters, and water stays longer after rain.",
    ),
    (
        2,
        88,
        "A missing tie",
        "Each corner carries part of its building. When a floor gives way, nearby walls lose support.",
    ),
    (
        1,
        148,
        "Through the roofs",
        "Rain reaches the exposed slabs. Notice how some corners outlast their neighbors.",
    ),
    (
        0,
        216,
        "The old route",
        "The rails are still here. Press C to compare this street with the afternoon you arrived.",
    ),
];

#[derive(Resource, Default)]
pub struct Interface {
    pub page: Page,
    pub inspect: bool,
    pub pin: Option<crate::inspect::Focus>,
    pub meter: usize,
    pub lens: Lens,
    pub hide: bool,
    pub tour: Option<usize>,
    pub visit: Option<usize>,
    pub selected: usize,
    pub can_return: bool,
    pub trial: u8,
    pub comparison: Option<u64>,
    pub photo_percent: Option<usize>,
    pub message: String,
    pub remaining: f32,
    pub opening: f32,
    pub seed_input: String,
    pub scenario: district::Climate,
    pub hits: Vec<(Rect, Action)>,
    pub pointer: Option<Vec2>,
    pub ready: bool,
    pub moved: bool,
    pub focus: Option<usize>,
    pub dragging: Option<usize>,
    pub save_info: String,
}
impl Interface {
    pub fn new(opts: &Options) -> Self {
        Self {
            hide: opts.hide,
            visit: opts.field,
            selected: opts.field.unwrap_or(0),
            trial: opts.trial,
            opening: if opts.capture.is_some() { 0. } else { 8. },
            ..default()
        }
    }
    fn close_field(&mut self) {
        self.visit = None;
        self.tour = None;
        self.comparison = None;
        self.lens = Lens::Off;
        self.inspect = false;
        self.pin = None;
        self.meter = 0;
        self.page = Page::World;
        self.hide = false;
        self.opening = 0.;
    }
    pub fn toast(&mut self, message: impl Into<String>) {
        self.message = message.into();
        self.remaining = 3.4;
    }
    fn page_in_direction(&self, reverse: bool) -> Action {
        let pages = [Page::Explore, Page::Time, Page::Options];
        let i = pages
            .iter()
            .position(|p| *p == self.page)
            .unwrap_or_default();
        Action::Page(pages[(i + if reverse { 2 } else { 1 }) % pages.len()])
    }
    fn focus_next(&mut self, back: bool) {
        let len = self.hits.len();
        if len == 0 {
            return;
        }
        self.focus = Some(match self.focus {
            Some(i) => (i + if back { len - 1 } else { 1 }) % len,
            None if back => len - 1,
            None => self
                .hits
                .iter()
                .position(|(_, action)| !matches!(action, Action::Page(_)))
                .unwrap_or(0),
        });
    }
    pub fn focused(&self) -> Option<(Rect, Action)> {
        self.focus.and_then(|index| self.hits.get(index).copied())
    }
    pub fn hit(&self) -> Option<Action> {
        let pos = self.pointer?;
        self.hits
            .iter()
            .rev()
            .find(|(r, _)| r.contains(pos))
            .map(|v| v.1)
    }
}

#[derive(SystemParam)]
pub struct Devices<'w, 's> {
    keys: Res<'w, ButtonInput<KeyCode>>,
    captures: Res<'w, crate::diagnostics::Captures>,
    button: Res<'w, ButtonInput<MouseButton>>,
    motion: Res<'w, AccumulatedMouseMotion>,
    wheel: Res<'w, AccumulatedMouseScroll>,
    typing: MessageReader<'w, 's, KeyboardInput>,
    drops: MessageReader<'w, 's, bevy::window::FileDragAndDrop>,
    pads: Query<'w, 's, &'static Gamepad>,
}

// These stay available even while the date or seed field owns the keyboard.
// Editing a number must not trigger a viewpoint shortcut.
fn window_shortcuts(k: &ButtonInput<KeyCode>, mut push: impl FnMut(Action)) {
    use KeyCode::*;
    if k.any_pressed([ControlLeft, ControlRight]) && k.just_pressed(KeyQ) {
        push(Action::Quit);
    }
    if k.just_pressed(F11) {
        push(Action::Fullscreen);
    }
    if k.just_pressed(F7) {
        push(Action::Review);
    }
    if k.just_pressed(F8) {
        push(Action::Photograph);
    }
    if k.just_pressed(F12) {
        push(Action::Capture);
    }
}

fn shortcuts(k: &ButtonInput<KeyCode>, mut push: impl FnMut(Action)) {
    use Action::*;
    use KeyCode::*;
    let shift = k.any_pressed([ShiftLeft, ShiftRight]);
    let sign = if shift { -1 } else { 1 };
    for (key, action) in [
        (Escape, ToggleMenu),
        (KeyH, ToggleMenu),
        (F1, ToggleMenu),
        (Tab, Grab),
        (KeyF, Fly),
        (Comma, Speed(-1)),
        (Period, Speed(1)),
        (Space, Action::Pause),
        (Minus, ChangeRate(-1)),
        (Equal, ChangeRate(1)),
        (BracketLeft, Jump(-10)),
        (BracketRight, Jump(10)),
        (KeyJ, Jump(100 * sign)),
        (KeyY, Jump(sign)),
        (KeyR, Season(shift)),
        (KeyC, Compare),
        (Home, Reset),
        (KeyG, Guide),
        (KeyN, Page(self::Page::Seed)),
        (KeyK, Page(self::Page::Year)),
        (KeyI, Inspect),
        (KeyX, Report(shift)),
        (KeyZ, Pin),
        (KeyO, Lens),
        (F2, Hide),
        (F3, Page(self::Page::Field)),
        (F5, Save),
        (F6, Slot),
        (F9, Load),
        (KeyP, Graphics),
        (KeyT, LargeText),
        (KeyL, Sensitivity),
        (KeyU, Invert),
        (KeyM, Motion),
        (KeyB, Sound),
        (KeyV, NextView),
        (Enter, Next),
        (Backspace, Back),
    ] {
        if k.just_pressed(key) {
            push(action);
        }
    }
    for (n, code) in [Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7]
        .iter()
        .enumerate()
    {
        if k.just_pressed(*code) {
            push(View(n));
        }
    }
}

fn guide(ui: &mut Interface, s: &mut Session, eye: &mut Observer, n: usize) {
    ui.page = Page::World;
    ui.visit = None;
    ui.inspect = false;
    ui.lens = Lens::Off;
    ui.comparison = None;
    ui.hide = false;
    if let Some((view, year, ..)) = TOUR.get(n) {
        ui.tour = Some(n);
        eye.relocate(*view);
        s.seek((year * YEAR) as i64 - s.dial.target as i64);
    } else {
        ui.tour = None;
        ui.toast("Free exploration   /   H for controls");
    }
}
fn change_rate(s: &mut Session, step: i32) {
    let next = (s.dial.rate as i32 + step).clamp(0, RATES.len() as i32 - 1);
    s.dial.select(next as usize);
}
fn compare(ui: &mut Interface, s: &mut Session) {
    let from = s.dial.target;
    let target = ui.comparison.take().unwrap_or_else(|| {
        ui.comparison = Some(from);
        if from < YEAR { 100 * YEAR } else { 0 }
    });
    s.seek(target as i64 - from as i64);
}

pub fn input(
    mut devices: Devices,
    mut window: Single<(&mut Window, &mut CursorOptions)>,
    time: Res<Time<Real>>,
    mut ui: ResMut<Interface>,
    mut eye: ResMut<Observer>,
    mut settings: ResMut<Settings>,
    archive: Res<Archive>,
    mut session: ResMut<Session>,
    mut book: ResMut<crate::field::ReturnPoint>,
    mut studio: ResMut<crate::photo::screen::Studio>,
    stream: Res<Stream>,
    track: Res<crate::sequence::Sequence>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
) {
    use Action as A;
    use KeyCode::*;
    let (window, cursor) = &mut *window;
    let dt = time.delta_secs().min(0.115);
    let previous = *settings;
    let previous_page = ui.page;
    let generation = session.generation;
    let key = &devices.keys;
    let mut actions = Vec::with_capacity(2);
    if !window.focused {
        eye.captured = false;
    }
    ui.pointer = if eye.captured {
        None
    } else {
        window.cursor_position()
    };
    if ui.ready {
        // Physics limits a single movement step. Notices count wall time even
        // on a slow software renderer or while the window is unfocused.
        let elapsed = time.delta_secs();
        ui.remaining = (ui.remaining - elapsed).max(0.);
        ui.opening = (ui.opening - elapsed).max(0.);
    } else if stream.completed > 0 && stream.pending == 0 {
        ui.ready = true;
    }
    if track.enabled() {
        if key.just_pressed(Escape)
            || (key.any_pressed([ControlLeft, ControlRight]) && key.just_pressed(KeyQ))
        {
            exit.write(AppExit::Success);
        }
        track.advance(&mut session, &mut eye);
        return;
    }
    if studio.reviewing {
        if key.any_just_pressed([Escape, F7, Enter])
            || devices.button.just_pressed(MouseButton::Left)
        {
            studio.reviewing = false;
        }
        if key.any_pressed([ControlLeft, ControlRight]) && key.just_pressed(KeyQ) {
            exit.write(AppExit::Success);
        }
        return;
    }
    if let Some(path) = devices.drops.read().find_map(|event| {
        if let bevy::window::FileDragAndDrop::DroppedFile { path_buf, .. } = event
            && path_buf
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("json"))
        {
            Some(path_buf.clone())
        } else {
            None
        }
    }) {
        match Archive::restore(&path) {
            Ok((t, p)) => {
                ui.close_field();
                session.replace(t);
                eye.pose = p;
                eye.velocity = Vec3::ZERO;
                eye.departed = true;
                eye.captured = false;
                ui.toast("Opened field point   /   F5 saves a copy");
            }
            Err(e) => ui.toast(format!("Cannot open file   /   {e}")),
        }
    }
    if devices.motion.delta.length_squared() > 0. || devices.button.just_pressed(MouseButton::Left)
    {
        ui.focus = None;
    }
    if !devices.button.pressed(MouseButton::Left) || !window.focused || ui.page != Page::World {
        ui.dragging = None;
    }
    if devices.button.just_pressed(MouseButton::Left) && !eye.captured {
        if let Some(action) = ui.hit() {
            if let A::Dial(n) = action {
                ui.dragging = Some(n);
            }
            actions.push(action);
        } else if ui.page == Page::World {
            actions.push(A::Grab);
        }
    }
    if let Some(last) = ui.dragging
        && let Some(A::Dial(n)) = ui.hit()
        && last != n
    {
        ui.dragging = Some(n);
        actions.push(A::Dial(n));
    }
    window_shortcuts(key, |a| actions.push(a));
    let editing = matches!(ui.page, Page::Seed | Page::Year);
    if editing {
        for event in devices.typing.read() {
            if !event.state.is_pressed() {
                continue;
            }
            match event.key_code {
                KeyR if ui.page == Page::Seed && !event.repeat => actions.push(A::Trial),
                KeyC if ui.page == Page::Seed && !event.repeat => actions.push(A::Scenario),
                Backspace => {
                    ui.seed_input.pop();
                }
                Enter | NumpadEnter => actions.push(A::Confirm),
                Escape => actions.push(A::Page(Page::World)),
                _ => {
                    if let Some(text) = &event.text {
                        for c in text.chars().filter(char::is_ascii_digit) {
                            if ui.seed_input.len() < 20 {
                                ui.seed_input.push(c);
                            }
                        }
                    }
                }
            }
        }
    } else {
        devices.typing.clear();
        if ui.page == Page::Field {
            let total = crate::field::VISITS.len();
            if key.just_pressed(ArrowDown) || key.just_pressed(Tab) {
                ui.selected = (ui.selected + 1) % total;
            }
            if key.just_pressed(ArrowUp) {
                ui.selected = (ui.selected + total - 1) % total;
            }
            if key.any_just_pressed([ArrowLeft, ArrowRight]) {
                ui.selected = (ui.selected + total / 2) % total;
            }
            if key.any_just_pressed([Enter, NumpadEnter]) {
                actions.push(A::Visit(ui.selected));
            }
            if key.just_pressed(Backspace) {
                actions.push(A::Return);
            }
            if key.any_just_pressed([F3, Escape]) {
                actions.push(A::Page(Page::World));
            }
        } else if ui.page != Page::World && key.any_just_pressed([ArrowLeft, ArrowRight, Tab]) {
            let back = key.just_pressed(ArrowLeft) || key.any_pressed([ShiftLeft, ShiftRight]);
            actions.push(ui.page_in_direction(back));
        } else if ui.page != Page::World && key.any_just_pressed([ArrowDown, ArrowUp]) {
            ui.focus_next(key.just_pressed(ArrowUp));
        } else if ui.page != Page::World && key.any_just_pressed([Enter, NumpadEnter]) {
            if let Some((_, a)) = ui.focused() {
                actions.push(a);
            }
        } else {
            shortcuts(key, |a| actions.push(a));
        }
    }
    let (mut walk, mut pan, boosted) = devices
        .pads
        .iter()
        .next()
        .filter(|_| window.focused)
        .map(|gamepad| pad::read(gamepad, dt, &mut ui, &mut actions))
        .unwrap_or_default();
    let fast = boosted || key.any_pressed([ShiftLeft, ShiftRight]);
    if ui.page == Page::World && devices.wheel.delta.y.abs() > 0.01 {
        actions.push(A::Speed(if devices.wheel.delta.y > 0. { 1 } else { -1 }));
    }

    let saved = actions.contains(&A::Save);
    for action in actions {
        if action == A::None {
            continue;
        }
        ui.opening = 0.;
        ui.remaining = 0.;
        if ui.visit.is_some()
            && matches!(
                action,
                A::Dial(_)
                    | A::Jump(_)
                    | A::Season(_)
                    | A::Pause
                    | A::Reset
                    | A::Confirm
                    | A::Load
                    | A::Compare
                    | A::Inspect
                    | A::Lens
                    | A::NextView
                    | A::View(_)
                    | A::ChangeRate(_)
            )
        {
            ui.visit = None;
        }
        if matches!(
            action,
            A::Dial(_)
                | A::ChangeRate(_)
                | A::Jump(_)
                | A::Season(_)
                | A::Reset
                | A::Pause
                | A::Load
                | A::Confirm
        ) {
            ui.comparison = None;
            ui.tour = None;
        }
        if matches!(
            action,
            A::Jump(_)
                | A::Season(_)
                | A::Dial(_)
                | A::Pause
                | A::Inspect
                | A::Lens
                | A::Fly
                | A::View(_)
                | A::NextView
                | A::Reset
                | A::Compare
                | A::Load
        ) {
            ui.page = Page::World;
            ui.hide = false;
        }
        match action {
            A::ToggleMenu => {
                if (ui.tour.is_some() || ui.visit.is_some()) && ui.page == Page::World {
                    ui.tour = None;
                    ui.visit = None;
                } else {
                    ui.page = if ui.page == Page::World {
                        Page::Explore
                    } else {
                        Page::World
                    };
                }
                ui.hide = false;
                eye.captured = false;
            }
            A::Page(page) => {
                ui.page = page;
                ui.scenario = session.snapshot.climate;
                ui.trial = session.snapshot.trial;
                ui.seed_input.clear();
                ui.hide = false;
            }
            A::Grab => {
                eye.captured = !eye.captured;
                ui.page = Page::World;
            }
            A::Fly => {
                eye.toggle(&session);
                ui.toast(if eye.pose.fly {
                    "Flight   /   Q down   E up"
                } else {
                    "Walking   /   Shift to move faster"
                });
            }
            A::Speed(d) => {
                settings.speed = (settings.speed * 1.26_f32.powi(d)).clamp(0.25, 6.);
                ui.toast(format!("Travel speed   {:.2}x", settings.speed));
            }
            A::View(_) | A::NextView => {
                let n = if let A::View(i) = action {
                    i
                } else {
                    (eye.view + 1) % VIEWS.len()
                };
                eye.relocate(n);
                ui.tour = None;
                ui.toast(VIEWS[n].0);
            }
            A::Pause => {
                if session.seeking && session.dial.paused {
                    let delta = session.shown as i64 - session.dial.target as i64;
                    session.seek(delta);
                } else {
                    session.dial.paused = !session.dial.paused;
                }
            }
            A::Dial(0) => {
                let delta = session.shown as i64 - session.dial.target as i64;
                session.seek(delta);
            }
            A::Dial(n) => session.dial.select(n - 1),
            A::ChangeRate(d) => {
                ui.page = Page::World;
                change_rate(&mut session, d);
            }
            A::Jump(y) => session.seek(i64::from(y) * YEAR as i64),
            A::Season(reverse) => {
                let t = session.dial.target;
                let goal = seasonal_visit(t, reverse);
                session.seek(goal as i64 - t as i64);
                if goal == LIMIT {
                    ui.toast("End of the timeline");
                } else if goal == 0 {
                    ui.toast("First afternoon");
                } else {
                    let air = session.snapshot.climate.weather(session.map.seed, goal);
                    ui.toast(format!(
                        "{} {}   /   Noon",
                        air.date,
                        district::MONTHS[air.month]
                    ));
                }
            }
            A::Compare => compare(&mut ui, &mut session),
            A::Reset => {
                let delta = -(session.dial.target as i64);
                session.seek(delta);
                eye.relocate(0);
                ui.toast("Returned to the first afternoon");
            }
            A::Guide => {
                if ui.tour.is_some() {
                    ui.tour = None;
                    ui.page = Page::World;
                } else {
                    guide(&mut ui, &mut session, &mut eye, 0);
                }
            }
            A::Next | A::Back | A::Visit(_) => {
                let next = if let A::Visit(id) = action {
                    Some(id)
                } else if ui.page == Page::World {
                    ui.visit.map(|n| {
                        if action == A::Next {
                            n + 1
                        } else {
                            n.saturating_sub(1)
                        }
                    })
                } else {
                    None
                };
                if let Some(id) = next {
                    if id >= crate::field::VISITS.len() {
                        ui.page = Page::Field;
                    } else {
                        match book.open(&mut session, &mut eye, id, &crate::field::location()) {
                            Ok(cached) => {
                                ui.close_field();
                                ui.can_return = book.available();
                                ui.selected = id;
                                ui.visit = Some(id);
                                if !cached && session.dial.target > 0 {
                                    ui.toast("Simulating visit   /   Space to stop");
                                }
                            }
                            Err(e) => ui.toast(format!("Cannot open visit   /   {e}")),
                        }
                    }
                } else if let Some(n) = ui.tour
                    && ui.page == Page::World
                {
                    let page = if action == A::Next {
                        n + 1
                    } else {
                        n.saturating_sub(1)
                    };
                    guide(&mut ui, &mut session, &mut eye, page);
                }
            }
            A::Return => {
                if book.restore(&mut session, &mut eye) {
                    ui.close_field();
                    ui.can_return = false;
                    ui.toast("Returned to your world   /   Paused");
                } else {
                    ui.page = Page::World;
                }
            }
            A::Trial => {
                ui.trial = (ui.trial + 1) % (district::TRIALS + 1);
            }
            A::Report(reverse) => {
                let count = crate::meter::PAGES;
                ui.meter = (ui.meter + if reverse { count - 1 } else { 1 }) % count;
                ui.inspect = true;
                ui.tour = None;
                ui.visit = None;
                ui.page = Page::World;
                ui.hide = false;
            }
            A::Pin => {
                if ui.pin.take().is_none() {
                    ui.pin = Some(crate::inspect::probe(&eye, &session));
                    ui.toast("Site pinned   /   X changes the report");
                } else {
                    ui.toast("Following the camera");
                }
                ui.inspect = true;
                ui.page = Page::World;
                ui.tour = None;
                ui.visit = None;
                ui.hide = false;
            }
            A::Inspect => {
                ui.inspect = !ui.inspect;
                ui.tour = None;
            }
            A::Lens => {
                ui.lens = ui.lens.next();
                ui.tour = None;
            }
            A::Hide => {
                ui.hide = !ui.hide;
                ui.page = Page::World;
            }
            A::Save => match archive.save(settings.slot, eye.pose, session.snapshot_for_save()) {
                Ok(()) => ui.toast(format!(
                    "Saved point {}   /   Year {}",
                    settings.slot,
                    session.shown / YEAR
                )),
                Err(e) => ui.toast(format!("Could not save   /   {e}")),
            },
            A::Slot => {
                settings.slot = settings.slot % 3 + 1;
                ui.toast(format!("Selected save point {}", settings.slot));
            }
            A::Load => match archive.load(settings.slot) {
                Ok((timeline, pose)) => {
                    session.replace(timeline);
                    eye.pose = pose;
                    eye.velocity = Vec3::ZERO;
                    eye.departed = true;
                    ui.toast(format!("Restored point {}", settings.slot));
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    ui.toast(format!("Point {} is empty", settings.slot))
                }
                Err(e) => ui.toast(format!("Could not load   /   {e}")),
            },
            A::Confirm if ui.page == Page::Year => {
                if let Some(year) = ui.seed_input.parse::<u64>().ok().filter(|y| *y <= MAX_YEAR) {
                    let delta = (year * YEAR) as i64 - session.dial.target as i64;
                    session.seek(delta);
                    ui.page = Page::World;
                    ui.toast(format!("Anniversary   /   Year {year}"));
                } else {
                    ui.toast(format!("Enter a year between 0 and {MAX_YEAR}"));
                }
            }
            A::Confirm => {
                if let Ok(seed) = ui.seed_input.parse::<u64>() {
                    session.replace(
                        Timeline::trial(seed, ui.scenario, ui.trial).expect("bounded trial"),
                    );
                    eye.relocate(0);
                    ui.page = Page::World;
                    let climate = ui.scenario.label();
                    ui.toast(format!("{climate}   /   Seed {seed}"));
                } else {
                    ui.toast("Enter a whole number from 0 to 18446744073709551615");
                }
            }
            A::Scenario => {
                use district::Climate::*;
                ui.scenario = match ui.scenario {
                    Bellwater => Portland,
                    Portland => Warm,
                    Warm => HighWater,
                    HighWater => Historical,
                    Historical => Sheltered,
                    Sheltered => Exposed,
                    Exposed => Gauge,
                    Gauge => Hourly,
                    Hourly => Bellwater,
                };
            }
            A::Sound => {
                settings.sound = !settings.sound;
                ui.toast(if settings.sound {
                    "Environmental sound on"
                } else {
                    "Environmental sound off"
                });
            }
            A::Graphics => {
                settings.quality = settings.quality.next();
                ui.toast(format!("Graphics   /   {}", settings.quality.name()));
            }
            A::Fullscreen => settings.fullscreen = !settings.fullscreen,
            A::LargeText => settings.large_text = !settings.large_text,
            A::Invert => settings.invert_y = !settings.invert_y,
            A::Motion => settings.motion = !settings.motion,
            A::Sensitivity => {
                settings.sensitivity = if settings.sensitivity < 1.99 {
                    settings.sensitivity + 0.25
                } else {
                    0.5
                }
            }
            A::Photograph => {
                ui.toast(studio.toggle(&archive, &session, &eye, window.physical_size()));
            }
            A::Review => studio.view(&mut ui),
            A::Capture => {
                let ts = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_millis();
                let dir = archive.0.join("captures");
                crate::diagnostics::capture(
                    &mut commands,
                    dir.join(format!("bellwater-{ts}.png")),
                    false,
                    devices.captures.screenshot(),
                );
            }
            A::Quit => {
                exit.write(AppExit::Success);
            }
            A::None => {}
        }
    }
    if generation != session.generation {
        ui.pin = None;
        ui.meter = 0;
    }
    if previous_page != ui.page {
        ui.focus = None;
    }
    if ui.page == Page::Time
        && (previous_page != Page::Time || previous.slot != settings.slot || saved)
    {
        ui.save_info = archive.describe(settings.slot);
    }
    if ui.page != Page::World || !window.focused {
        eye.captured = false;
    }
    let grab = if eye.captured {
        CursorGrabMode::Locked
    } else {
        CursorGrabMode::None
    };
    if cursor.grab_mode != grab {
        cursor.grab_mode = grab;
        cursor.visible = !eye.captured;
    }
    if previous != *settings
        && let Err(error) = archive.store_settings(&settings)
    {
        ui.toast(format!("Settings could not be saved   /   {error}"));
    }
    if previous.fullscreen != settings.fullscreen {
        window.mode = window_mode(settings.fullscreen);
    }
    let active = ui.page == Page::World;
    if active {
        let axis = |a, b| f32::from(key.pressed(a)) - f32::from(key.pressed(b));
        walk += vec3(axis(KeyD, KeyA), axis(KeyE, KeyQ), axis(KeyS, KeyW));
        pan += Vec2::new(axis(ArrowRight, ArrowLeft), axis(ArrowDown, ArrowUp)) * dt * 1.56;
        if eye.captured || devices.button.pressed(MouseButton::Right) {
            pan += devices.motion.delta * 0.0021;
        }
        if settings.invert_y {
            pan.y *= -1.;
        }
        eye.advance(
            &session,
            pan * settings.sensitivity,
            walk,
            settings.speed * if fast { 3.1 } else { 1. },
            dt,
            settings.motion,
        );
        if walk.length_squared() > 0. || pan.length_squared() > 0. {
            ui.moved = true;
        }
    } else {
        eye.velocity = Vec3::ZERO;
    }
    let elapsed = if ui.ready && active {
        time.delta_secs_f64().min(2.)
    } else {
        0.
    };
    session.update(elapsed);
    if session.shown == LIMIT && !session.seeking {
        session.dial.paused = true;
    }
}

/// Noon on the 18th of July, October, January or April. Preserve the camera
/// and use absolute stops so reversing never accumulates clock drift.
fn seasonal_visit(t: u64, reverse: bool) -> u64 {
    let first = 55 * district::DAY - (4 * 3600 + 24 * 60);
    let step = YEAR / 4;
    if reverse {
        if t <= first {
            0
        } else {
            first + ((t - 1 - first) / step) * step
        }
    } else if t < first {
        first
    } else {
        (first + ((t - first) / step + 1) * step).min(LIMIT)
    }
}

pub fn window_mode(fullscreen: bool) -> WindowMode {
    if fullscreen {
        WindowMode::BorderlessFullscreen(MonitorSelection::Current)
    } else {
        WindowMode::Windowed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn seasonal_stops_are_strict_reversible_and_clamped() {
        let mut t = 0;
        for i in 0..4000 {
            let next = seasonal_visit(t, false);
            let w = district::weather(1979, next);
            assert_eq!((w.month, w.date, w.hour), ((6 + 3 * i) % 12, 18, 12.));
            assert!(next > t);
            assert_eq!(seasonal_visit(next, true), t);
            assert_eq!(seasonal_visit(next - 1, false), next);
            t = next;
        }
        assert_eq!(seasonal_visit(t, false), LIMIT);
        assert_eq!(seasonal_visit(LIMIT, true), t);
        assert_eq!(seasonal_visit(LIMIT, false), LIMIT);
        assert_eq!(seasonal_visit(0, true), 0);
    }
    #[test]
    fn compare_round_trip_and_rate_limits() {
        let mut ui = Interface::default();
        let mut s = Session::new(Timeline::new(4));
        s.seek((35 * YEAR + 700) as i64);
        compare(&mut ui, &mut s);
        assert_eq!(s.dial.target, 0);
        compare(&mut ui, &mut s);
        assert_eq!(s.dial.target, 35 * YEAR + 700);
        change_rate(&mut s, -1);
        assert_eq!(s.dial.rate, 0);
    }
    #[test]
    fn directional_navigation_can_reach_and_wrap_buttons() {
        let mut ui = Interface {
            page: Page::Options,
            hits: vec![
                (Rect::default(), Action::Page(Page::Explore)),
                (Rect::default(), Action::Motion),
                (Rect::default(), Action::Quit),
            ],
            ..default()
        };
        ui.focus_next(false);
        assert_eq!(ui.focused().map(|(_, a)| a), Some(Action::Motion));
        ui.focus_next(false);
        assert_eq!(ui.focused().map(|(_, a)| a), Some(Action::Quit));
        ui.focus_next(false);
        assert_eq!(
            ui.focused().map(|(_, a)| a),
            Some(Action::Page(Page::Explore))
        );
        assert_eq!(ui.page_in_direction(false), Action::Page(Page::Explore));
        assert_eq!(ui.page_in_direction(true), Action::Page(Page::Time));
    }
    #[test]
    fn window_commands_leave_numeric_input_alone() {
        let mut keys = ButtonInput::default();
        for code in [KeyCode::Digit2, KeyCode::F11, KeyCode::F12] {
            keys.press(code);
        }
        let mut actions = vec![];
        window_shortcuts(&keys, |a| actions.push(a));
        assert_eq!(actions, vec![Action::Fullscreen, Action::Capture]);
        keys.clear();
        keys.press(KeyCode::ControlLeft);
        keys.press(KeyCode::KeyQ);
        actions.clear();
        window_shortcuts(&keys, |a| actions.push(a));
        assert_eq!(actions, vec![Action::Quit]);
    }
    #[test]
    fn keyboard_and_buttons_share_actions() {
        let mut keys = ButtonInput::default();
        keys.press(KeyCode::ShiftLeft);
        keys.press(KeyCode::KeyJ);
        let mut actions = vec![];
        shortcuts(&keys, |a| actions.push(a));
        assert_eq!(actions, vec![Action::Jump(-100)]);
        let ui = Interface {
            pointer: Some(Vec2::splat(5.)),
            hits: vec![(Rect::new(0., 0., 10., 10.), Action::Pause)],
            ..default()
        };
        assert_eq!(ui.hit(), Some(Action::Pause));
    }
}
