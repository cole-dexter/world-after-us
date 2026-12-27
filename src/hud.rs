//! A two-face typesetting system shared by the field guide, time controls
//! and instrument panel. Hot regions are derived from the rendered layout.
use crate::{
    archive::Settings,
    camera::{Observer, VIEWS},
    clock::{RATES, Session},
    controls::{Action as A, Interface, Lens, Page, TOUR},
    inspect,
    world::Stream,
};
use bevy::{prelude::*, text::FontSize, ui::ColorStop};
use district::{LIMIT, MAX_YEAR, MONTHS, YEAR};

const PAPER: Color = Color::srgb_u8(252, 248, 226);
const AMBER: Color = Color::srgb_u8(255, 199, 117);
const MINT: Color = Color::srgb_u8(161, 223, 200);
const PALE: Color = Color::srgb_u8(203, 216, 204);
const INK: Color = Color::srgb_u8(15, 31, 32);
const DEEP: Color = Color::srgb_u8(8, 20, 23);

#[derive(Resource)]
pub struct Typeface {
    serif: Handle<Font>,
    body: Handle<Font>,
}
pub fn init(mut commands: Commands, mut fonts: ResMut<Assets<Font>>) {
    commands.insert_resource(Typeface {
        serif: fonts.add(Font::from_bytes(
            include_bytes!("../assets/fonts/Newsreader.ttf").to_vec(),
        )),
        body: fonts.add(Font::from_bytes(
            include_bytes!("../assets/fonts/Atkinson.ttf").to_vec(),
        )),
    });
}

