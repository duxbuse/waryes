//! The same slot stays occupied through delivery, flight and off-map service.
//! Ordinary card stock counts only unpurchased planes.
use super::*;

const REFUEL_SECONDS: u32 = 120;
const REPAIR_SECONDS: u32 = 180;
const REARM_SECONDS: u32 = 90;

impl Aircraft {
    pub const MAX_SERVICE_TICKS: u32 = REPAIR_SECONDS * HZ;
}

impl UnitType {
    /// Keep 15% in reserve, or enough to get to our edge plus five seconds.
    pub(super) fn flight_reserve_ticks(&self, team: usize, pos: Point, size: f32) -> u32 {
        let distance = size * 0.5 - sign(team) * pos[0];
        let home = (distance / self.road_mps() * HZ as f32).ceil() as u32 + 5 * HZ;
        home.max(self.fuel_ticks() * 15 / 100)
    }
}

impl Unit {
    pub fn evacuating(&self) -> bool {
        self.returning && self.plane()
    }

    pub fn fuel_left(&self, tick: u32) -> u32 {
        self.data()
            .fuel_ticks()
            .saturating_sub(tick.saturating_sub(self.born))
    }

    pub(super) fn needs_evac(&self, tick: u32, size: f32) -> bool {
        if self.returning {
            return false;
        }
        let data = self.data();
        self.hp < data.hp * 0.25
            || self.ammo.iter().all(|&n| n == 0)
            || self.fuel_left(tick) <= data.flight_reserve_ticks(self.team, self.pos, size)
    }

    pub(super) fn evacuate(&mut self, size: f32) {
        self.stop();
        self.routing = false;
        self.returning = true;
        self.path.push([sign(self.team) * size * 0.5, self.pos[1]]);
    }

    pub(super) fn service(&self, tick: u32) -> Aircraft {
        let data = self.data();
        let fuel = data.fuel_ticks();
        let ammo = data.weapons.iter().map(|w| w.ammo).sum::<u32>();
        let burned = fuel - self.fuel_left(tick);
        let spent = ammo.saturating_sub(self.ammo.iter().sum());
        let damage = (data.hp - self.hp).max(0.) / data.hp;
        let tasks = [
            ((REFUEL_SECONDS * burned).div_ceil(fuel), Service::Refuel),
            (
                (REARM_SECONDS * spent).div_ceil(ammo.max(1)),
                Service::Rearm,
            ),
            (
                (REPAIR_SECONDS as f32 * damage).ceil() as u32,
                Service::Repair,
            ),
        ];
        let (seconds, service) = tasks
            .into_iter()
            .max_by_key(|&(seconds, _)| seconds)
            .unwrap();
        Aircraft {
            id: self.id,
            card: self.card,
            owner: self.owner,
            crew: Aircrew {
                slot: self.air_slot.expect("deployed plane has an Airwing slot"),
                kills: self.kills,
                points_destroyed: self.points_destroyed,
                veterancy: self.veterancy,
            },
            ready: tick + seconds.max(1) * HZ,
            service,
        }
    }
}

impl State {
    pub fn air_slots(&self, owner: usize) -> impl Iterator<Item = usize> + '_ {
        let flying = self
            .units
            .iter()
            .filter(move |u| u.owner == owner)
            .filter_map(|u| u.air_slot);
        let inbound = self
            .deliveries
            .iter()
            .filter(move |d| d.owner == owner)
            .filter_map(|d| d.crew.map(|c| c.slot));
        let servicing = self
            .hangar
            .iter()
            .filter(move |a| a.owner == owner)
            .map(|a| a.crew.slot);
        flying.chain(inbound).chain(servicing)
    }

    pub(super) fn free_air_slots(&self, owner: usize) -> Vec<usize> {
        let mut free = [true; AIRWING_LIMIT];
        for slot in self.air_slots(owner) {
            free[slot] = false;
        }
        (0..AIRWING_LIMIT)
            .rev()
            .filter(|&slot| free[slot])
            .collect()
    }

    pub(super) fn relaunch(
        &mut self,
        owner: usize,
        id: u32,
        pos: Point,
        gate: Option<usize>,
        movement: Travel,
    ) -> bool {
        let Some(i) = self
            .hangar
            .iter()
            .position(|a| a.owner == owner && a.id == id && a.ready <= self.tick)
        else {
            return false;
        };
        if gate.is_some_and(|g| g >= self.map().entries[self.side(owner)].len())
            || !pos
                .iter()
                .all(|v| v.is_finite() && v.abs() <= self.map().size * 0.5)
        {
            return false;
        }
        let a = self.hangar.remove(i);
        self.enqueue(
            owner,
            Reinforcement {
                card: a.card,
                pos,
                gate,
                movement,
            },
            Some(a.crew),
        );
        true
    }
}
