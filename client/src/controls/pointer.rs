//! Defer terrain orders until release so drawing a line never first sends
//! the entire selection to its origin. Route minimap clicks independently.
use super::*;

pub(super) struct Stroke {
    start: Vec2,
    path: Vec<Vec2>,
    queued: bool,
}

impl Stroke {
    fn sample(&mut self, screen: Vec2, p: Vec2) {
        if (self.path.len() > 1 || self.start.distance(screen) > 5.)
            && self.path.last().unwrap().distance(p) >= 3.
        {
            self.path.push(p);
        }
    }

    fn length(&self) -> f32 {
        if self.queued {
            return 0.;
        }
        self.path.windows(2).map(|s| s[0].distance(s[1])).sum()
    }

    /// Split a curved stroke by distance travelled. A lone unit goes to
    /// the midpoint. Short strokes keep the normal point formation.
    fn slots(&self, count: usize) -> Vec<Vec2> {
        if count == 0 || self.queued || self.path.len() < 2 {
            return vec![];
        }
        let length = self.length();
        if length < 5. {
            return vec![];
        }
        let mut start = 0.;
        let mut result = Vec::with_capacity(count);
        for pair in self.path.windows(2) {
            let step = pair[0].distance(pair[1]);
            while result.len() < count {
                let distance = if count == 1 {
                    length * 0.5
                } else {
                    result.len() as f32 / (count - 1) as f32 * length
                };
                if distance > start + step {
                    break;
                }
                result.push(pair[0].lerp(pair[1], (distance - start) / step));
            }
            start += step;
        }
        result
    }
}

impl Game {
    pub(crate) fn cancel_pointer(&mut self) {
        self.drag = None;
        self.gestures.stroke = None;
    }

    pub(crate) fn formation_preview(&self) -> Vec<(u32, Point)> {
        let Some(stroke) = &self.gestures.stroke else {
            return Vec::new();
        };
        if self.mode == Mode::Garrison {
            return Vec::new();
        }
        self.selected
            .iter()
            .copied()
            .zip(stroke.slots(self.selected.len()))
            .filter_map(|(id, p)| {
                let u = self.unit(id)?;
                if u.building.is_some()
                    || u.routing
                    || u.returning
                    || p.abs().max_element() > self.map().size * 0.5
                {
                    return None;
                }
                let dest = if matches!(catalog().units[u.kind].category.as_str(), "AIR" | "HEL") {
                    p.into()
                } else {
                    self.map().nearby_ground(p.into())?
                };
                Some((id, dest))
            })
            .collect()
    }

    fn release_formation(&mut self) {
        let slots = self.formation_preview();
        self.cancel_pointer();
        if slots.is_empty() {
            self.message("Draw over clear ground for a formation.");
            return;
        }
        let movement = self.mode.travel();
        if self.order(Order::Formation { movement, slots }) {
            self.history
                .first_order
                .get_or_insert(self.state().tick / HZ);
        } else {
            self.message("No selected unit can move to this formation.");
        }
        self.clear_task();
    }

    fn select_at(&mut self, point: Vec2, tag: Option<u32>, shift: bool) {
        let old = self.gestures.click.take();
        self.gestures.cycle.clear();
        let own = |u: &Unit| u.alive() && u.owner == self.team() && u.mounted.is_none();
        let contact = tag
            .or_else(|| self.waypoint(point))
            .and_then(|id| self.unit(id))
            .filter(|u| own(u));
        let mut ids = Vec::new();
        if let Some(unit) = contact {
            let id = unit.id;
            if !shift && old.is_some_and(|(last, t)| last == id && self.gestures.now - t < 0.3) {
                ids.extend(
                    self.state()
                        .units
                        .iter()
                        .filter(|u| own(u) && u.kind == unit.kind)
                        .map(|u| u.id),
                );
            } else {
                ids.push(id);
                if !shift {
                    self.gestures.click = Some((id, self.gestures.now));
                }
            }
        } else if let Some(site) = self.building_target(self.ground(point)) {
            ids.extend(
                self.state()
                    .units
                    .iter()
                    .filter(|u| own(u) && u.building == Some(site))
                    .map(|u| u.id),
            );
        }
        if shift {
            for id in ids {
                if self.selected.contains(&id) {
                    self.selected.retain(|&n| n != id);
                } else {
                    self.selected.push(id);
                }
            }
        } else {
            self.selected = ids;
        }
    }