#[derive(Clone, Copy, PartialEq)]
enum Face {
    Book,
    Body,
    Mono,
}
use Face::*;
#[derive(PartialEq)]
enum Draw {
    Fill(f32),
    Wash(f32),
    Label(Face, f32, Justify, String),
}
#[derive(PartialEq)]
struct Item {
    rect: Rect,
    color: Color,
    draw: Draw,
}
struct Sheet {
    w: f32,
    h: f32,
    scale: f32,
    label_scale: f32,
    pointer: Option<Vec2>,
    hot: Vec<(Rect, A)>,
    items: Vec<Item>,
}
impl Sheet {
    fn new(width: f32, height: f32, large: bool, cursor: Option<Vec2>) -> Self {
        let base = (height / 840.).clamp(1., 1.86) * if large { 1.23 } else { 1. };
        let scale = base.min(width / 790.).min(height / 480.).max(0.53);
        // Once the sheet fills a small window, grow the labels within their
        // rows. Keep pointer targets in the same place on the minimum layout.
        let label_scale = if large {
            (base / scale).clamp(1., 1.125)
        } else {
            1.
        };
        Self {
            w: width / scale,
            h: height / scale,
            scale,
            label_scale,
            pointer: cursor,
            hot: Vec::new(),
            items: Vec::with_capacity(72),
        }
    }
    fn rect(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::new(
            x * self.scale,
            y * self.scale,
            (x + w) * self.scale,
            (y + h) * self.scale,
        )
    }
    fn hit(&mut self, x: f32, y: f32, w: f32, h: f32, a: A) -> bool {
        let r = self.rect(x, y, w, h);
        self.hot.push((r, a));
        self.pointer.is_some_and(|p| r.contains(p))
    }
    fn fill(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, c: Color) {
        self.items.push(Item {
            rect: self.rect(x, y, w, h),
            color: c,
            draw: Draw::Fill(r * self.scale),
        });
    }
    fn wash(&mut self, y: f32, height: f32, angle: f32, alpha: f32) {
        self.items.push(Item {
            rect: self.rect(0., y, self.w, height),
            color: DEEP.with_alpha(alpha),
            draw: Draw::Wash(angle),
        });
    }
    fn label(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        face: Face,
        size: f32,
        c: Color,
        side: Justify,
        text: impl Into<String>,
    ) {
        let display_size = if size <= 18. {
            size * self.label_scale
        } else {
            size
        };
        self.items.push(Item {
            rect: self.rect(x, y - (display_size - size) * 0.5, w, 0.),
            color: c,
            draw: Draw::Label(face, display_size * self.scale, side, text.into()),
        });
    }
    fn left(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        face: Face,
        size: f32,
        c: Color,
        text: impl Into<String>,
    ) {
        self.label(x, y, w, face, size, c, Justify::Left, text);
    }
    fn center(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        face: Face,
        size: f32,
        c: Color,
        text: impl Into<String>,
    ) {
        self.label(x - w * 0.5, y, w, face, size, c, Justify::Center, text);
    }
    fn right(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        face: Face,
        size: f32,
        c: Color,
        text: impl Into<String>,
    ) {
        self.label(x - w, y, w, face, size, c, Justify::Right, text);
    }
    fn chip(&mut self, x: f32, y: f32, w: f32, name: &str, a: A, active: bool) {
        let over = self.hit(x, y, w, 32., a);
        self.fill(
            x,
            y,
            w,
            32.,
            4.,
            if over {
                MINT.with_alpha(0.28)
            } else if active {
                MINT.with_alpha(0.17)
            } else {
                PAPER.with_alpha(0.052)
            },
        );
        self.center(
            x + w * 0.5,
            y + 6.,
            w - 4.,
            Body,
            16.,
            if over || active { MINT } else { PAPER },
            name,
        );
    }
    fn row(&mut self, x: f32, y: f32, w: f32, name: &str, value: &str, action: A) {
        let hot = self.hit(x, y, w, 31., action);
        if hot {
            self.fill(x - 4., y, w + 8., 31., 3., MINT.with_alpha(0.15));
        }
        self.left(x + 3., y + 5., w * 0.67, Body, 16., PAPER, name);
        self.right(
            x + w - 3.,
            y + 6.,
            w * 0.48,
            Mono,
            13.,
            if hot { AMBER } else { MINT },
            value,
        );
        self.fill(x, y + 30., w, 1., 0., PAPER.with_alpha(0.12));
    }
    fn dial(&mut self, x: f32, y: f32, w: f32, s: &Session) {
        let stopped = s.dial.paused;
        let left = x + 12.;
        let dx = (w - 24.) / 7.;
        self.fill(left, y + 16., w - 24., 1., 0., PAPER.with_alpha(0.57));
        for i in 0..=7 {
            let px = left + i as f32 * dx;
            let active = if stopped {
                i == 0
            } else {
                i == s.dial.rate + 1
            };
            let action = A::Dial(i);
            let hovered = self.hit(px - dx * 0.48, y, dx * 0.96, 36., action);
            if hovered {
                let label = if i == 0 { "Pause" } else { RATES[i - 1].0 };
                let center = px.min(self.w - 82.);
                self.fill(center - 65., y - 72., 130., 32., 5., INK.with_alpha(0.95));
                self.center(center, y - 66., 130., Body, 15., AMBER, label);
            }
            if active || hovered {
                self.fill(
                    px - 7.,
                    y + 9.5,
                    14.,
                    14.,
                    9.,
                    if active { AMBER } else { PAPER },
                );
                self.fill(px - 3.5, y + 13., 7., 7., 5., DEEP);
            } else {
                self.fill(px - 1., y + 11., 2., 11., 1., PAPER);
            }
        }
    }
    fn scene(&mut self, ui: &Interface, eye: &Observer, s: &Session, stream: &Stream) {
        let (w, h) = (self.w, self.h);
        let wide = w > 1000.;
        let pad = if wide { 34. } else { 23. };
        let base = h - 82.;
        let climate = s.snapshot.climate.weather(s.map.seed, s.shown);
        let year = s.shown / YEAR;
        let at_end = s.shown == LIMIT && !s.seeking;
        let season = if climate.rain_mm_h > 0. {
            if climate.solid_fraction > 0.75 {
                "Snow"
            } else if climate.solid_fraction < 0.25 {
                "Rain"
            } else {
                "Mix"
            }
        } else if climate.cloud > 0.61 {
            "Overcast"
        } else if climate.sun_height < 0. {
            "Night"
        } else if climate.cloud > 0.27 {
            "Clouds"
        } else {
            "Clear"
        };
        let minutes = (climate.hour * 60.).round() as u32 % 1440;
        self.wash(0., 111., LinearGradient::TO_BOTTOM, 0.51);
        self.wash(h - 146., 146., LinearGradient::TO_TOP, 0.82);
        self.fill(pad, 27., 15., 15., 8., AMBER);
        self.fill(pad, 35., 15., 1., 0., INK);
        self.fill(pad - 4., 39., 23., 1., 0., AMBER);
        self.left(
            pad + 29.,
            24.,
            435.,
            Mono,
            13.,
            PAPER,
            format!(
                "BELLWATER   /   {}",
                if eye.departed {
                    if eye.pose.fly {
                        "IN FLIGHT".to_string()
                    } else {
                        "ON FOOT".to_string()
                    }
                } else {
                    VIEWS[eye.view].0.to_uppercase()
                }
            ),
        );
        let over = self.hit(w - pad - 99., 15., 106., 37., A::ToggleMenu);
        self.fill(
            w - pad - 99.,
            15.,
            106.,
            37.,
            4.,
            if over {
                INK.with_alpha(0.78)
            } else {
                DEEP.with_alpha(0.57)
            },
        );
        self.left(w - pad - 84., 23., 57., Body, 16., PAPER, "Menu");
        self.right(w - pad - 10., 24., 35., Mono, 14., MINT, "H");
        if let Some(n) = ui.photo_percent
            && ui.remaining <= 0.
        {
            let left = w - pad - 307.;
            let selected = self.hit(left, 15., 198., 37., A::Photograph);
            self.fill(
                left,
                15.,
                198.,
                37.,
                4.,
                if selected { INK } else { DEEP.with_alpha(0.69) },
            );
            self.fill(left, 50., 198. * n as f32 * 0.01, 2., 1., AMBER);
            self.center(
                left + 99.,
                24.,
                190.,
                Mono,
                13.,
                PAPER,
                format!("PHOTO  {n:>3}%   F8 STOP"),
            );
        }
        if ui.opening > 0. && !ui.moved && ui.tour.is_none() && ui.visit.is_none() && !ui.inspect {
            self.left(pad, 53., 448., Book, 32., PAPER, "The World After Us");
        }
        self.left(
            pad,
            base - 7.,
            254.,
            Book,
            35.,
            PAPER,
            format!("Year {year}"),
        );
        self.left(
            pad,
            base + 34.,
            320.,
            Body,
            16.,
            PAPER,
            format!(
                "{} {}   /   {:02}:{:02}   /   {:.0}°C   {}",
                climate.date,
                MONTHS[climate.month],
                minutes / 60,
                minutes % 60,
                climate.temp_c,
                season
            ),
        );
        let dial_width = if wide { 280. } else { 216. };
        let x = w - pad - dial_width;
        let speed = if s.seeking {
            format!("To year {}", s.dial.target / YEAR)
        } else if s.dial.paused {
            "Paused".into()
        } else {
            RATES[s.dial.rate].0.into()
        };
        let hover = self.hit(x, base - 4., dial_width, 31., A::Page(Page::Time));
        self.left(
            x + 4.,
            base,
            dial_width,
            Body,
            17.,
            if hover { MINT } else { PAPER },
            speed,
        );
        self.right(w - pad - 2., base + 3., 108., Mono, 13., PALE, "-  TIME  +");
        self.dial(x, base + 28., dial_width, s);
        if let Some(n) = ui.photo_percent
            && ui.remaining <= 0.
        {
            let left = w - pad - 307.;
            let selected = self.hit(left, 15., 198., 37., A::Photograph);
            self.fill(
                left,
                15.,
                198.,
                37.,
                4.,
                if selected { INK } else { DEEP.with_alpha(0.69) },
            );
            self.fill(left, 50., 198. * n as f32 * 0.01, 2., 1., AMBER);
            self.center(
                left + 99.,
                24.,
                190.,
                Mono,
                13.,
                PAPER,
                format!("PHOTO  {n:>3}%   F8 STOP"),
            );
        }
        if ui.opening > 0. && !ui.moved && ui.tour.is_none() && ui.visit.is_none() && !ui.inspect {
            self.center(
                w * 0.5,
                base + 5.,
                w - 2. * dial_width - 44.,
                Body,
                16.,
                PAPER,
                if wide {
                    "WASD   Move      /      Click   Look      /      F   Fly"
                } else {
                    "WASD   Move    /    F   Fly"
                },
            );
            let over = self.hit(w * 0.5 - 115., base + 27., 230., 35., A::Guide);
            self.center(
                w * 0.5,
                base + 34.,
                250.,
                Mono,
                13.,
                if over { PAPER } else { AMBER },
                "G   GUIDED WALK",
            );
        } else if ui.tour.is_none() && ui.visit.is_none() && !ui.inspect && (wide || at_end) {
            let over = self.hit(w * 0.5 - 166., base + 14., 332., 47., A::Page(Page::Time));
            self.center(
                w * 0.5,
                base + 31.,
                370.,
                Mono,
                13.,
                if over { AMBER } else { PALE },
                if eye.captured {
                    "TAB   RELEASE MOUSE"
                } else if at_end && wide {
                    "SHIFT J   -100 YR    /    K   GO TO YEAR"
                } else if at_end {
                    "SHIFT J   -100 YR"
                } else if s.dial.paused {
                    "SPACE   PLAY     /    J   +100 YR"
                } else {
                    "SPACE   PAUSE    /    J   +100 YR"
                },
            );
        }
        if ui.inspect {
            let target = ui.pin.unwrap_or_else(|| inspect::probe(eye, s));
            if ui.meter == 0 {
                let panel = inspect::read(target, s);
                self.inspector(panel, ui.pin.is_some());
            } else {
                let panel = crate::meter::read(s, target, ui.meter);
                self.instrument(panel, ui.pin.is_some());
            }
        }
        if ui.lens != Lens::Off {
            self.fill(pad - 7., 65., 222., 72., 5., DEEP.with_alpha(0.86));
            self.left(
                pad + 5.,
                74.,
                208.,
                Mono,
                13.,
                PAPER,
                format!("O   {}", ui.lens.label().to_uppercase()),
            );
            for i in 0..8 {
                let color = if i < 4 {
                    Color::srgb(
                        0.13 + i as f32 * 0.046,
                        0.22 + i as f32 * 0.13,
                        0.35 + i as f32 * 0.08,
                    )
                } else {
                    Color::srgb(
                        0.31 + (i - 4) as f32 * 0.225,
                        0.735,
                        0.67 - (i - 4) as f32 * 0.13,
                    )
                };
                self.fill(pad + 5. + i as f32 * 25., 98., 24., 5., 0., color);
            }
            self.left(pad + 5., 108., 71., Mono, 12., PALE, "LOW");
            self.right(pad + 205., 108., 71., Mono, 12., AMBER, "HIGH");
        }
        if let Some(n) = ui.visit.or(ui.tour) {
            let (title, copy, total, series) = if ui.visit.is_some() {
                let visit = crate::field::VISITS[n];
                (visit.name, visit.copy, crate::field::VISITS.len(), "FIELD")
            } else {
                (TOUR[n].2, TOUR[n].3, TOUR.len(), "WALK")
            };
            let y = h - 239.;
            self.fill(pad - 8., y, 438., 135., 5., DEEP.with_alpha(0.9));
            self.left(
                pad + 10.,
                y + 11.,
                175.,
                Mono,
                12.,
                AMBER,
                format!("{series}   {:02} / {total:02}", n + 1),
            );
            self.right(
                pad + 411.,
                y + 11.,
                208.,
                Mono,
                12.,
                PALE,
                if n + 1 == total && ui.visit.is_some() {
                    "ENTER   INDEX"
                } else if n + 1 == total {
                    "ENTER   FINISH"
                } else {
                    "ENTER   NEXT"
                },
            );
            self.left(pad + 10., y + 34., 399., Book, 27., PAPER, title);
            self.left(pad + 10., y + 69., 398., Body, 15., PALE, copy);
            self.hit(pad - 8., y, 438., 135., A::Next);
        }
        if s.seeking || (stream.pending > 0 && stream.completed > 0 && s.dial.paused) {
            self.fill(0., h - 3., w, 3., 0., DEEP);
            let ratio = if s.seeking {
                (s.shown as f32 / s.dial.target.max(1) as f32).clamp(0., 1.)
            } else {
                1. - stream.pending as f32 / (stream.active.max(1) as f32 * 2.)
            };
            self.fill(0., h - 3., w * ratio, 3., 0., AMBER);
        }
    }

