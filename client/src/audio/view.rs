//! Shared by continuous engines, new combat events and already playing voices.
use super::*;

const CLOSE_WIDTH: f32 = 1000.;
const SILENT_WIDTH: f32 = 3000.;
const RADIUS: f32 = 1000.;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct View {
    center: Vec2,
    span: Vec2,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Source {
    pub pos: Point,
    pub selected: bool,
}

fn fade(value: f32, start: f32, end: f32) -> f32 {
    let t = ((end - value) / (end - start)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

impl View {
    pub fn new(g: &Game) -> Self {
        let field = g.field_rect();
        let span = field.size() * g.metres_per_pixel();
        if span.x >= SILENT_WIDTH || span.min_element() <= 0. {
            return Self::default();
        }
        Self {
            center: g.ground(field.center()).into(),
            // Undo the camera's 0.8 vertical foreshortening on the ground.
            span: span * vec2(1., 1.25),
        }
    }

    // One coherent snapshot for the audio thread, independent of queued
    // events. Two-metre centre coordinates cover ±65 km in each axis.
    pub fn pack(self) -> u64 {
        let fields = [
            self.center.x / 2.,
            self.center.y / 2.,
            self.span.x,
            self.span.y,
        ];
        fields
            .into_iter()
            .fold(0, |bits, v| (bits << 16) | v.round() as i16 as u16 as u64)
    }

    pub fn unpack(bits: u64) -> Self {
        let field = |shift: u32| (bits >> shift) as i16 as f32;
        Self {
            center: vec2(field(48), field(32)) * 2.,
            span: vec2(field(16), field(0)),
        }
    }

    pub fn audible(self) -> bool {
        self.span.x > 0. && self.span.x < SILENT_WIDTH
    }

    pub fn width(self) -> f32 {
        self.span.x
    }

    pub fn local(self, pos: Point) -> Option<(Vec2, f32, f32)> {
        if !self.audible() {
            return None;
        }
        let delta = Vec2::from(pos) - self.center;
        let offset = delta * 2. / self.span;
        let edge = offset.abs().max_element();
        if edge >= 1. || delta.length_squared() >= RADIUS * RADIUS {
            return None;
        }
        let distance = delta.length();
        let gain = fade(self.span.x, CLOSE_WIDTH, SILENT_WIDTH)
            * fade(distance, 200., RADIUS)
            * fade(edge, 0.55, 1.);
        Some((offset, distance, gain))
    }

    pub fn position(self, cue: &mut mix::Cue) -> bool {
        let Some(source) = cue.source else {
            return true; // Orders and commander notifications.
        };
        let Some((offset, _, gain)) = self.local(source.pos) else {
            return false;
        };
        cue.pan = offset.x;
        cue.sector = (offset.x * 2.).round() as i32 + 5 * offset.y.round() as i32;
        cue.distant = (1. - gain + offset.length() * 0.32).min(1.);
        cue.gain = gain * (1. - cue.distant * 0.76);
        if matches!(cue.sound, Sound::Miss | Sound::Glance | Sound::Hit) {
            cue.gain *= 0.65;
        }
        cue.priority = cue.gain
            + if source.selected { 1. } else { 0. }
            + if cue.sound.heavy() { 0.5 } else { 0. };
        if source.selected {
            cue.gain *= 1.2;
        }
        true
    }
}
