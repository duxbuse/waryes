//! Read the same per-unit checks as command dispatch, using only the current
//! seat's filtered view. A live host can still reject a stale selection.
use super::*;

impl Game {
    pub(crate) fn controlled_selection(&self) -> impl Iterator<Item = &Unit> {
        // Unit IDs are sorted in both the rules and the filtered view.
        // Avoid a full scan per selected unit for each toolbar button.
        let units = &self.state().units;
        let owner = self.team();
        self.selected.iter().filter_map(move |id| {
            let u = &units[units.binary_search_by_key(id, |u| u.id).ok()?];
            (u.owner == owner && u.alive()).then_some(u)
        })
    }

    // Some artillery also carries a grenade or hull launchers. Pressing B
    // again while aiming advances to the next available delivery method.
    pub(crate) fn smoke_shortcut(&self) -> Option<Action> {
        let actions = [
            Action::Mode(Mode::SmokeShell),
            Action::Mode(Mode::SmokeGrenade),
            Action::Command(Command::HullSmoke),
        ];
        let start = match self.mode {
            Mode::SmokeShell => 1,
            Mode::SmokeGrenade => 2,
            _ => 0,
        };
        actions
            .into_iter()
            .cycle()
            .skip(start)
            .take(actions.len())
            .find(|&action| self.toolbar_enabled(action))
    }

    pub(crate) fn holding_fire(&self) -> bool {
        let mut any = false;
        for u in self
            .controlled_selection()
            .filter(|u| self.accepts(u, Command::ReturnFire(true)))
        {
            if !u.return_fire {
                return false;
            }
            any = true;
        }
        any
    }

    fn accepts(&self, u: &Unit, command: Command) -> bool {
        if command == Command::Sell && self.state().phase == Phase::Lobby {
            // Deployment refunds remove the entire purchase, including cargo.
            u.present()
        } else {
            self.state().may_order(u, command)
        }
    }

    pub(crate) fn eligible_command(&self, id: u32, command: Command) -> bool {
        self.unit(id)
            .is_some_and(|u| u.owner == self.team() && self.accepts(u, command))
    }

    pub(crate) fn eligible_count(&self, action: Action) -> usize {
        if self.selected.is_empty() {
            return usize::from(match action {
                Action::Clear => {
                    self.inspected.is_some()
                        || self.selected_building.is_some()
                        || self.choosing_destination()
                }
                Action::Mode(Mode::Move | Mode::Fast | Mode::Reverse) => {
                    self.placing() && self.state().phase == Phase::Playing
                }
                _ => false,
            });
        }
        self.controlled_selection()
            .filter(|u| {
                match action {
                    Action::Clear => true,
                    Action::Mode(mode @ (Mode::SmokeShell | Mode::AttackGround)) => {
                        let plan = self.state().after_resupply(u, self.fire_queued());
                        self.state()
                            .can_select_fire(plan.as_ref().unwrap_or(u), mode == Mode::SmokeShell)
                    }
                    Action::Mode(Mode::SmokeGrenade) => {
                        self.accepts(u, Command::SmokeGrenade(u.pos))
                    }
                    Action::Mode(Mode::UnloadAt) => {
                        u.can_take_waypoint()
                            && (u
                                .orders
                                .iter()
                                .any(|a| matches!(a, Command::Mount(_) | Command::Pickup(_)))
                                || self.state().units.iter().any(|p| p.mounted == Some(u.id)))
                    }
                    Action::Mode(Mode::Reposition) => {
                        self.state().phase == Phase::Lobby && u.present()
                    }
                    Action::Mode(_) => u.can_take_waypoint(),
                    // Q disembarks passengers and also releases building occupants.
                    Action::Command(Command::Unload) if u.building.is_some() => {
                        self.accepts(u, Command::Ungarrison)
                    }
                    Action::Command(Command::Unload) => {
                        self.accepts(u, Command::Unload) || self.state().can_queue_unload(u)
                    }
                    Action::Command(Command::Refill) => {
                        self.state()
                            .may_order_in_plan(u, Command::Refill, self.gestures.queue_held)
                    }
                    Action::Command(command) => self.accepts(u, command),
                    _ => false,
                }
            })
            .count()
    }

