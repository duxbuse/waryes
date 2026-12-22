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
                    self.inspected.is_some() || self.placing() || self.mode != Mode::Move
                }
                Action::Mode(Mode::Move | Mode::Fast | Mode::Reverse | Mode::Attack) => {
                    self.placing() && self.state().phase == Phase::Playing
                }
                _ => false,
            });
        }
        self.controlled_selection()
            .filter(|u| {
                match action {
                    Action::Clear => true,
                    Action::Mode(Mode::Garrison) => u.can_enter_building(),
                    Action::Mode(Mode::AttackGround) => {
                        self.accepts(u, Command::AttackGround(u.pos))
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
                    // E disembarks passengers and also releases building occupants.
                    Action::Command(Command::Unload) if u.building.is_some() => {
                        self.accepts(u, Command::Ungarrison)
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
            return "Select a unit first";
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
                "Unload on clear ground"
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
                    "Unload infantry first [E]"
                } else if self.controlled_selection().any(|u| u.dug_in) {
                    "Dug in · Exit [U]"
                } else if self.controlled_selection().any(|u| u.building.is_some()) {
                    "Exit the building first [U]"
                } else {
                    "Needs dismounted INF"
                }
            }
            Action::Command(Command::Sell) => "Empty unarmed transport only",
            Action::Command(Command::Evacuate) => "Needs an active plane",
            Action::Mode(Mode::AttackGround) => "No ground weapon",
            Action::Mode(Mode::UnloadAt) => "Load troops first",
            Action::Mode(_) if self.controlled_selection().all(|u| u.building.is_some()) => {
                "Exit the building first"
            }
            Action::Mode(Mode::Garrison) => "Needs troops on foot",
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