    fn instrument(&mut self, p: crate::meter::Panel, pinned: bool) {
        let x = self.w - 338.;
        let y = if self.h < 552. { 58. } else { 78. };
        if !pinned {
            for (width, height) in [(2., 12.), (12., 2.)] {
                self.fill(
                    (self.w - width) * 0.5,
                    (self.h - height) * 0.5,
                    width,
                    height,
                    1.,
                    PAPER,
                );
            }
        }
        self.hit(x, y, 315., 314., A::None);
        self.fill(x, y, 315., 314., 6., DEEP.with_alpha(0.935));
        self.fill(x, y, 2., 314., 0., if pinned { AMBER } else { MINT });
        self.left(x + 17., y + 14., 228., Mono, 12., MINT, p.coordinate);
        if pinned {
            self.right(x + 298., y + 14., 78., Mono, 12., AMBER, "PINNED");
        }
        self.left(x + 17., y + 35., 278., Book, 26., PAPER, p.title);
        for (i, (label, value)) in p.rows.into_iter().enumerate() {
            let top = y + 74. + i as f32 * 22.;
            self.left(x + 17., top, 132., Body, 14., PALE, label);
            self.right(x + 297., top + 1., 166., Mono, 13., PAPER, value);
        }
        self.fill(x + 17., y + 211., 279., 1., 0., PAPER.with_alpha(0.22));
        self.left(x + 17., y + 220., 281., Body, 14., PALE, p.note);
        self.meter_keys(x + 17., y + 286., pinned);
    }
    fn meter_keys(&mut self, x: f32, y: f32, pinned: bool) {
        for (i, (name, action)) in [
            ("X  NEXT", A::Report(false)),
            (if pinned { "Z  UNPIN" } else { "Z  PIN" }, A::Pin),
            ("I  CLOSE", A::Inspect),
        ]
        .into_iter()
        .enumerate()
        {
            let x = x + 90. * i as f32;
            let over = self.hit(x - 3., y - 5., 83., 25., action);
            self.left(x, y, 85., Mono, 12., if over { PAPER } else { AMBER }, name);
        }
    }
    fn inspector(&mut self, p: inspect::Readout, pinned: bool) {
        let h = self.h;
        let x = self.w - 318.;
        let y = if h < 552. { 58. } else { 78. };
        for (width, height) in [(2., 12.), (12., 2.)] {
            self.fill(
                self.w * 0.5 - width * 0.5,
                h * 0.5 - height * 0.5,
                width,
                height,
                1.,
                PAPER,
            );
        }
        self.hit(x, y, 294., 310., A::None);
        self.fill(x, y, 294., 310., 5., DEEP.with_alpha(0.89));
        self.fill(x, y, 2., 310., 0., MINT);
        self.left(x + 18., y + 14., 266., Mono, 12., MINT, p.coordinate);
        self.left(x + 18., y + 36., 251., Book, 26., PAPER, p.title);
        for (i, (name, v)) in p.rows.into_iter().enumerate() {
            let row = y + 75. + 24. * i as f32;
            self.left(x + 18., row, 117., Body, 15., PALE, name);
            self.fill(x + 130., row + 8., 92., 3., 0., PAPER.with_alpha(0.19));
            self.fill(
                x + 130.,
                row + 8.,
                92. * v,
                3.,
                0.,
                if v > 0.76 { AMBER } else { MINT },
            );
            self.right(
                x + 275.,
                row + 1.,
                46.,
                Mono,
                13.,
                PAPER,
                format!("{:.0}%", v * 100.),
            );
        }
        self.left(x + 18., y + 203., 262., Mono, 13., AMBER, p.detail);
        self.left(x + 18., y + 230., 254., Body, 15., PAPER, p.reason);
        self.meter_keys(x + 18., y + 286., pinned);
    }
    fn field_book(&mut self, x: f32, y: f32, ui: &Interface) {
        self.left(
            x + 30.,
            y + 20.,
            385.,
            Book,
            34.,
            PAPER,
            "Bellwater field trip",
        );
        self.right(
            x + 700.,
            y + 29.,
            267.,
            Mono,
            12.,
            AMBER,
            "16 VISITS     /     SEED 1979",
        );
        self.left(
            x + 31.,
            y + 65.,
            664.,
            Body,
            16.,
            PALE,
            "Arrow keys to choose. Enter opens a visit. Esc closes the field notes.",
        );
        for (id, v) in crate::field::VISITS.iter().enumerate() {
            let l = x + 26. + (id / 8) as f32 * 345.;
            let top = y + 103. + (id % 8) as f32 * 34.;
            let pointed = self.hit(l, top, 333., 32., A::Visit(id));
            let selected = id == ui.selected;
            if pointed || selected {
                self.fill(
                    l,
                    top,
                    333.,
                    32.,
                    4.,
                    if pointed {
                        AMBER.with_alpha(0.15)
                    } else {
                        MINT.with_alpha(0.14)
                    },
                );
                self.fill(l, top + 3., 2., 26., 1., if pointed { AMBER } else { MINT });
            }
            self.left(
                l + 9.,
                top + 8.,
                22.,
                Mono,
                12.,
                if pointed || selected { AMBER } else { MINT },
                format!("{:02}", id + 1),
            );
            self.left(l + 39., top + 6., 176., Body, 16., PAPER, v.name);
            self.right(l + 324., top + 8., 112., Mono, 12., PALE, v.label);
        }
        self.fill(x + 28., y + 384., 674., 1., 0., PAPER.with_alpha(0.25));
        if ui.can_return {
            self.chip(
                x + 28.,
                y + 401.,
                292.,
                "Backspace   Return to my world",
                A::Return,
                true,
            );
        } else {
            self.left(
                x + 30.,
                y + 406.,
                459.,
                Body,
                15.,
                PALE,
                "Your current world stays here until you return or quit.",
            );
        }
        self.chip(
            x + 574.,
            y + 401.,
            128.,
            "Esc   Close",
            A::Page(Page::World),
            false,
        );
    }

