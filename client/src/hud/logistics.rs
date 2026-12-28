//! Supply markings and temporary service icons for unit titles and the Airwing.
use super::*;
use icons::Icon;
use isle_rules::{Aircraft, Service, Unit};

pub(super) const SUPPLY_ORANGE: u32 = 0xff902b;
const EMPTY: u32 = 0xff8179;
const SECTION: u32 = 100;
const MAX_COLUMNS: u32 = 4;
const HEIGHT: f32 = 12.;

// Preserve 100-point ticks on trucks. Group larger stores into a bounded
// number of columns so a single depot cannot mask an entire convoy.
pub(super) struct StockBar {
    capacity: u32,
    columns: u32,
    section: u32,
    pitch: f32,
}

impl StockBar {
    pub(super) fn new(capacity: u32) -> Self {
        let section = capacity.div_ceil(MAX_COLUMNS * 5 * SECTION).max(1) * SECTION;
        let columns = capacity.div_ceil(5 * section);
        Self {
            capacity,
            columns,
            section,
            pitch: if columns > 3 { 3. } else { 5. },
        }
    }

    pub(super) fn inset(&self) -> f32 {
        self.columns as f32 * self.pitch + 1.
    }

    pub(super) fn draw(&self, layout: &mut Layout, origin: Vec2, stock: u32) {
        let column_size = self.section * 5;
        let bottom = origin.y + 13.;
        let left = origin.x + 1.;
        let width = self.pitch - 1.;
        let height = |points: u32| HEIGHT * points as f32 / column_size as f32;
        for column in 0..self.columns {
            let x = left + column as f32 * self.pitch;
            let start = column * column_size;
            let limit = (self.capacity - start).min(column_size);
            let track = height(limit);
            layout.block([x, bottom - track, width, track], RULE);
            let remaining = stock.saturating_sub(start).min(limit);
            if remaining > 0 {
                let fill = height(remaining).max(1.);
                layout.block([x, bottom - fill, width, fill], SUPPLY_ORANGE);
            }
        }
        // One divider spans all columns that reach this level. A 750-point
        // truck ends halfway through the third cell of its second column.
        for mark in (self.section..column_size).step_by(self.section as usize) {
            let columns = self.capacity.saturating_sub(mark).div_ceil(column_size);
            if columns > 0 {
                let y = bottom - height(mark).round();
                layout.block([left, y, columns as f32 * self.pitch - 1., 1.], INK);
            }
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Indicator {
    icon: Icon,
    tint: u32,
}

impl Indicator {
    fn service(tick: u32, ammo: bool, fuel: bool, health: bool) -> Option<Self> {
        let icons = [
            ammo.then_some(Icon::Ammo),
            fuel.then_some(Icon::Fuel),
            health.then_some(Icon::Health),
        ];
        let mut active = icons.into_iter().flatten();
        let count = active.clone().count();
        let index = (tick / HZ) as usize % count.max(1);
        active.nth(index).map(|icon| Self { icon, tint: GREEN })
    }

    pub(super) fn aircraft(a: &Aircraft, tick: u32) -> Option<Self> {
        let active = |job: Service| a.service_until[job as usize] > tick;
        Self::service(
            tick,
            active(Service::Rearm),
            active(Service::Refuel),
            active(Service::Repair),
        )
    }

    pub(super) fn unit(u: &Unit, tick: u32) -> Option<Self> {
        let kind = &catalog().units[u.kind];
        let mut weapons = kind.weapons.iter().zip(&u.ammo);
        if u.supply > 0 || u.smoke_service > 0 || u.refill_ticks > 0 {
            let ammo =
                u.smoke_service > 0 || u.supply > 0 && weapons.clone().any(|(w, &n)| n < w.ammo);
            let repair = u.supply > 0 && u.hp < kind.hp;
            if let Some(icon) = Self::service(tick, ammo, u.refill_ticks > 0, repair) {
                return Some(icon);
            }
        }
        weapons
            .any(|(w, &n)| n == 0 && w.ammo > 0 && w.needs_supply(kind))
            .then_some(Self {
                icon: Icon::Ammo,
                tint: EMPTY,
            })
    }

    pub(super) fn draw(self, layout: &mut Layout, rect: [f32; 4], tick: u32) {
        // Switch tasks at the dimmest part of the pulse. Never blink fully off.
        let phase = std::f32::consts::TAU * (tick % HZ) as f32 / HZ as f32;
        let brightness = 0.8 - 0.2 * phase.cos();
        let channel =
            |shift: u32| (((self.tint >> shift) & 255) as f32 * brightness).round() as u32;
        let ink = channel(16) << 16 | channel(8) << 8 | channel(0);
        layout.text(rect, "", 1., ink, CLEAR).icon = Some(self.icon);
    }
}