    pub(crate) fn toolbar_enabled(&self, action: Action) -> bool {
        self.eligible_count(action) > 0
    }

    pub(crate) fn blocked_reason(&self, action: Action) -> &'static str {
        if self.selected.is_empty() {
            return "No unit selected";
        }
        if action == Action::Command(Command::Flares) {
            return if self
                .controlled_selection()
                .any(|u| u.present() && u.airborne() && u.auto_evade_disabled)
            {
                "Flares depleted"
            } else {
                "Aircraft must be airborne"
            };
        }
        if self.controlled_selection().all(Unit::evacuating) {
            return "Already evacuating";
        }
        if self.controlled_selection().all(|u| u.routing) {
            return "Units are routing";
        }
        if self.controlled_selection().all(|u| u.returning) {
            return "Units are returning";
        }
        if self.state().phase == Phase::Lobby
            && matches!(
                action,
                Action::Command(
                    Command::DigIn | Command::Unload | Command::Ungarrison | Command::Evacuate
                ) | Action::Mode(Mode::AttackGround)
            )
        {
            return "Available in battle";
        }
        match action {
            Action::Command(Command::Unload)
                if self.controlled_selection().any(|u| {
                    self.state().units.iter().any(|v| v.mounted == Some(u.id))
                        && !self.map().walkable(u.pos)
                }) =>
            {
                "No clear ground to unload"
            }
            Action::Command(Command::Unload)
                if self
                    .state()
                    .units
                    .iter()
                    .any(|u| u.mounted.is_some_and(|id| self.selected.contains(&id))) =>
            {
                "Transport unavailable"
            }
            Action::Command(Command::Unload) => "No cargo or occupants",
            Action::Command(Command::Ungarrison) => "No units in a building",
            Action::Command(Command::DigIn) => {
                if self.state().units.iter().any(|u| {
                    u.owner == self.team()
                        && u.alive()
                        && u.mounted.is_some_and(|id| self.selected.contains(&id))
                        && catalog().units[u.kind].category == "INF"
                }) {
                    "Infantry aboard"
                } else if self.controlled_selection().any(|u| u.dug_in) {
                    "Already dug in"
                } else if self.controlled_selection().any(|u| u.building.is_some()) {
                    "Inside a building"
                } else {
                    "Needs dismounted INF"
                }
            }
            Action::Command(Command::Refill) => {
                if self.controlled_selection().any(|u| {
                    let d = &catalog().units[u.kind];
                    d.mobile_supply() && u.supply_points < d.supply_capacity
                }) {
                    "No stocked friendly FOB"
                } else {
                    "Supply vehicles already full"
                }
            }
            Action::Command(Command::Sell) => "Empty unarmed transport only",
            Action::Command(Command::Evacuate) => "Needs an active plane",
            Action::Mode(Mode::AttackGround) => "No ground weapon",
            Action::Mode(Mode::SmokeShell) => "No loaded smoke gun",
            Action::Mode(Mode::SmokeGrenade) | Action::Command(Command::HullSmoke)
                if self.controlled_selection().any(|u| u.smoke_spent) =>
            {
                "Smoke depleted"
            }
            Action::Mode(Mode::SmokeGrenade) => "Needs troops on foot",
            Action::Command(Command::HullSmoke) => "Needs a ground vehicle",
            Action::Mode(Mode::UnloadAt) => "No troops aboard",
            Action::Mode(_) if self.controlled_selection().all(|u| u.building.is_some()) => {
                "Inside a building"
            }
            Action::Mode(_) => "No unit can move",
            _ => "Units unavailable",
        }
    }

    pub(super) fn shortcut(&mut self, action: Action) -> Option<Action> {
        if self.toolbar_enabled(action) {
            Some(action)
        } else {
            self.message(self.blocked_reason(action));
            self.order_feedback.reject(None);
            None
        }
    }
}
