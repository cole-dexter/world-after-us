//! Filtered turbulence, resonant impacts and non-musical biological calls.
use std::f32::consts::TAU;

#[derive(Default, Clone, Copy)]
pub(super) struct Mix {
    pub wind: f32,
    pub rain: f32,
    pub hard: f32,
    pub leaves: f32,
    pub shore: f32,
    pub east: f32,
    pub drip: f32,
    pub drip_pan: f32,
    pub birds: f32,
    pub insects: f32,
    pub bird_pan: f32,
    pub enclosed: f32,
    pub echo: f32,
    pub event: u32,
    pub impact: f32,
    pub impact_pan: f32,
}
#[derive(Default, Copy, Clone)]
struct Channel {
    low: f32,
    bass: f32,
    high: f32,
    wall: f32,
    tail: f32,
}

pub(super) struct Field {
    dt: f32,
    rng: u32,
    stereo: [Channel; 2],
    echo: Vec<[f32; 2]>,
    cursor: usize,
    period: f32,
    bird: f32,
    call: f32,
    pitch: f32,
    plink: f32,
    plop: f32,
    pan: f32,
    hiss: f32,
    event: u32,
    fall: f32,
    rumble: f32,
    attack: f32,
}

impl Field {
    pub fn new(rate: u32) -> Self {
        Self {
            dt: 1. / rate as f32,
            rng: 68921,
            stereo: [Channel::default(); 2],
            echo: vec![[0., 0.]; (rate as usize * 73 / 1000).max(1)],
            cursor: 0,
            period: 0.,
            bird: 0.,
            call: 0.,
            pitch: 0.,
            plink: 0.,
            plop: 0.,
            pan: 0.,
            hiss: 0.,
            event: 0,
            fall: 0.,
            rumble: 0.,
            attack: 0.,
        }
    }
    fn white(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        self.rng as i32 as f32 / 2147483648.
    }
    pub fn sample(&mut self, m: Mix) -> [f32; 2] {
        let dt = self.dt;
        self.attack = (self.attack + dt * 2.).min(1.);
        self.period = (self.period + dt) % 60.;
        let t = self.period;
        let gust = 0.72 + 0.17 * (t * TAU * 0.15).sin() + 0.10 * (t * TAU * 0.35).sin();
        if self.event != m.event {
            self.event = m.event;
            self.fall = m.impact;
        }
        let n = self.white();
        self.rumble += (n - self.rumble) * (470. * dt).min(1.);
        let fracture = (self.rumble * 2.7 + n * 0.081 + self.white().powi(23) * 0.12) * self.fall;
        self.fall *= 1. - 2.2 * dt;
        // Raindrops excite much higher frequencies on sheet metal than on paving.
        if self.white() + 1. < dt * (4. * m.drip + 84. * m.rain) {
            self.pan = (m.drip_pan + self.white() * 0.72).clamp(-1., 1.);
            self.plink = 0.024 + 0.067 * self.white().abs();
            self.plop = (1100. + self.white() * 685.) * (1. - 0.50 * m.hard);
            self.hiss = 0.;
        }
        self.hiss = (self.hiss + self.plop * dt).fract();
        self.plop *= 1. + dt * 6.;
        self.plop = self.plop.min(3700.);
        let drip = self.plink * (TAU * self.hiss).sin();
        self.plink *= 1. - dt * 83.;
        if self.call <= 0. && self.white() + 1. < 0.64 * dt * m.birds {
            self.call = 0.34;
            self.pitch = 2360. + self.white() * 930.;
        }
        let mut chirp = 0.;
        if self.call > 0. {
            self.call = (self.call - dt).max(0.);
            let f = self.pitch + 635. * (self.call * 25.).sin() + 670. * self.call;
            self.bird = (self.bird + dt * f).fract();
            chirp = (TAU * self.bird).sin()
                * (self.call * 9.24).sin().powi(2)
                * (0.5 + 0.5 * (self.call * 37.).cos())
                * 0.048
                * m.birds;
        }
        let bugs = (TAU * 3920. * (t % 1.)).sin()
            * 0.008
            * m.insects
            * (0.5 + 0.5 * (TAU * t * 31.).sin())
            * (0.5 + 0.5 * (TAU * t * 1.5).cos()).powi(4);
        let sea = m.shore * (0.65 + 0.35 * (TAU * t / 6.).cos());
        let mut out = [0.; 2];
        let tail = self.echo[self.cursor];
        for (i, channel) in out.iter_mut().enumerate() {
            let side = 2. * i as f32 - 1.;
            let noise = self.white();
            let s = &mut self.stereo[i];
            s.low += (noise - s.low) * (1710. * dt).min(1.);
            s.bass += (s.low - s.bass) * (290. * dt).min(1.);
            s.high += (noise - s.high) * (16400. * dt).min(1.);
            let air = m.wind
                * gust
                * (s.low * 0.19 + s.bass * 0.28 + m.leaves * (s.high - s.low) * 0.045);
            let spray = sea * (s.low * 0.31 + s.high * 0.052) * (1. + side * m.east * 0.65);
            let rain = m.rain * (s.high * 0.095 + noise * 0.026 + (s.low - s.bass) * m.hard * 0.22);
            let dry = air
                + spray
                + rain
                + drip * (1. + side * self.pan * 0.77)
                + bugs
                + chirp * (1. + side * m.bird_pan * 0.83)
                + fracture * (1. + side * m.impact_pan * 0.75);
            s.tail += (tail[1 - i] - s.tail) * 0.25;
            self.echo[self.cursor][i] = dry + s.tail * m.echo * 0.35;
            let direct = dry + s.tail * 0.31 * m.echo;
            s.wall += (direct - s.wall) * (3120. * dt).min(1.);
            let x = self.attack * (direct * (1. - m.enclosed) + s.wall * 0.63 * m.enclosed);
            *channel = x / (1. + x.abs());
        }
        self.cursor = (self.cursor + 1) % self.echo.len();
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stereo_surf_tracks_listener_and_impacts_decay() {
        let mut field = Field::new(48000);
        let mut mix = Mix {
            shore: 1.,
            east: 1.,
            ..Default::default()
        };
        let mut energy = [0.; 2];
        for _ in 0..48000 {
            let [l, r] = field.sample(mix);
            energy[0] += l * l;
            energy[1] += r * r;
        }
        assert!(energy[1] > energy[0] * 3. && energy[0] > 0.);
        mix = Mix {
            event: 1,
            impact: 1.,
            rain: 1.,
            wind: 1.,
            echo: 1.,
            leaves: 1.,
            ..Default::default()
        };
        for _ in 0..144000 {
            assert!(field.sample(mix).iter().all(|v| v.abs() < 1.));
        }
        assert!(field.fall < 0.002);
    }
}