    fn menu(&mut self, ui: &Interface, s: &Session, settings: &Settings, eye: &Observer) {
        let x = (self.w * 0.5 - 365.).max(8.);
        let y = (self.h * 0.5 - 228.).max(8.);
        self.fill(0., 0., self.w, self.h, 0., DEEP.with_alpha(0.55));
        self.fill(x, y, 730., 457., 7., INK.with_alpha(0.976));
        self.fill(x + 1., y, 728., 2., 0., MINT.with_alpha(0.56));
        if ui.page == Page::Field {
            self.field_book(x, y, ui);
            return;
        }
        self.left(
            x + 27.,
            y + 22.,
            400.,
            Book,
            32.,
            PAPER,
            "The World After Us",
        );
        self.right(
            x + 703.,
            y + 25.,
            317.,
            Mono,
            13.,
            PALE,
            format!(
                "{}   /   SEED {}",
                s.snapshot.climate.label().to_uppercase(),
                s.map.seed
            ),
        );
        self.right(
            x + 703.,
            y + 45.,
            317.,
            Mono,
            12.,
            PALE,
            format!(
                "TIDE  {:+.2} m   /   STREET DATUM",
                s.snapshot.climate.sea_level_m(s.shown)
            ),
        );
        let top = y + 69.;
        for (i, (page, label)) in [
            (Page::Explore, "Explore"),
            (Page::Time, "Time & saves"),
            (Page::Options, "Settings"),
        ]
        .iter()
        .enumerate()
        {
            self.chip(
                x + 28. + i as f32 * 148.,
                top,
                142.,
                label,
                A::Page(*page),
                *page == ui.page,
            );
        }
        self.left(x + 480., top + 8., 85., Mono, 12., PALE, "Tab   Next");
        self.chip(
            x + 574.,
            top,
            128.,
            "Esc   Return",
            A::Page(Page::World),
            false,
        );
        let a = x + 30.;
        let b = x + 388.;
        let w = 311.;
        let y = y + 124.;
        let title = |d: &mut Sheet, x, text: &str| d.left(x, y, w, Mono, 13., AMBER, text);
        let flag = |b| if b { "On" } else { "Off" };
        match ui.page {
            Page::Explore => {
                title(self, a, "MOVEMENT");
                title(self, b, "VIEWPOINTS");
                for (j, row) in [
                    "WASD   Move     /     Shift   Faster",
                    "Click   Look   /   Tab   Release mouse",
                    "Arrows   Look   /   Q & E   Height",
                    "Wheel or , .   Travel speed",
                ]
                .iter()
                .enumerate()
                {
                    self.left(a, y + 28. + j as f32 * 25., w, Body, 16., PALE, *row);
                }
                self.row(
                    a,
                    y + 132.,
                    w,
                    if eye.pose.fly {
                        "Return to ground"
                    } else {
                        "Fly"
                    },
                    "F",
                    A::Fly,
                );
                self.row(a, y + 164., w, "Inspect a surface", "I", A::Inspect);
                self.row(
                    a,
                    y + 196.,
                    w,
                    "Map layer",
                    &format!("O   {}", ui.lens.label()),
                    A::Lens,
                );
                self.row(a, y + 228., 149., "Guided walk", "G", A::Guide);
                for (i, (name, _, _)) in VIEWS.iter().enumerate() {
                    self.row(
                        b,
                        y + 22. + 32. * i as f32,
                        w,
                        name,
                        &format!("{:02}", i + 1),
                        A::View(i),
                    );
                }
                self.row(
                    a + 162.,
                    y + 228.,
                    w - 162.,
                    "Field trip",
                    "F3",
                    A::Page(Page::Field),
                );
            }
            Page::Time => {
                title(self, a, "FLOW OF TIME");
                title(self, b, "RETURN POINTS");
                self.row(
                    a,
                    y + 22.,
                    w,
                    if s.dial.paused { "Resume" } else { "Pause" },
                    "Space",
                    A::Pause,
                );
                self.row(a, y + 54., w, "Slower", "-", A::ChangeRate(-1));
                self.row(a, y + 86., w, "Faster", "+ ", A::ChangeRate(1));
                self.row(a, y + 118., w, "Go to year", "K", A::Page(Page::Year));
                for (i, v) in [-100, -10, -1, 1, 10, 100].iter().enumerate() {
                    self.chip(
                        a + i as f32 * 52.,
                        y + 159.,
                        48.,
                        &format!("{v:+}"),
                        A::Jump(*v),
                        false,
                    );
                }
                self.chip(
                    a,
                    y + 193.,
                    151.,
                    "Shift R   Previous",
                    A::Season(true),
                    false,
                );
                self.chip(
                    a + 155.,
                    y + 193.,
                    153.,
                    "R   Next season",
                    A::Season(false),
                    false,
                );
                self.left(
                    a,
                    y + 228.,
                    w,
                    Body,
                    15.,
                    PALE,
                    "Y   Year   /   [ ]   Decade   /   J   Century",
                );
                self.row(
                    b,
                    y + 22.,
                    w,
                    "Select point",
                    &format!("F6    {} / 3", settings.slot),
                    A::Slot,
                );
                self.row(b, y + 54., w, "Save to selected point", "F5", A::Save);
                self.row(b, y + 86., w, "Restore selected point", "F9", A::Load);
                let comparison = if ui.comparison.is_some() {
                    "Return from comparison"
                } else if s.shown < YEAR {
                    "Compare to year 100"
                } else {
                    "Compare to year zero"
                };
                self.row(b, y + 118., w, comparison, "C", A::Compare);
                self.row(b, y + 150., w, "Reset district", "Home", A::Reset);
                self.row(b, y + 182., w, "Choose a seed", "N", A::Page(Page::Seed));
                self.left(
                    b,
                    y + 218.,
                    w,
                    Body,
                    15.,
                    PALE,
                    format!("{}\nSaving replaces this point.", ui.save_info),
                );
            }
            Page::Options => {
                title(self, a, "DISPLAY");
                title(self, b, "CAMERA");
                self.row(
                    a,
                    y + 22.,
                    w,
                    "Graphics",
                    &format!("P    {}", settings.quality.name()),
                    A::Graphics,
                );
                self.row(
                    a,
                    y + 54.,
                    w,
                    "Fullscreen",
                    &format!("F11   {}", flag(settings.fullscreen)),
                    A::Fullscreen,
                );
                self.row(
                    a,
                    y + 86.,
                    w,
                    "Larger text",
                    &format!("T   {}", flag(settings.large_text)),
                    A::LargeText,
                );
                self.row(a, y + 118., w, "Take screenshot", "F12", A::Capture);
                self.row(a, y + 150., w, "Hide interface", "F2", A::Hide);
                self.row(
                    a,
                    y + 182.,
                    w,
                    "Environment sound",
                    &format!("B    {}", flag(settings.sound)),
                    A::Sound,
                );
                let label = if ui.photo_percent.is_some() {
                    "Stop photograph"
                } else {
                    "Take photograph"
                };
                self.row(a, y + 214., w, label, "F8", A::Photograph);
                self.row(b, y + 22., w, "Faster travel", ".", A::Speed(1));
                self.row(b, y + 54., w, "Slower travel", ",", A::Speed(-1));
                self.row(
                    b,
                    y + 86.,
                    w,
                    "Look sensitivity",
                    &format!("L   {:.2}x", settings.sensitivity),
                    A::Sensitivity,
                );
                self.row(
                    b,
                    y + 118.,
                    w,
                    "Invert look",
                    &format!("U   {}", flag(settings.invert_y)),
                    A::Invert,
                );
                self.row(
                    b,
                    y + 150.,
                    w,
                    "Ambient motion",
                    &format!("M   {}", flag(settings.motion)),
                    A::Motion,
                );
                self.row(b, y + 182., w, "View last photo", "F7", A::Review);
                self.left(
                    b,
                    y + 226.,
                    w,
                    Body,
                    15.,
                    PALE,
                    format!("Speed   {:.2}x   /   Hold Shift to boost", settings.speed),
                );
            }
            Page::Seed | Page::Year => {
                let date = ui.page == Page::Year;
                title(
                    self,
                    a,
                    if date {
                        "GO TO YEAR"
                    } else {
                        "CHOOSE A DISTRICT"
                    },
                );
                self.left(
                    a,
                    y + 28.,
                    639.,
                    Body,
                    18.,
                    PAPER,
                    if date {
                        format!("Enter a year from 0 to {MAX_YEAR}. Your camera will stay here.")
                    } else {
                        "Type a seed. Press C to choose a climate and R to change one model parameter.".to_owned()
                    },
                );
                if !date {
                    self.row(
                        a,
                        y + 59.,
                        308.,
                        "Climate",
                        &format!("C   {}", ui.scenario.label()),
                        A::Scenario,
                    );
                    self.row(
                        b - 14.,
                        y + 59.,
                        320.,
                        &district::Parameters::label(ui.trial),
                        &format!("R    {:02}", ui.trial),
                        A::Trial,
                    );
                }
                self.fill(a, y + 92., 662., 55., 4., DEEP);
                self.left(
                    a + 19.,
                    y + 104.,
                    623.,
                    Mono,
                    24.,
                    AMBER,
                    format!("{}_", ui.seed_input),
                );
                self.chip(
                    a,
                    y + 173.,
                    208.,
                    if date {
                        "Enter   Go to year"
                    } else {
                        "Enter   Begin again"
                    },
                    A::Confirm,
                    true,
                );
                self.left(
                    a + 228.,
                    y + 179.,
                    430.,
                    Body,
                    15.,
                    PALE,
                    "D-pad   Up / down edit    Right adds    Left erases",
                );
                self.left(
                    a,
                    y + 227.,
                    630.,
                    Body,
                    16.,
                    PALE,
                    if date {
                        "Earlier years are restored from a checkpoint and simulated forward."
                    } else {
                        "Your saved points are kept. Unsaved exploration is replaced."
                    },
                );
            }
            Page::Field | Page::World => {}
        }
        self.fill(a, y + 268., 665., 1., 0., PAPER.with_alpha(0.24));
        if ui.remaining <= 0. {
            self.left(
                a,
                y + 288.,
                498.,
                Mono,
                13.,
                PALE,
                format!(
                    "YEAR {}     /     {}     /     {}",
                    s.shown / YEAR,
                    if s.dial.paused {
                        "Paused"
                    } else {
                        RATES[s.dial.rate].0
                    },
                    if eye.pose.fly { "Flight" } else { "Walking" }
                ),
            );
        }
        self.chip(x + 560., y + 280., 140., "Ctrl Q   Quit", A::Quit, false);
    }
}

