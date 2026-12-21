//! Continuous sound has its own fixed cost, independent of the number of
//! vehicles. One snapshot fits in an atomic word and never queues behind fire.
use super::RATE;

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Scene {
    pub wind: f32,
    pub revs: f32,
    pub ground: [f32; 2],
    pub rotor: [f32; 2],
    pub jet: [f32; 2],
}

impl Scene {
    pub fn pack(self) -> u64 {
        let [a, b] = self.ground;
        let [c, d] = self.rotor;
        let [e, f] = self.jet;
        u64::from_le_bytes(
            [self.wind, self.revs, a, b, c, d, e, f].map(|x| (x * 255.).round() as u8),
        )
    }

    pub fn unpack(bits: u64) -> Self {
        let [wind, revs, a, b, c, d, e, f] = bits.to_le_bytes().map(|x| x as f32 / 255.);
        Self {
            wind,
            revs,
            ground: [a, b],
            rotor: [c, d],
            jet: [e, f],
        }
    }
}

// Two low passes with a subtracted slower pole keep both hiss and DC out.
#[derive(Default)]
struct Band {
    low: f32,
    high: f32,
    out: f32,
}

impl Band {
    fn sample(&mut self, x: f32, low: f32, high: f32) -> f32 {
        self.low += low * (x - self.low);
        self.high += high * (x - self.high);
        self.out += high * (self.high - self.low - self.out);
        self.out
    }
}

#[derive(Default)]
pub struct Atmosphere {
    pub target: Scene,
    level: Scene,
    seed: u32,
    wind: [Band; 2],
    gust: f32,
    breeze: f32,
    diesel: Band,
    tracks: Band,
    wash: Band,
    turbine: Band,
    exhaust: Band,
    crank: f32,
    blade: f32,
    beat: f32,
}

impl Atmosphere {
    fn noise(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        self.seed as i32 as f32 / i32::MAX as f32
    }

    pub fn sample(&mut self, bed: f32, fx: f32, duck: f32) -> [f32; 2] {
        let mut out = [0.; 2];
        if self.target == Scene::default() {
            self.level = Scene::default();
            return out;
        }
        let a = self.noise();
        let b = self.noise();
        // Correlated gusts move through independent left and right wind.
        self.gust += 0.000025 * (a - self.gust);
        self.breeze += 0.000018 * (self.gust - self.breeze);
        let swell = (0.52 + self.breeze * 195.).clamp(0.06, 1.);
        self.level.wind += (self.target.wind * duck - self.level.wind) * 0.00012;
        for (i, x) in [a, b].into_iter().enumerate() {
            let wind = self.wind[i].sample(x, 0.011, 0.049 + swell * 0.043);
            out[i] = wind * swell * self.level.wind * bed * 0.52;
        }

        // Uneven combustion pulses under track clatter. Wheel speed follows
        // travel per simulation tick, so fast-forward never shifts pitch.
        self.level.revs += (self.target.revs - self.level.revs) * 0.00017;
        if self.level.revs < 0.00001 {
            self.level.revs = 0.;
        }
        let revs = self.level.revs;
        self.crank += (31. + 36. * revs + self.gust * 600.) / RATE as f32;
        if self.crank >= 1. {
            self.crank -= 1.;
            self.beat = 0.70 + 0.25 * self.noise();
        }
        let stroke = (1. - self.crank).powi(5) * self.beat;
        let diesel = self.diesel.sample(a + stroke, 0.005, 0.023);
        let clank = self.tracks.sample(b, 0.04, 0.18);
        let engine = 0.27 * diesel + clank * (0.025 + stroke * 0.19);

        // Blade passage cuts into the noisy wake. Turbine thrust is a
        // separate broadband roar, without a pitched oscillator.
        self.blade += (16.8 + self.breeze * 220.) / RATE as f32;
        if self.blade >= 1. {
            self.blade -= 1.;
        }
        let chop = (1. - self.blade).powi(6);
        let rotor = self
            .wash
            .sample(b * (0.21 + 1.3 * chop) + 0.30 * chop, 0.005, 0.036);
        let jet = self.turbine.sample(a, 0.006, 0.025) * 0.91
            + self.exhaust.sample(b, 0.044, 0.23) * 0.19;

        for (sample, target, level) in [
            (engine, self.target.ground, &mut self.level.ground),
            (rotor, self.target.rotor, &mut self.level.rotor),
            (jet, self.target.jet, &mut self.level.jet),
        ] {
            for i in 0..2 {
                // Fade out within one captured frame when a unit leaves
                // hearing range. Keep gradual changes in engine load smooth.
                let response = if target[i] == 0. { 0.01 } else { 0.00051 };
                level[i] += (target[i] * duck - level[i]) * response;
                if level[i] < 0.000001 {
                    level[i] = 0.;
                }
                out[i] += sample * level[i] * fx;
            }
        }
        out
    }
}
