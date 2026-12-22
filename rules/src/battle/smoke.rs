//! Smoke is terrain for sight checks. It never absorbs a round in flight.
use super::*;
use glam::Vec2;

pub const GRENADE_RANGE: f32 = 35.;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SmokeScreen {
    pub team: usize,
    pub pos: Point,
    pub radius: f32,
    pub start: u32,
    pub end: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SmokeCanister {
    pub team: usize,
    pub origin: Point,
    pub pos: Point,
    pub launched: u32,
    pub landing: u32,
    pub grenade: bool,
}

/// Test the whole sight line, including a viewer or target inside the cloud.
/// Units in immediate contact can still see each other.
pub fn smoke_blocks(screens: &[SmokeScreen], from: Point, to: Point) -> bool {
    if screens.is_empty() {
        return false;
    }
    let a = Vec2::from(from);
    let ab = Vec2::from(to) - a;
    let len2 = ab.length_squared();
    len2 > 8. * 8.
        && screens.iter().any(|c| {
            let offset = Vec2::from(c.pos) - a;
            let t = (offset.dot(ab) / len2).clamp(0., 1.);
            offset.distance_squared(ab * t) <= c.radius * c.radius
        })
}

impl Unit {
    pub fn has_grenade(&self) -> bool {
        self.on_foot() && !self.can_fly()
    }

    pub fn has_launcher(&self) -> bool {
        // Exclude emplacements, towed guns, aircraft and trains.
        !self.on_foot() && !self.can_fly() && !self.train() && self.data().road > 10.
    }

    pub fn smoke_mount(&self, p: Point) -> Option<usize> {
        self.data()
            .weapons
            .iter()
            .zip(&self.ammo)
            .position(|(w, &n)| n > 0 && w.smoke.is_some() && distance(self.pos, p) <= w.range)
    }

    pub(super) fn service_smoke(&mut self, trucks: &[(u32, usize, Point, f32)]) {
        if !self.smoke_spent
            || !self.orders.is_empty()
            || self.routing
            || self.building.is_some()
            || !trucks.iter().any(|&(id, team, pos, range)| {
                id != self.id && team == self.team && distance(self.pos, pos) <= range
            })
        {
            self.smoke_service = 0;
            return;
        }
        self.smoke_service += 1;
        if self.smoke_service >= 4 * HZ {
            self.smoke_spent = false;
            self.smoke_service = 0;
        }
    }
}

impl State {
    pub(super) fn valid_smoke_point(&self, p: Point) -> bool {
        p.iter()
            .all(|x| x.is_finite() && x.abs() <= self.map().size * 0.5)
    }

    pub(super) fn deploy_smoke(&mut self, i: usize, throw: Option<Point>) {
        let edge = Vec2::splat(self.map().size * 0.5);
        let unit = &mut self.units[i];
        unit.smoke_spent = true;
        unit.smoke_service = 0;
        let center = Vec2::from(unit.pos);
        let mut launch = |origin: Vec2, pos: Vec2, ticks| {
            self.canisters.push(SmokeCanister {
                team: unit.team,
                origin: origin.clamp(-edge, edge).into(),
                pos: pos.clamp(-edge, edge).into(),
                launched: self.tick,
                landing: self.tick + ticks,
                grenade: throw.is_some(),
            });
        };
        if let Some(pos) = throw {
            launch(center, pos.into(), HZ);
        } else {
            let front = Vec2::from_angle(unit.heading);
            for side in [-1., 0., 1.] {
                let dir = Vec2::from_angle(unit.heading + side * 0.82);
                launch(
                    center + front + front.perp() * side,
                    center + dir * 14.,
                    HZ / 2,
                );
            }
        }
    }

    pub(super) fn advance_smoke(&mut self) {
        self.smoke.retain(|c| c.end > self.tick);
        self.canisters.retain(|c| {
            if self.tick < c.landing {
                return true;
            }
            self.smoke.push(SmokeScreen {
                team: c.team,
                pos: c.pos,
                radius: if c.grenade { 15. } else { 16. },
                start: self.tick,
                end: self.tick + 45 * HZ,
            });
            false
        });
    }

    // A screen can be seen even though it blocks observation of its centre.
    pub(super) fn sees_smoke(&self, team: usize, pos: Point) -> bool {
        self.units.iter().any(|u| {
            u.team == team
                && u.present()
                && u.data().ground_sight().is_some_and(|range| {
                    distance(u.pos, pos) <= range
                        && self
                            .map()
                            .ground_visible_from(u.lookout(), u.pos, pos, range, |i| {
                                self.buildings[i] > 0.
                            })
                })
        })
    }
}