    fn select_rect(&mut self, area: Rect, shift: bool) {
        let mut ids = self
            .state()
            .units
            .iter()
            .filter(|u| {
                let pos = self.displayed.get(&u.id).copied().unwrap_or(u.pos.into());
                u.alive()
                    && u.owner == self.team()
                    && u.mounted.is_none()
                    && area.contains(field::unit_anchor(self, u, pos.into()))
            })
            .map(|u| u.id)
            .collect::<Vec<_>>();
        if ids.is_empty() {
            return;
        }
        if shift {
            ids.extend(&self.selected);
            ids.sort_unstable();
            ids.dedup();
        }
        self.gestures.cycle.clear();
        self.selected = ids;
    }

    fn hit(&self, p: Vec2) -> Option<Action> {
        hud::layout(self)
            .iter()
            .rev()
            .find(|i| i.action.is_some() && i.rect.contains(p))
            .and_then(|i| i.action)
    }

    fn context_order(&mut self, p: Vec2, hit: Option<Action>, shift: bool) {
        match hit {
            Some(Action::Target(pos) | Action::Focus(pos)) => self.target(pos, shift, None),
            Some(Action::Select(id)) => {
                if let Some(unit) = self.unit(id) {
                    self.target(unit.pos, shift, Some(id));
                }
            }
            None => self.target(self.ground(p), shift, self.waypoint(p)),
            _ => {}
        }
    }

    pub(super) fn pointer(
        &mut self,
        buttons: &ButtonInput<MouseButton>,
        shift: bool,
    ) -> Option<Action> {
        use MouseButton::{Left, Right};
        let Some(p) = self.cursor else {
            self.cancel_pointer();
            return None;
        };
        let active = self.can_order();
        if !active {
            self.cancel_pointer();
        }
        let right = buttons.just_pressed(Right);
        let left = buttons.just_pressed(Left);
        if active && right && self.placing() {
            self.clear_task();
            return None;
        }
        let field = active && !hud::panel_at(self, p);
        if field && right && !self.selected.is_empty() {
            self.drag = None;
            self.gestures.stroke = Some(Stroke {
                start: p,
                path: vec![self.ground(p).into()],
                queued: shift,
            });
        }
        if self.gestures.stroke.is_some() {
            if !field || !(buttons.pressed(Right) || buttons.just_released(Right)) {
                self.cancel_pointer();
                return None;
            }
            let pos = self.ground(p);
            let stroke = self.gestures.stroke.as_mut().unwrap();
            stroke.queued = shift;
            stroke.sample(p, pos.into());
            if buttons.just_released(Right) {
                if self.mode != Mode::Garrison && stroke.length() >= 5. {
                    self.release_formation();
                } else {
                    self.cancel_pointer();
                    self.context_order(p, self.hit(p), shift);
                }
            }
            return None;
        }
        if left {
            let hit = self.hit(p);
            if let Some(a) = hit
                && !matches!(a, Action::Select(_) | Action::Target(_))
            {
                return Some(a);
            }
            if field {
                if self.placing()
                    || self.mode != Mode::Move
                    || matches!(hit, Some(Action::Target(_)))
                {
                    self.context_order(p, hit, shift);
                    return None;
                }
                self.drag = Some(p);
            }
        }
        if buttons.just_released(Left)
            && let Some(start) = self.drag.take()
        {
            if start.distance(p) > 5. {
                self.select_rect(Rect::from_corners(start, p), shift);
            } else if field {
                let tag = if let Some(Action::Select(id)) = self.hit(p) {
                    Some(id)
                } else {
                    None
                };
                self.select_at(p, tag, shift);
            }
            return None;
        }

        if !(left || right)
            || !self.field_open()
            || self.confirm
            || self.options
            || self.guide.is_some()
        {
            return None;
        }
        let mini = hud::mini(self);
        if mini.contains(p) {
            let pos = ((p - mini.center()) / mini.width() * self.map().size).to_array();
            if left {
                return Some(Action::Focus(pos));
            }
            if active {
                self.target(pos, shift, None);
            }
        }
        None
    }
}