#[derive(Default)]
pub struct Mounted(Vec<(Entity, Item)>);
pub fn draw(
    mut commands: Commands,
    window: Single<&Window>,
    fonts: Res<Typeface>,
    s: Res<Session>,
    eye: Res<Observer>,
    settings: Res<Settings>,
    mut ui: ResMut<Interface>,
    stream: Res<Stream>,
    mut mounted: Local<Mounted>,
    track: Res<crate::sequence::Sequence>,
) {
    let mut sheet = Sheet::new(
        window.width(),
        window.height(),
        settings.large_text,
        ui.focused().map(|(rect, _)| rect.center()).or(ui.pointer),
    );
    let (w, h) = (sheet.w, sheet.h);
    if !ui.ready {
        sheet.fill(0., 0., w, h, 0., DEEP);
        sheet.center(
            w * 0.5,
            h * 0.5 - 52.,
            660.,
            Book,
            46.,
            PAPER,
            "The World After Us",
        );
        sheet.center(
            w * 0.5,
            h * 0.5 + 17.,
            660.,
            Mono,
            14.,
            AMBER,
            "B E L L W A T E R",
        );
    } else if track.enabled() && !ui.hide {
        let pad = (w * 0.036).clamp(24., 66.);
        sheet.wash(h - 133., 133., LinearGradient::TO_TOP, 0.72);
        sheet.left(
            pad,
            h - 83.,
            320.,
            Book,
            35.,
            PAPER,
            format!("Year {}", s.shown / YEAR),
        );
        sheet.left(
            pad + 1.,
            h - 41.,
            440.,
            Mono,
            13.,
            AMBER,
            format!("BELLWATER   /   {}", VIEWS[eye.view].0.to_uppercase()),
        );
    } else if ui.page != Page::World {
        sheet.menu(&ui, &s, &settings, &eye);
    } else if !ui.hide {
        sheet.scene(&ui, &eye, &s, &stream);
    }
    if !ui.hide && ui.remaining > 0. {
        let y = if ui.page == Page::World {
            20.
        } else {
            h * 0.5 + 164.
        };
        let width = (ui.message.len() as f32 * 8.5 + 44.).clamp(215., w - 80.);
        let middle = if ui.page == Page::World {
            w * 0.5
        } else {
            w * 0.5 - 76.
        };
        sheet.fill(middle - width * 0.5, y, width, 36., 4., INK);
        sheet.center(middle, y + 8., width - 12., Body, 16., AMBER, &ui.message);
    }
    ui.hits = sheet.hot;

    // Retain identical glyphs and panels between frames. No entity per frame
    // is allocated when the display is unchanged.
    let mut old = std::mem::take(&mut mounted.0).into_iter();
    for (i, item) in sheet.items.into_iter().enumerate() {
        if let Some((id, previous)) = old.next() {
            if previous == item {
                mounted.0.push((id, previous));
                continue;
            }
            commands.entity(id).despawn();
        }
        let mut node = Node {
            position_type: PositionType::Absolute,
            left: px(item.rect.min.x),
            top: px(item.rect.min.y),
            width: px(item.rect.width()),
            height: px(item.rect.height()),
            ..default()
        };
        let z = GlobalZIndex(i as i32 + 1);
        let c = item.color;
        let id = match &item.draw {
            Draw::Fill(r) => {
                node.border_radius = BorderRadius::all(px(*r));
                commands.spawn((node, BackgroundColor(c), z)).id()
            }
            Draw::Wash(angle) => {
                let gradient = LinearGradient::new(
                    *angle,
                    vec![ColorStop::auto(c), ColorStop::auto(c.with_alpha(0.))],
                );
                commands
                    .spawn((node, BackgroundGradient::from(gradient), z))
                    .id()
            }
            Draw::Label(face, size, alignment, text) => {
                let font = match face {
                    Book => fonts.serif.clone().into(),
                    Body => fonts.body.clone().into(),
                    Mono => default(),
                };
                node.height = Val::Auto;
                commands
                    .spawn((
                        node,
                        z,
                        Text::new(text.clone()),
                        TextFont {
                            font,
                            font_size: FontSize::Px(*size),
                            ..default()
                        },
                        TextLayout::justify(*alignment),
                        TextColor(c),
                        TextShadow {
                            offset: Vec2::new(0., 1.),
                            color: Color::BLACK.with_alpha(0.39),
                        },
                    ))
                    .id()
            }
        };
        mounted.0.push((id, item));
    }
    for (e, _) in old {
        commands.entity(e).despawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use district::Timeline;

    #[test]
    fn larger_text_increases_menu_labels_even_at_minimum_size() {
        let label_size = |w, h, large| {
            let mut sheet = Sheet::new(w, h, large, None);
            sheet.chip(0., 0., 142., "Settings", A::Page(Page::Options), false);
            let Draw::Label(_, size, _, _) = sheet.items.last().unwrap().draw else {
                panic!("missing button label")
            };
            size
        };
        for (w, h) in [(800., 450.), (960., 540.), (1280., 720.), (1920., 1080.)] {
            assert!(label_size(w, h, true) > label_size(w, h, false) * 1.1);
        }
    }

    #[test]
    fn final_anniversary_shows_rewind_instead_of_playback() {
        let eye = Observer::at(0);
        let mut s = Session::new(Timeline::new(3));
        s.shown = LIMIT;
        s.dial.jump(LIMIT as i64);
        let ui = Interface {
            moved: true,
            ..default()
        };
        for (w, h) in [(800., 450.), (1280., 720.)] {
            let mut sheet = Sheet::new(w, h, false, None);
            sheet.scene(&ui, &eye, &s, &Stream::default());
            let has = |part: &str| {
                sheet.items.iter().any(
                    |item| matches!(&item.draw, Draw::Label(_, _, _, text) if text.contains(part)),
                )
            };
            assert!(has("Year 1000") && has("SHIFT J"));
            assert!(!has("PLAY") && !has("+100 YR"));
        }
    }

    #[test]
    fn every_button_stays_on_screen_at_minimum_size() {
        let eye = Observer::at(0);
        let s = Session::new(Timeline::new(3));
        for (w, h) in [(800., 450.), (1280., 720.), (3440., 1440.), (1024., 768.)] {
            for large in [true, false] {
                for page in [
                    Page::World,
                    Page::Explore,
                    Page::Time,
                    Page::Options,
                    Page::Seed,
                    Page::Field,
                    Page::Year,
                ] {
                    let mut sheet = Sheet::new(w, h, large, None);
                    let ui = Interface {
                        page,
                        inspect: true,
                        lens: Lens::Damage,
                        ..default()
                    };
                    if page == Page::World {
                        sheet.scene(&ui, &eye, &s, &Stream::default());
                    } else {
                        sheet.menu(&ui, &s, &Settings::default(), &eye);
                    }
                    for (r, a) in sheet.hot {
                        assert!(
                            r.min.min_element() >= 0. && r.max.x <= w && r.max.y <= h,
                            "{a:?} {r:?}"
                        );
                    }
                }
            }
        }
    }
}
