//! Dedicated indirect-fire crews. The weapon clock still owns aim and reload.
//! Movement and order changes must not reset a crew's deployment clock.
use super::*;

fn ticks(seconds: f32, rank: u32) -> u32 {
    (catalog::crew_time(seconds, rank) * HZ as f32).round() as u32
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Emplacement {
    #[default]
    Ready,
    Fired,
    Packing(u32),
    SettingUp(u32),
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Battery {
    pub position: Emplacement,
    pub rounds: u32,
    pub counter_battery: bool,
    pub automatic: bool,
    /// Remember which visible guns already received a barrage. Host only.
    #[serde(skip)]
    pub(super) answered: Vec<u32>,
}

impl Unit {
    pub fn setup_ticks(&self) -> u32 {
        self.data()
            .deployment
            .map_or(0, |t| ticks(t.setup, self.veterancy))
    }

    pub fn pack_ticks(&self) -> u32 {
        self.data()
            .deployment
            .map_or(0, |t| ticks(t.pack, self.veterancy))
    }

    pub fn hitch_ticks(&self) -> u32 {
        self.data()
            .deployment
            .map_or(0, |t| ticks(t.hitch, self.veterancy))
    }

    pub(super) fn advance_battery(&mut self) {
        use Emplacement::*;
        self.battery.position = match self.battery.position {
            Packing(1) => SettingUp(self.setup_ticks()),
            Packing(n) => Packing(n - 1),
            SettingUp(1) => Ready,
            SettingUp(n) => SettingUp(n - 1),
            other => other,
        };
    }

    pub(super) fn pack(&mut self) -> bool {
        if self.battery.position == Emplacement::Fired {
            self.battery.position = Emplacement::Packing(self.pack_ticks());
        }
        matches!(self.battery.position, Emplacement::Packing(_))
    }
}

impl Battery {
    pub(super) fn ready(&self) -> bool {
        matches!(self.position, Emplacement::Ready | Emplacement::Fired)
    }

    pub(super) fn end_mission(&mut self) {
        self.automatic = false;
        self.rounds = 0;
    }
}

impl Unit {
    pub fn is_battery(&self) -> bool {
        self.data().deployment.is_some()
    }

    pub fn can_counter_battery(&self) -> bool {
        self.is_battery()
            && self
                .data()
                .weapons
                .first()
                .is_some_and(|w| w.artillery.is_some())
    }

    pub fn volley_size(&self) -> u32 {
        self.data()
            .weapons
            .first()
            .map_or(0, |w| w.salvo_length.max(3))
    }

    pub(super) fn ready_to_aim(&self) -> bool {
        self.battery.ready()
            && self.timers.first().copied().unwrap_or_default()
                <= self.data().weapons[0].aim_at(self.veterancy)
    }

    pub(super) fn observes_shells(&self) -> bool {
        self.battery.counter_battery && self.present() && !self.routing
    }

    fn watching(&self) -> bool {
        self.observes_shells()
            && !self.return_fire
            && self.orders.is_empty()
            && self.ready_to_aim()
            && self.ammo.first().is_some_and(|&n| n > 0)
    }

    fn start_barrage(&mut self, aim: Point) {
        self.clear_aim();
        self.orders.push(Action::AttackGround(aim));
        self.battery.automatic = true;
    }

    pub(super) fn after_move(&mut self) {
        if self.is_battery() {
            self.battery.position = Emplacement::SettingUp(self.setup_ticks());
            if let Some(tube) = self.weapons.first_mut() {
                tube.bearing = None;
                tube.turning = false;
            }
        }
    }
}

impl State {
    pub(super) fn shell_spread(&self, gun: &Unit, slot: usize, aim: Point, counter: bool) -> f32 {
        let w = &gun.data().weapons[slot];
        let profile = w.artillery.expect("artillery mission");
        let guided = self.recon_guides(gun.team, aim);
        let spread = profile.spread(distance(gun.pos, aim) / w.range, guided);
        if counter && !guided && !self.observes_ground(gun.team, aim) {
            // Unobserved crews sweep a wider area around the exact launch point.
            // Scale the extra dispersion with the shell's footprint so even
            // large blasts leave gaps. Range still contributes normal spread.
            return spread.hypot(2.4 * f32::from(profile.blast_radius));
        }
        spread
    }

    pub(super) fn barrage_risks_allies(&self, gun: &Unit, aim: Point, counter: bool) -> bool {
        let profile = gun.data().weapons[0].artillery.expect("artillery mission");
        let spread = self.shell_spread(gun, 0, aim, counter);
        let radius = f32::from(profile.blast_radius) + spread;
        self.units.iter().any(|u| {
            u.team == gun.team && u.present() && !u.airborne() && distance(u.pos, aim) < radius
        })
    }

    pub(super) fn answer_incoming(&mut self, team: usize, origin: Point) {
        for i in 0..self.units.len() {
            let gun = &self.units[i];
            if gun.team == team
                && gun.watching()
                && gun.data().weapons[0].in_ground_range(distance(gun.pos, origin))
                && !self.barrage_risks_allies(gun, origin, true)
            {
                self.units[i].start_barrage(origin);
            }
        }
    }

    // An observed launch can draw another response from a watching gun.
    pub(super) fn battery_fired(&mut self, i: usize) {
        self.units[i].battery.position = Emplacement::Fired;
        let id = self.units[i].id;
        if self.units.iter().any(|u| u.battery.answered.contains(&id))
            && self.visible(&self.units[i])
        {
            for u in &mut self.units {
                if !u.battery.automatic && u.battery.answered.contains(&id) {
                    u.battery.answered.retain(|&contact| contact != id);
                    u.scan = 0;
                }
            }
        }
    }

    // Only an idle crew may accept an automatic order. Save a ground point
    // so a departing contact can't be tracked through the fog or chased.
    pub(super) fn counter_battery(&mut self, i: usize) {
        let gun = &self.units[i];
        if !gun.watching() || gun.scan > self.tick {
            return;
        }
        let mut answered = std::mem::take(&mut self.units[i].battery.answered);
        let gun = &self.units[i];
        let weapon = &gun.data().weapons[0];
        let in_sight =
            |u: &Unit| weapon.in_ground_range(distance(u.pos, gun.pos)) && self.visible(u);
        answered.retain(|&id| self.index(id).is_some_and(|j| in_sight(&self.units[j])));
        let contact = self
            .units
            .iter()
            .filter(|u| {
                u.team != gun.team
                    && u.is_battery()
                    && !answered.contains(&u.id)
                    && in_sight(u)
                    && !self.barrage_risks_allies(gun, u.pos, true)
            })
            .min_by_key(|u| (distance(u.pos, gun.pos).to_bits(), u.id))
            .map(|u| (u.id, u.pos));
        let gun = &mut self.units[i];
        gun.scan = self.tick + HZ / 4;
        gun.battery.answered = answered;
        if let Some((id, aim)) = contact {
            gun.start_barrage(aim);
            gun.battery.answered.push(id);
        }
    }
}
