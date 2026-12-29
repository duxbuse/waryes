//! Defer terrain orders until release so drawing a line never first sends
//! the entire selection to its origin. Route minimap clicks independently.
use super::*;

const CONTACT_LOST: &str = "Contact lost. Order cancelled.";

#[test]
fn mixed_shoreline_preview_matches_delivery_in_both_directions() {
    for tank_first in [true, false] {
        for water_first in [true, false] {
            let mut g = Game {
                board: 3,
                ..default()
            };
            g.launch(Room::Practice);
            g.perform(Action::Starter);
            g.perform(Action::Vote);
            let unit = |category| {
                g.state()
                    .units
                    .iter()
                    .find(|u| {
                        u.owner == 0 && u.present() && catalog().units[u.kind].category == category
                    })
                    .unwrap()
                    .id
            };
            let (tank, helicopter) = (unit("TNK"), unit("HEL"));
            g.selected = if tank_first {
                vec![tank, helicopter]
            } else {
                vec![helicopter, tank]
            };
            g.zoom = g.zoom_for_width(38000.);
            g.focus_point(g.atlas_position(0., 1.5));
            let water = g.atlas_position(0., 7.);
            let bridge = g.atlas_position(0., -4.);
            assert!(g.map().nearby_ground(water).is_none() && g.map().walkable(bridge));
            let (a, b) = if water_first {
                (water, bridge)
            } else {
                (bridge, water)
            };
            let mut mouse = ButtonInput::default();
            mouse.press(MouseButton::Right);
            g.cursor = Some(g.project(a));
            g.pointer(&mouse, false);
            mouse.clear();
            g.cursor = Some(g.project(b));
            g.pointer(&mouse, false);
            let slots = g.formation_preview();
            assert_eq!(
                slots.len(),
                2,
                "tank_first={tank_first}, water_first={water_first}"
            );
            mouse.release(MouseButton::Right);
            g.pointer(&mouse, false);
            for (id, p) in slots {
                let expected = if id == tank { bridge } else { water };
                assert!(Vec2::from(p).distance(expected.into()) < 0.1);
                assert_eq!(g.unit(id).unwrap().orders, [Command::Move(p)]);
            }
        }
    }
}

#[test]
fn drawing_from_either_end_preserves_flanks_and_distributes_only_mobile_units() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.view.state.phase = Phase::Playing;
    g.zoom = g.zoom_for_width(300.);
    g.focus_point([-8020., 0.]);
    let kind = catalog()
        .units
        .iter()
        .position(|k| k.id == "sdf_bastion_mbt")
        .unwrap();
    g.view.state.units = [-40., 40., 0.]
        .into_iter()
        .enumerate()
        .map(|(i, z)| Unit {
            id: i as u32 + 1,
            pos: [-8060., z],
            kind,
            hp: 10.,
            routing: i == 2,
            ..default()
        })
        .collect();
    g.selected = vec![1, 2, 3];
    for sign in [1., -1.] {
        let mut buttons = ButtonInput::default();
        buttons.press(MouseButton::Right);
        g.cursor = Some(g.project([-8010., 40. * sign]));
        g.pointer(&buttons, false);
        buttons.clear();
        g.cursor = Some(g.project([-8010., -40. * sign]));
        g.pointer(&buttons, false);
        let line = g.formation_preview();
        assert_eq!(line.len(), 2);
        assert!(line[0].1[1] < -35. && line[1].1[1] > 35., "{line:?}");
        g.cancel_pointer();
    }
}

pub(super) struct Stroke {
    start: Vec2,
    pressed_unit: Option<u32>,
    undeploy: Option<u32>,
    path: Vec<Vec2>,
    queued: bool,
    intent: Result<Command, &'static str>,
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
        self.path.windows(2).map(|s| s[0].distance(s[1])).sum()
    }

    /// Split a curved stroke by distance travelled. A lone unit goes to
    /// the midpoint. Short strokes keep the normal point formation.
    fn slots(&self, count: usize) -> Vec<Vec2> {
        if count == 0 || self.path.len() < 2 {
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
        self.gestures.before_drag.clear();
        self.gestures.deployment_pick = None;
        self.gestures.supply_click = None;
        self.gestures.dragging_box = false;
        self.gestures.additive_drag = false;
        self.gestures.ui_press = None;
        self.gestures.stroke = None;
    }

    pub(crate) fn order_in_progress(&self) -> bool {
        self.gestures.stroke.is_some()
    }

    // A plain drag starting on one of our deployed units moves that purchase.
    // Empty ground and Shift-drags still start a selection box.
    pub(crate) fn deployment_drag(&self) -> Option<Vec2> {
        let id = self.gestures.deployment_pick?;
        let p = self.cursor?;
        (self.state().phase == Phase::Lobby
            && self.selected == [id]
            && !self.gestures.additive_drag
            && !self.gestures.dragging_box
            && self.drag?.distance(p) > 5.)
            .then_some(p)
    }

    pub(crate) fn selection_box(&self) -> Option<Rect> {
        let (a, b) = (self.drag?, self.cursor?);
        if self.deployment_drag().is_some() {
            return None;
        }
        // Once a drag starts, shrinking the box back to the origin must
        // still update the selection instead of turning it into a click.
        (self.gestures.dragging_box || a.distance(b) > 5.).then(|| Rect::from_corners(a, b))
    }

    // A ground unit or helicopter uses the press as its destination and
    // the release as a direction. Digging crews retain the wall gesture.
    fn facing_unit(&self) -> Option<&Unit> {
        if self.selected.len() != 1 || !matches!(self.mode, Mode::Move | Mode::Fast | Mode::Reverse)
        {
            return None;
        }
        self.controlled_selection().next().filter(|u| {
            u.can_take_waypoint() && !u.plane() && u.orders.first() != Some(&Command::DigIn)
        })
    }

    pub(crate) fn facing_preview(&self) -> Option<FacingDrag> {
        let stroke = self.gestures.stroke.as_ref()?;
        let cursor = self.cursor?;
        if cursor.distance(stroke.start) <= 5. {
            return None;
        }
        let u = self.facing_unit()?;
        let start = stroke.path[0];
        let direction = (Vec2::from(self.ground(cursor)) - start).try_normalize()?;
        let in_place = stroke.pressed_unit == Some(u.id);
        let origin = if in_place {
            u.pos
        } else if u.can_fly() {
            start.to_array()
        } else {
            self.map()
                .nearby_ground(start.to_array())
                .unwrap_or(start.to_array())
        };
        Some(FacingDrag {
            id: u.id,
            origin,
            direction,
            in_place,
            queued: stroke.queued,
        })
    }

    fn draws_formation(&self) -> bool {
        matches!(self.mode, Mode::Move | Mode::Fast | Mode::Reverse)
            && self
                .gestures
                .stroke
                .as_ref()
                .is_some_and(|s| s.length() >= 5.)
            && self.facing_unit().is_none()
    }

    pub(crate) fn wall_direction(&self) -> Option<Vec2> {
        if !self.draws_formation()
            || !self
                .controlled_selection()
                .any(|u| u.orders.first() == Some(&Command::DigIn))
        {
            return None;
        }
        let start = self.gestures.stroke.as_ref()?.path[0];
        (Vec2::from(self.ground(self.cursor?)) - start).try_normalize()
    }

    pub(crate) fn order_preview(&self) -> Option<(Vec2, bool)> {
        if let Some(p) = self.deployment_drag() {
            return (!hud::panel_at(self, p)).then_some((p, false));
        }
        let stroke = self.gestures.stroke.as_ref()?;
        let p = self.cursor?;
        if let Some(drag) = self.facing_preview() {
            return Some((self.project(drag.origin), drag.queued));
        }
        if self.draws_formation() && self.wall_direction().is_none() {
            return None;
        }
        let point = match stroke.intent {
            Ok(Command::Attack(id) | Command::Mount(id) | Command::Resupply(id)) => self
                .unit(id)
                .filter(|u| u.present())
                .map(|u| {
                    let pos = field::miniature_position(self, u);
                    field::unit_anchor(self, u, pos.into())
                })
                .unwrap_or(p),
            _ => p,
        };
        Some((point, stroke.queued || self.gestures.queue_fire))
    }

    fn held_intent(&self) -> Result<Command, &'static str> {
        if let Some(p) = self.deployment_drag() {
            return self.reposition_command(self.ground(p));
        }
        let stroke = self.gestures.stroke.as_ref().ok_or("Order cancelled.")?;
        let intent = stroke.intent?;
        if let Command::Attack(id) | Command::Mount(id) | Command::Resupply(id) = intent
            && !self.unit(id).is_some_and(Unit::present)
        {
            return Err(CONTACT_LOST);
        }
        Ok(intent)
    }

    pub(crate) fn fire_queued(&self) -> bool {
        self.gestures.queue_fire
            || self.gestures.queue_held
            || self
                .gestures
                .stroke
                .as_ref()
                .is_some_and(|stroke| stroke.queued)
    }

    pub(crate) fn firing_weapons(
        &self,
        queued: bool,
    ) -> impl Iterator<Item = (&Unit, Point, &isle_rules::catalog::Weapon)> {
        self.ground_weapons(queued)
            .filter_map(|(crew, origin, w, ammo)| (ammo > 0).then_some((crew, origin, w)))
    }

    // A gun may still be hitching or resupplying when its next target is picked.
    pub(crate) fn ground_weapons(
        &self,
        queued: bool,
    ) -> impl Iterator<Item = (&Unit, Point, &isle_rules::catalog::Weapon, u32)> {
        self.controlled_selection()
            .filter(|u| u.present() && !u.routing && !u.returning)
            .flat_map(move |u| {
                let mover = self.state().formation_mover(u.id, queued).unwrap_or(u);
                let crew = self.state().unloading_shooter(mover).unwrap_or(u);
                let plan = self.state().after_resupply(crew, queued);
                let origin = plan.as_ref().unwrap_or(mover).firing_position(queued);
                catalog().units[crew.kind]
                    .weapons
                    .iter()
                    .enumerate()
                    .filter_map(move |(slot, w)| {
                        let ammo = *plan.as_ref().unwrap_or(crew).ammo.get(slot)?;
                        let eligible = match self.mode {
                            Mode::SmokeShell => w.smoke.is_some(),
                            Mode::AttackGround if crew.is_battery() => slot == 0,
                            _ => true,
                        };
                        (eligible && w.ground).then_some((crew, origin, w, ammo))
                    })
            })
    }

    pub(super) fn artillery_preview(&self) -> Option<ArtilleryPreview> {
        let p = self.cursor?;
        if !self.can_order()
            || self.state().phase != Phase::Playing
            || self.placing()
            || self.drag.is_some()
            || self.draws_formation()
            || self.facing_preview().is_some()
            || hud::panel_at(self, p)
            || hud::show_at(self, p)
        {
            return None;
        }
        let mut guns = self
            .firing_weapons(self.fire_queued())
            .filter_map(|(u, origin, w)| Some((u, origin, w, w.artillery?)))
            .peekable();
        // Avoid picking the battlefield on every frame for ordinary selections.
        guns.peek()?;
        let intent = if self.order_in_progress() {
            self.held_intent()
        } else {
            self.click_intent(p)
        }
        .ok()?;
        let (aim, target) = match intent {
            Command::AttackGround(p) | Command::SmokeShell(p) => (p, None),
            Command::AttackBuilding(id) => (self.state().building(id)?.pos, None),
            Command::Attack(id) => {
                let unit = self.unit(id).filter(|u| u.present() && !u.airborne())?;
                (unit.pos, Some(unit))
            }
            _ => return None,
        };
        let guided = self.state().recon_guides(self.team(), aim);
        // All guns share an aim point. The widest spread encloses the entire salvo.
        let radius = guns
            .filter_map(|(u, origin, w, profile)| {
                let d = Vec2::from(origin).distance(aim.into());
                ((!matches!(intent, Command::SmokeShell(_)) || w.smoke.is_some())
                    && w.in_ground_range(d)
                    && target.is_none_or(|t| w.can_penetrate(u, t)))
                .then(|| profile.spread(d / w.range, guided))
            })
            .max_by(f32::total_cmp)?;
        let center = target
            .and_then(|u| self.displayed.get(&u.id))
            .map_or(aim, |p| p.to_array());
        Some(ArtilleryPreview {
            center,
            radius,
            guided,
        })
    }

    pub(crate) fn order_caption(&self) -> (&'static str, bool) {
        if let Some(stroke) = &self.gestures.stroke {
            if stroke.undeploy.is_some() {
                return ("Undeploy", true);
            }
            if let Some(u) = self.facing_unit()
                && stroke.pressed_unit == Some(u.id)
            {
                let caption = if catalog().units[u.kind].wheeled() {
                    "Drive to turn"
                } else {
                    "Turn in place"
                };
                return (caption, true);
            }
        }
        if let Some(drag) = self.facing_preview() {
            if !self.eligible_command(drag.id, Command::Move(drag.origin)) {
                return ("Blocked destination", false);
            }
            return (
                match self.mode {
                    Mode::Fast => "Fast move and face",
                    Mode::Reverse => "Reverse and face",
                    _ => "Move and face",
                },
                true,
            );
        }
        if self.wall_direction().is_some() {
            return ("Face wall", true);
        }
        let label = match self.held_intent() {
            Ok(Command::AttackGround(_)) => "Fire on ground",
            Ok(Command::SmokeShell(_)) => "Smoke shell",
            Ok(Command::SmokeGrenade(_)) => "Smoke grenade",
            Ok(Command::UnloadAt(_)) => "Fast move and unload",
            Ok(Command::Reposition(_)) => "Redeploy",
            Ok(Command::Attack(id))
                if self.unit(id).is_some_and(|t| t.vehicle_target())
                    && self.controlled_selection().any(|u| u.sticky_ammo() > 0) =>
            {
                "Plant sticky"
            }
            Ok(Command::Attack(id))
                if self.unit(id).is_some_and(|t| t.building.is_some())
                    && self
                        .controlled_selection()
                        .any(|u| catalog().units[u.kind].jump_pack()) =>
            {
                "Breach roof"
            }
            Ok(Command::Attack(id))
                if self.unit(id).is_some_and(Unit::infantry_target)
                    && self
                        .controlled_selection()
                        .any(|u| catalog().units[u.kind].melee()) =>
            {
                "Close assault"
            }
            Ok(Command::Attack(_)) => "Attack",
            Ok(Command::AttackBuilding(_)) => "Attack building",
            Ok(Command::Mount(_))
                if self
                    .controlled_selection()
                    .any(|u| catalog().units[u.kind].towed()) =>
            {
                "Hitch gun"
            }
            Ok(Command::Mount(_)) => "Board",
            Ok(Command::Resupply(_)) if self.fire_queued() => "Queue resupply",
            Ok(Command::Resupply(_)) => "Resupply",
            Err("Out of supply") => return ("Out of supply", false),
            Ok(Command::Garrison(_))
                if self
                    .controlled_selection()
                    .any(|u| catalog().units[u.kind].jump_pack()) =>
            {
                "Jump into cover"
            }
            Ok(Command::Garrison(_)) => "Occupy",
            Ok(Command::Fast(_))
                if self
                    .controlled_selection()
                    .any(|u| catalog().units[u.kind].jump_pack()) =>
            {
                "Fast move · auto jump"
            }
            Ok(Command::Fast(_))
                if self
                    .controlled_selection()
                    .any(|u| catalog().units[u.kind].assault_bike()) =>
            {
                "Fast move · slash through"
            }
            Ok(Command::Move(_)) => "Move",
            Ok(Command::Reverse(_)) => "Reverse",
            Ok(Command::Fast(_)) => "Fast move",
            Err(CONTACT_LOST) => return ("Contact lost", false),
            Err("Inside minimum range") => return ("Inside minimum range", false),
            _ => return ("Blocked", false),
        };
        (label, true)
    }

    fn field_unit(&self, p: Vec2) -> Option<u32> {
        match hud::hit(self, p) {
            Some(Action::Select(id)) => Some(id),
            None => self.waypoint(p),
            _ => None,
        }
    }

    pub(crate) fn can_undeploy(&self, id: u32) -> bool {
        !self.gestures.queue_held
            && self.state().phase == Phase::Lobby
            && !self.choosing_destination()
            && self.eligible_command(id, Command::Sell)
    }

    // Hover already has the topmost HUD hit. Reuse it instead of laying out
    // all the markers again just to resolve the same click.
    pub(crate) fn pointer_target(
        &self,
        p: Vec2,
        hit: Option<Action>,
    ) -> Result<(Point, Option<u32>), &'static str> {
        match hit {
            Some(Action::Target(pos)) => Ok((pos, None)),
            Some(Action::Select(id)) => Ok((self.unit(id).ok_or(CONTACT_LOST)?.pos, Some(id))),
            None | Some(Action::Station(_)) => Ok((self.ground(p), self.waypoint(p))),
            _ => Err("Order cancelled."),
        }
    }

    /// Check the resolved point order against the filtered view, including
    /// crews planning their next shot before the transport drops them off.
    pub(crate) fn can_issue_point(&self, action: Command) -> bool {
        let queued = self.fire_queued();
        let state = self.state();
        self.controlled_selection().any(|u| match action {
            // point_command already accounts for blocked endpoints that
            // the host will snap to the nearest clear ground.
            Command::Move(_) | Command::Fast(_) | Command::Reverse(_) => u.can_take_waypoint(),
            Command::AttackGround(p) if queued => {
                let carrier = state.formation_mover(u.id, true).unwrap_or(u);
                if state.unloading_shooter(carrier).is_some() {
                    state.may_order_in_plan(carrier, Command::FireAfterUnload(p), true)
                } else {
                    state.may_order_in_plan(u, action, true)
                }
            }
            Command::UnloadAt(p) => {
                let carrier = state.formation_mover(u.id, queued).unwrap_or(u);
                let destination = self.map().nearby_ground(p).unwrap_or(p);
                state.may_order_in_plan(carrier, Command::UnloadAt(destination), queued)
            }
            _ => state.may_order_in_plan(u, action, queued),
        })
    }

    fn click_intent(&self, p: Vec2) -> Result<Command, &'static str> {
        let (pos, contact) = self.pointer_target(p, hud::hit(self, p))?;
        self.point_command(pos, contact)
    }

    pub(crate) fn formation_preview(&self) -> Vec<(u32, Point)> {
        let Some(stroke) = &self.gestures.stroke else {
            return Vec::new();
        };
        if !self.draws_formation() || self.wall_direction().is_some() {
            return Vec::new();
        }
        // Ineligible units must not reserve gaps along the drawn line.
        // The truck and its crew share a slot, including during pickup.
        let mut seen = HashSet::new();
        let mobile: Vec<_> = self
            .selected
            .iter()
            .filter_map(|&id| self.state().formation_mover(id, stroke.queued))
            .filter(|u| u.owner == self.team() && u.can_take_waypoint() && seen.insert(u.id))
            .collect();
        // Reserve land for ground units before matching flanks. A flyer
        // can also use a spare land slot at the exact cursor position.
        let mut land = Vec::new();
        let mut over_water = Vec::new();
        for p in stroke.slots(mobile.len()) {
            if p.abs().max_element() > self.map().size * 0.5 {
                continue;
            }
            let point = p.to_array();
            if let Some(ground) = self.map().nearby_ground(point) {
                land.push((ground, point));
            } else {
                over_water.push(point);
            }
        }
        let ground_count = mobile.iter().filter(|u| !u.can_fly()).count();
        let (reserved, spare) = land.split_at(ground_count.min(land.len()));
        let mut ground = reserved.iter().map(|&(p, _)| p);
        let mut air = over_water.into_iter().chain(spare.iter().map(|&(_, p)| p));
        let mut slots: Vec<_> = mobile
            .into_iter()
            .filter_map(|u| {
                let dest = if u.can_fly() {
                    air.next()?
                } else {
                    ground.next()?
                };
                Some((u.id, dest))
            })
            .collect();
        self.state().align_line(&mut slots, stroke.queued);
        slots
    }

    fn release_formation(&mut self, queue: bool) {
        let slots = self.formation_preview();
        self.cancel_pointer();
        if slots.is_empty() {
            self.order_feedback
                .reject(self.cursor.map(|p| self.ground(p)));
            self.message("No clear ground for formation.");
            return;
        }
        let movement = self.mode.travel();
        if !self.order(Order::Formation {
            movement,
            slots,
            queue,
        }) {
            self.message("No selected unit can move to this formation.");
        }
        self.finish_target(queue);
    }

    fn select_at(&mut self, point: Vec2, tag: Option<u32>, shift: bool) {
        self.manual_selection();
        let old = self.gestures.click.take();
        self.gestures.cycle.clear();
        let own =
            |u: &Unit| u.alive() && u.owner == self.team() && u.mounted.is_none() && !u.train();
        let contact = tag
            .or_else(|| self.waypoint(point))
            .and_then(|id| self.unit(id))
            .filter(|u| u.present());
        let mut ids = Vec::new();
        if let Some(unit) = contact {
            let id = unit.id;
            if !own(unit) {
                // Shift only changes the player's command group.
                if !shift {
                    self.select_at_id(id);
                }
                return;
            }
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
            // Occupied buildings follow their selected squads as they enter or leave.
            if !shift && ids.is_empty() {
                self.selected_building = Some(site);
            }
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
        self.manual_selection();
        let mut ids = self
            .state()
            .units
            .iter()
            .filter(|u| {
                let pos = field::miniature_position(self, u);
                u.alive()
                    && u.owner == self.team()
                    && u.mounted.is_none()
                    && !u.train()
                    && area.contains(field::unit_anchor(self, u, pos.into()))
            })
            .map(|u| u.id)
            .collect::<Vec<_>>();
        if shift || ids.is_empty() {
            // Merge from the pre-press selection each frame. Units that
            // leave a shrinking box must also leave its preview.
            ids.extend(self.gestures.before_drag.iter().copied().filter(|&id| {
                self.unit(id)
                    .is_some_and(|u| u.owner == self.team() && u.present())
            }));
            ids.sort_unstable();
            ids.dedup();
        }
        self.gestures.click = None;
        self.gestures.cycle.clear();
        self.selected = ids;
    }

    fn context_order(&mut self, p: Vec2, hit: Option<Action>, shift: bool) {
        if let Ok((pos, contact)) = self.pointer_target(p, hit) {
            self.target(pos, shift, contact);
        }
    }

    pub(super) fn pointer(
        &mut self,
        buttons: &ButtonInput<MouseButton>,
        shift: bool,
    ) -> Option<Action> {
        use MouseButton::{Left, Right};
        self.gestures.queue_held = shift;
        let Some(p) = self.cursor else {
            self.cancel_pointer();
            return None;
        };
        let right = buttons.just_pressed(Right);
        if let Some(pressed) = self.gestures.ui_press {
            if pressed.action == Action::Scrub {
                let released = buttons.just_released(Left);
                if right || released || !buttons.pressed(Left) {
                    self.gestures.ui_press = None;
                }
                return (!right && (released || buttons.pressed(Left))).then_some(Action::Scrub);
            }
            if right || buttons.just_released(Left) || !buttons.pressed(Left) {
                self.gestures.ui_press = None;
                if !right
                    && buttons.just_released(Left)
                    && let Action::Armoury(Edit::Choice(i)) = pressed.action
                    && hud::armoury::deck_drop(self, p)
                {
                    return Some(Action::Armoury(Edit::DropCard(i)));
                }
                if !right && buttons.just_released(Left) && hud::target_at(self, p) == Some(pressed)
                {
                    return Some(pressed.action);
                }
            }
            return None;
        }
        let active = self.can_order();
        if !active {
            self.cancel_pointer();
        }
        let left = buttons.just_pressed(Left);
        if active && right && self.placing() {
            self.clear_task();
            self.airwing = false;
            return None;
        }
        let field = active && !hud::panel_at(self, p);
        if self.airwing && field && buttons.just_pressed(Left) {
            self.target(self.ground(p), false, None);
            return None;
        }
        // Show is a camera shortcut, even when it appears or changes under a
        // held pointer. Never start or commit a terrain order on that button.
        if field && (right || buttons.just_released(Right)) && hud::show_at(self, p) {
            self.cancel_pointer();
            return None;
        }
        if field && right {
            self.cancel_pointer();
            let pressed_unit = self.field_unit(p);
            let undeploy = pressed_unit.filter(|&id| self.can_undeploy(id));
            if self.selected.is_empty() && undeploy.is_none() {
                return None;
            }
            self.gestures.stroke = Some(Stroke {
                start: p,
                pressed_unit,
                undeploy,
                path: vec![self.ground(p).into()],
                queued: shift,
                intent: self.click_intent(p),
            });
        }
        if self.gestures.stroke.is_some() {
            if !field || !(buttons.pressed(Right) || buttons.just_released(Right)) {
                self.cancel_pointer();
                return None;
            }
            let pos = self.ground(p);
            let single = self.facing_unit().is_some();
            let stroke = self.gestures.stroke.as_mut().unwrap();
            stroke.queued |= shift;
            // A drag still sets facing or formation. Once it starts, returning
            // to the original point must never turn it back into a refund.
            if stroke.queued || stroke.start.distance(p) > 5. {
                stroke.undeploy = None;
            }
            if let Some(id) = stroke.undeploy {
                if buttons.just_released(Right) {
                    self.cancel_pointer();
                    // A refund belongs to the clicked purchase, even with a
                    // different group selected. Recheck before sending Sell.
                    if self.can_undeploy(id)
                        && self.field_unit(p) == Some(id)
                        && !self.order(Order::Command {
                            ids: vec![id],
                            action: Command::Sell,
                            queue: false,
                        })
                    {
                        self.message("Could not undeploy that unit.");
                    }
                }
                return None;
            }
            if self.selected.is_empty() {
                self.cancel_pointer();
                return None;
            }
            if !single {
                stroke.sample(p, pos.into());
            }
            let queued = stroke.queued;
            if let Some(drag) = self.facing_preview() {
                if buttons.just_released(Right) {
                    let heading = drag.direction.to_angle();
                    self.cancel_pointer();
                    let order = if drag.in_place {
                        Order::Command {
                            ids: vec![drag.id],
                            action: Command::Face(isle_rules::Facing::Heading(heading)),
                            queue: queued,
                        }
                    } else {
                        Order::MoveFacing {
                            id: drag.id,
                            movement: self.mode.travel(),
                            dest: drag.origin,
                            heading,
                            queue: queued,
                        }
                    };
                    self.issue_selection(order);
                }
                return None;
            }
            let formation = self.draws_formation();
            if buttons.just_released(Right)
                && let Some(dir) = self.wall_direction()
            {
                self.cancel_pointer();
                self.issue_selection(Order::Command {
                    ids: self.selected.clone(),
                    action: Command::FaceDefense(dir.to_angle()),
                    queue: false,
                });
                return None;
            }
            let stroke = self.gestures.stroke.as_ref().unwrap();
            // Targeting modes still aim at the new endpoint. A click
            // stays locked even if another unit passes under the pointer.
            if !formation && stroke.start.distance(p) > 5. {
                let intent = self.click_intent(p);
                let stroke = self.gestures.stroke.as_mut().unwrap();
                stroke.intent = intent;
                stroke.start = p;
            }
            if buttons.just_released(Right) {
                if formation {
                    self.release_formation(queued);
                } else {
                    let intent = self.held_intent();
                    self.cancel_pointer();
                    self.issue_point(intent, pos, queued);
                }
            }
            return None;
        }
        if left {
            let target = hud::target_at(self, p);
            let hit = target.map(|t| t.action);
            if let Some(control) = target
                && (!field || !matches!(control.action, Action::Select(_) | Action::Target(_)))
            {
                if control.action == Action::Scrub && !buttons.just_released(Left) {
                    self.gestures.ui_press = Some(control);
                }
                if control.confirm_on_release(active) && !buttons.just_released(Left) {
                    self.gestures.ui_press = Some(control);
                    return None;
                }
                return self.tactical_action(control.action, shift);
            }
            if field {
                if self.choosing_destination() || matches!(hit, Some(Action::Target(_))) {
                    self.context_order(p, hit, shift);
                    return None;
                }
                let tag = match hit {
                    Some(Action::Select(id)) => Some(id),
                    _ => None,
                };
                self.cancel_pointer();
                self.gestures.before_drag.clone_from(&self.selected);
                // Delay a Shift-click on a supply partner until release. A
                // drag from the same badge must still add a selection box.
                if shift
                    && let Some(id) = tag.or_else(|| self.waypoint(p))
                    && !self.selected.contains(&id)
                    && self
                        .unit(id)
                        .and_then(|u| self.supply_intent(u, true))
                        .is_some()
                {
                    self.gestures.supply_click = Some(id);
                } else {
                    self.select_at(p, tag, shift);
                    if !shift
                        && self.state().phase == Phase::Lobby
                        && let [id] = self.selected.as_slice()
                    {
                        self.gestures.deployment_pick = Some(*id);
                    }
                }
                self.drag = Some(p);
            }
        }
        if self.drag.is_some() {
            if !buttons.pressed(Left) && !buttons.just_released(Left) {
                self.cancel_pointer();
                return None;
            }
            self.gestures.additive_drag |= shift;
            if self.deployment_drag().is_some() {
                self.gestures.click = None;
                if buttons.just_released(Left) {
                    self.cancel_pointer();
                    if field {
                        let pos = self.ground(p);
                        self.issue_point(self.reposition_command(pos), pos, false);
                    }
                }
                return None;
            }
            if let Some(area) = self.selection_box() {
                self.gestures.supply_click = None;
                self.gestures.dragging_box = true;
                self.select_rect(area, self.gestures.additive_drag);
            }
            if buttons.just_released(Left) {
                let supply = self.gestures.supply_click;
                self.cancel_pointer();
                if field && let Some(id) = supply {
                    let intent = self
                        .unit(id)
                        .and_then(|u| self.supply_intent(u, true))
                        .unwrap_or(Err(CONTACT_LOST));
                    self.issue_point(intent, self.ground(p), true);
                }
            }
            return None;
        }

        if !(left || right)
            || !self.field_open()
            || self.confirm
            || self.options
            || self.airwing
            || self.guide.is_some()
        {
            return None;
        }
        if let Some(pos) = self.minimap_point(p) {
            if left {
                return Some(Action::Focus(pos));
            }
            if active {
                self.target(pos, shift, None);
            }
        }
        None
    }

    pub(super) fn minimap_point(&self, p: Vec2) -> Option<Point> {
        let mini = hud::mini(self);
        mini.contains(p)
            .then(|| ((p - mini.center()) / mini.width() * self.map().size).to_array())
    }
}

#[test]
fn click_and_drag_override_pending_purchase_selection() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Starter);
    let id = g.selected[0];
    g.selecting = Some(g.state().next_id);
    g.select_at(g.field_rect().center(), Some(id), false);
    assert_eq!(g.selected, [id]);
    assert_eq!(g.selecting, None);
    g.selecting = Some(g.state().next_id);
    g.select_rect(g.field_rect(), true);
    assert_eq!(g.selecting, None);
}

#[cfg(test)]
fn overlay_match() -> Game {
    let mut g = Game {
        board: 3,
        ..default()
    };
    g.launch(Room::Practice);
    g.perform(Action::Starter);
    g.perform(Action::Vote);
    g.selected = vec![
        g.state()
            .units
            .iter()
            .find(|u| u.owner == 0 && u.present() && catalog().units[u.kind].category == "TNK")
            .unwrap()
            .id,
    ];
    g.zoom = g.zoom_for_width(4200.);
    g.focus_point([-11800., 0.]);
    g
}

#[test]
fn right_click_keeps_a_moving_contact_or_cancels_if_lost() {
    for lost in [false, true] {
        let mut g = overlay_match();
        let actor = g.selected[0];
        let [x, z] = g.atlas_position(-16., 0.);
        let sim = g.sim.as_mut().unwrap();
        let tank = sim.units.iter_mut().find(|u| u.id == actor).unwrap();
        tank.pos = [x - 60., z];
        let mut target = tank.clone();
        let id = sim.next_id;
        sim.next_id += 1;
        target.id = id;
        target.team = 1;
        target.owner = 1;
        target.pos = [x, z];
        sim.units.push(target);
        g.sync();
        g.zoom = g.zoom_for_width(480.);
        g.focus_point([x, z]);
        let target = g.unit(id).unwrap();
        let point = field::unit_anchor(&g, target, target.pos);
        assert_eq!(g.waypoint(point), Some(id));
        let old = g.unit(actor).unwrap().orders.clone();
        let mut mouse = ButtonInput::default();
        g.cursor = Some(point);
        mouse.press(MouseButton::Right);
        g.pointer(&mouse, false);
        mouse.clear();
        let sim = g.sim.as_mut().unwrap();
        sim.units.last_mut().unwrap().pos = if lost {
            sim.map().entries[1][1]
        } else {
            [x + 60., z]
        };
        g.sync();
        assert_eq!(g.unit(id).is_none(), lost);
        assert_ne!(g.waypoint(point), Some(id));
        if lost {
            assert_eq!(g.order_caption(), ("Contact lost", false));
            assert_eq!(g.order_preview(), Some((point, false)));
        } else {
            assert_eq!(g.order_caption(), ("Attack", true));
            let target = g.unit(id).unwrap();
            assert_eq!(
                g.order_preview(),
                Some((field::unit_anchor(&g, target, target.pos), false))
            );
        }
        mouse.release(MouseButton::Right);
        g.pointer(&mouse, false);
        let orders = &g.unit(actor).unwrap().orders;
        if lost {
            assert_eq!(orders, &old);
            assert!(g.notice.contains("Contact lost"), "{}", g.notice);
        } else {
            assert_eq!(orders, &[Command::Attack(id)]);
        }
    }
}

#[test]
fn a_queued_tow_keeps_the_gun_selected_through_transport_and_deployment() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    let card = g
        .deck()
        .cards
        .iter()
        .position(|c| catalog().units[c.unit].id == "sdf_field_gun_bombast")
        .unwrap();
    let pos = g.map().entries[0][1];
    assert!(g.order(Order::Buy { card, pos }));
    g.perform(Action::Vote);
    let (gun, truck) = g
        .state()
        .units
        .iter()
        .find_map(|u| u.mounted.map(|id| (u.id, id)))
        .unwrap();
    assert!(g.unit(gun).unwrap().hitched());
    assert_ne!(g.unit(gun).unwrap().pos, g.unit(truck).unwrap().pos);
    let sim = g.sim.as_mut().unwrap();
    sim.units.retain(|u| u.owner == 0);
    sim.units.iter_mut().find(|u| u.id == truck).unwrap().pos = [-2200., 0.];
    g.sync();
    g.perform(Action::Select(truck));
    g.perform(Action::Command(Command::Unload));
    assert_eq!(g.selected, [gun]);
    let dest = [-1800., 0.];
    let aim = [-1000., 0.];
    let mut keys = ButtonInput::default();
    keys.press(KeyCode::KeyT);
    assert!(g.keyboard_action(&keys).is_none());
    assert!(g.mode == Mode::AttackGround);
    let building = g.map().buildings[0].pos;
    assert_eq!(
        g.point_command(building, None),
        Ok(Command::AttackGround(building))
    );
    g.target(aim, false, None);
    assert_eq!(
        g.point_command([-2200., 0.], Some(truck)),
        Ok(Command::Mount(truck))
    );
    keys.reset_all();
    keys.press(KeyCode::KeyF);
    assert!(g.keyboard_action(&keys).is_none());
    g.target(dest, true, None);
    assert!(g.notice.contains("Tow and deploy"), "{}", g.notice);
    assert_eq!(
        g.unit(gun).unwrap().orders,
        [
            Command::AttackGround(aim),
            Command::Mount(truck),
            Command::Fast(dest)
        ]
    );
    let mut towed = false;
    for _ in 0..90 {
        for _ in 0..HZ {
            g.sim.as_mut().unwrap().step();
        }
        g.sync_frame();
        if g.unit(gun).unwrap().hitched() {
            towed = true;
            assert_eq!(g.selected, [truck]);
        } else if towed {
            assert_eq!(g.selected, [gun]);
            return;
        }
    }
    panic!("gun did not redeploy");
}

#[test]
fn right_click_transport_shows_both_sides_of_pickup_and_reports_boarding() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    let mut deck = g.deck().clone();
    let card = deck
        .cards
        .iter()
        .position(|c| catalog().units[c.unit].id == "sdf_trooper")
        .unwrap();
    deck.cards[card].transport = catalog()
        .units
        .iter()
        .position(|u| u.id == "sdf_transport_truck");
    assert!(g.order(Order::Deck(deck)));
    let pos = g.map().entries[0][1];
    assert!(g.order(Order::Buy { card, pos }));
    g.perform(Action::Vote);
    let (squad, truck) = g
        .state()
        .units
        .iter()
        .find_map(|u| u.mounted.map(|carrier| (u.id, carrier)))
        .unwrap();
    g.perform(Action::Select(truck));
    g.perform(Action::Command(Command::Unload));
    let sim = g.sim.as_mut().unwrap();
    for (id, x) in [(truck, -2200.), (squad, -2110.)] {
        sim.units.iter_mut().find(|u| u.id == id).unwrap().pos = [x, 0.];
    }
    g.sync();
    assert_eq!(g.selected, [squad]);
    g.zoom = g.zoom_for_width(480.);
    g.focus_point([-2155., 0.]);
    g.cursor = Some(g.project(g.unit(truck).unwrap().pos));
    let mut mouse = ButtonInput::default();
    mouse.press(MouseButton::Right);
    g.pointer(&mouse, false);
    assert_eq!(g.order_caption(), ("Board", true));
    mouse.clear();
    mouse.release(MouseButton::Right);
    g.pointer(&mouse, false);
    let shows = |g: &Game, status: &str| hud::layout(g).iter().any(|item| item.caption() == status);
    assert_eq!(g.unit(squad).unwrap().orders, [Command::Mount(truck)]);
    assert!(shows(&g, "Boarding transport"));
    g.perform(Action::Select(truck));
    assert_eq!(g.unit(truck).unwrap().orders, [Command::Pickup(squad)]);
    assert!(shows(&g, "Picking up infantry"));
    g.selected = vec![truck, squad];
    // The truck starts at rest and the squad closes part of the 90 m gap.
    for _ in 0..8 * HZ {
        g.sim.as_mut().unwrap().step();
        g.sync_frame();
        if g.unit(squad).unwrap().mounted == Some(truck) {
            break;
        }
    }
    assert_eq!(g.unit(squad).unwrap().mounted, Some(truck));
    let pickup = g.unit(truck).unwrap().pos[0];
    assert!(pickup > -2200. && pickup < -2110.);
    assert_eq!(g.selected, [truck]);
    assert!(!shows(&g, "Picking up infantry"));
}

#[test]
fn shift_click_on_a_transport_badge_queues_boarding_even_when_it_moves() {
    let mut g = overlay_match();
    let (id, carrier) = g
        .state()
        .units
        .iter()
        .find_map(|u| u.mounted.map(|c| (u.id, c)))
        .unwrap();
    g.perform(Action::Select(carrier));
    g.perform(Action::Command(Command::Unload));
    let sim = g.sim.as_mut().unwrap();
    sim.units.iter_mut().find(|u| u.id == carrier).unwrap().pos = [-2300., 0.];
    sim.units.iter_mut().find(|u| u.id == id).unwrap().pos = [-2390., 0.];
    g.sync();
    g.perform(Action::Select(id));
    let goal = [-2365., 0.];
    g.target(goal, false, None);
    g.zoom = g.zoom_for_width(480.);
    g.focus_point([-2300., 0.]);
    let badge = hud::layout(&g)
        .into_iter()
        .find(|i| i.action == Some(Action::Select(carrier)))
        .unwrap();
    g.cursor = Some(badge.rect.center());
    let mut mouse = ButtonInput::default();
    mouse.press(MouseButton::Right);
    g.pointer(&mouse, true);
    mouse.clear();
    let sim = g.sim.as_mut().unwrap();
    sim.units.iter_mut().find(|u| u.id == carrier).unwrap().pos[0] += 80.;
    g.sync();
    assert_eq!(g.order_caption(), ("Board", true));
    mouse.release(MouseButton::Right);
    g.pointer(&mouse, false);
    assert_eq!(
        g.unit(id).unwrap().orders,
        [Command::Move(goal), Command::Mount(carrier)]
    );
}

#[test]
fn show_banner_cannot_redirect_a_terrain_order() {
    use MouseButton::{Left, Right};
    for queued in [false, true] {
        let mut g = overlay_match();
        let p = vec2(g.field_rect().center().x, 92.);
        g.cursor = Some(p);
        assert!(hud::hit(&g, p).is_none());
        let original = g.unit(g.selected[0]).unwrap().orders.clone();
        let mut mouse = ButtonInput::default();
        mouse.press(Right);
        g.pointer(&mouse, queued);
        assert!(g.order_in_progress());

        // The Show shortcut appears over the destination while the button is held.
        g.feedback.update(&g.view.state, g.team(), 0.);
        g.view.state.zones[5].owner = Some(g.team());
        g.feedback.update(&g.view.state, g.team(), 0.);
        let far = g.map().zones[5].pos;
        assert!(hud::hit(&g, p) == Some(Action::Focus(far)));
        mouse.clear();
        mouse.release(Right);
        g.pointer(&mouse, queued);
        assert!(!g.order_in_progress());
        assert_eq!(g.unit(g.selected[0]).unwrap().orders, original);

        mouse.clear();
        mouse.press(Left);
        assert!(g.pointer(&mouse, queued) == Some(Action::Focus(far)));
        mouse.release(Left);
        mouse.clear();
        mouse.press(Right);
        g.pointer(&mouse, queued);
        assert!(!g.order_in_progress());
        g.feedback.flag = None;
        assert!(hud::hit(&g, p).is_none());
        mouse.clear();
        mouse.release(Right);
        g.pointer(&mouse, queued);
        assert_eq!(g.unit(g.selected[0]).unwrap().orders, original);
    }
}

#[test]
fn terrain_objective_and_minimap_still_deliver_the_intended_order() {
    let mut g = overlay_match();
    let id = g.selected[0];
    let send = |g: &mut Game, cursor, intended| {
        let mut mouse = ButtonInput::default();
        g.cursor = Some(cursor);
        mouse.press(MouseButton::Right);
        g.pointer(&mouse, false);
        mouse.clear();
        mouse.release(MouseButton::Right);
        g.pointer(&mouse, false);
        let Some(Command::Move(actual)) = g.unit(id).unwrap().orders.first() else {
            panic!("expected a movement order");
        };
        assert!(Vec2::from(*actual).distance(intended) < 0.1);
    };
    let p = vec2(g.field_rect().center().x, 92.);
    let local = Vec2::from(g.ground(p));
    send(&mut g, p, local);

    let objective = g.map().zones[5].pos;
    g.focus_point(objective);
    g.feedback.update(&g.view.state, g.team(), 0.);
    g.view.state.zones[5].owner = Some(g.team());
    g.feedback.update(&g.view.state, g.team(), 0.);
    assert!(hud::show_at(&g, p));
    let button = hud::layout(&g)
        .into_iter()
        .find(|i| i.action == Some(Action::Target(objective)))
        .unwrap();
    send(&mut g, button.rect.center(), objective.into());

    let mini = hud::mini(&g);
    let pixel = mini.center() + local * mini.width() / g.map().size;
    send(&mut g, pixel, local);
}

#[test]
fn replay_scrub_preserves_playback_after_crossing_the_end() {
    for paused in [false, true] {
        for finish_at_end in [false, true] {
            let mut g = Game::default();
            g.launch(Room::Practice);
            g.view.state.phase = Phase::Playing;
            g.history(0.);
            g.view.state.tick = 40 * HZ;
            g.history(0.);
            g.view.connected = false;
            g.perform(Action::Replay);
            g.paused = paused;
            let mut mouse = ButtonInput::default();
            let bar = crate::replay::track(g.size);
            let end = bar.max + vec2(30., 0.);
            let scrub = |g: &mut Game, mouse: &ButtonInput<MouseButton>, p| {
                g.cursor = Some(p);
                assert!(g.pointer(mouse, false) == Some(Action::Scrub));
                g.perform(Action::Scrub);
            };
            mouse.press(MouseButton::Left);
            scrub(&mut g, &mouse, bar.center());
            assert_eq!(g.state().tick, 20 * HZ);
            mouse.clear();
            g.history(0.3);
            assert_eq!(g.state().tick, 20 * HZ, "playback advanced during a drag");
            scrub(&mut g, &mouse, bar.min + vec2(bar.width() * 0.25, 10.));
            assert_eq!(g.state().tick, 10 * HZ);
            scrub(&mut g, &mouse, end);
            assert!(g.history.at_end());
            mouse.release(MouseButton::Left);
            scrub(
                &mut g,
                &mouse,
                if finish_at_end { end } else { bar.center() },
            );
            assert!(g.gestures.ui_press.is_none());
            assert_eq!(g.paused, paused || finish_at_end);
            let tick = g.state().tick;
            g.history(0.25);
            assert_eq!(g.state().tick > tick, !paused && !finish_at_end);
        }
    }
}

#[test]
fn clicking_a_visible_enemy_shows_its_stats_until_contact_is_lost() {
    let mut g = overlay_match();
    let actor = g.selected[0];
    let sim = g.sim.as_mut().unwrap();
    let tank = sim.units.iter_mut().find(|u| u.id == actor).unwrap();
    tank.pos = [-2360., 0.];
    let mut enemy = tank.clone();
    let id = sim.next_id;
    sim.next_id += 1;
    enemy.id = id;
    enemy.team = 1;
    enemy.owner = 1;
    enemy.pos = [-2300., 0.];
    enemy.hp = 7.;
    sim.units.push(enemy);
    g.sync();
    g.zoom = g.zoom_for_width(480.);
    g.focus_point([-2300., 0.]);
    let target = g.unit(id).unwrap();
    assert!(target.ammo.is_empty());
    let point = field::unit_anchor(&g, target, target.pos);
    let mut mouse = ButtonInput::default();
    g.cursor = Some(point);
    mouse.press(MouseButton::Left);
    g.pointer(&mouse, false);
    let shows = |g: &Game, part: &str| hud::layout(g).iter().any(|i| i.caption().contains(part));
    assert!(shows(&g, "ENEMY"), "missing enemy stats");
    assert!(shows(&g, "7.0 /"));
    let items = hud::layout(&g);
    assert!(hud::stat_value(&items, hud::Icon::Armour).is_some());
    assert!(hud::stat_value(&items, hud::Icon::Range).is_some());
    assert_eq!(hud::stat_value(&items, hud::Icon::Ammo), Some("—"));
    assert!(!shows(&g, "Holding"));
    assert!(g.selected.is_empty() && !g.selected_orders());
    assert_eq!(g.inspected, Some(id));
    mouse.clear();
    mouse.release(MouseButton::Left);
    g.pointer(&mouse, false);
    let sim = g.sim.as_mut().unwrap();
    sim.units.last_mut().unwrap().pos = sim.map().entries[1][1];
    g.sync();
    assert!(g.unit(id).is_none());
    assert!(!shows(&g, "ENEMY"));
    g.sim.as_mut().unwrap().units.last_mut().unwrap().pos = [-2300., 0.];
    g.sync();
    assert!(g.unit(id).is_some());
    assert!(!shows(&g, "ENEMY"));
}

#[test]
fn station_click_opens_cards_and_forces_that_stop_even_when_another_is_faster() {
    let mut g = Game {
        board: 1,
        size: vec2(1440., 810.),
        ..default()
    };
    g.launch(Room::Practice);
    let s = g.sim.as_mut().unwrap();
    s.phase = Phase::Playing;
    s.zones[0].owner = Some(0);
    s.zones[6].owner = Some(0);
    g.sync();
    let stops = &isle_rules::freight_line(1, 0).unwrap().stops;
    g.zoom = g.zoom_for_width(16000.);
    g.focus_point([-3900., -4400.]);
    let mut mouse = ButtonInput::default();
    mouse.press(MouseButton::Left);
    let click = |g: &mut Game, pos: Point| {
        g.cursor = Some(g.project(pos));
        if let Some(action) = g.pointer(&mouse, false) {
            g.perform(action);
        }
    };
    let credits = g.state().credits[0];
    click(&mut g, stops[0].platform);
    assert!(g.roster_open && g.buying.is_none());
    g.perform(Action::Card(0));
    click(&mut g, stops[1].platform);
    assert_eq!(g.entry.station(), Some(1));
    click(&mut g, stops[0].platform);
    let dest = g.map().zones[6].pos;
    g.cursor = Some(g.project(dest));
    assert_eq!(g.rail_preview().unwrap().station, 0);
    assert_eq!(g.state().credits[0], credits);
    click(&mut g, dest);
    assert_eq!(g.state().trains[0].station, Some(0));
    g.perform(Action::Card(0));
    click(&mut g, stops[1].platform);
    assert_eq!(g.state().trains[0].cargo.len(), 1);
    assert!(g.state().deliveries.is_empty());
    // Losing the link after selecting the stop must not spend on a road order.
    let paid = g.state().credits[0];
    g.sim.as_mut().unwrap().zones[0].contested = true;
    g.sync();
    click(&mut g, dest);
    assert_eq!(g.state().credits[0], paid);
    assert!(g.state().deliveries.is_empty());
}

#[cfg(test)]
fn artillery_selection() -> Game {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.view.state.phase = Phase::Playing;
    let kind = |id: &str| catalog().units.iter().position(|u| u.id == id).unwrap();
    g.view.state.units = vec![
        Unit {
            id: 1,
            kind: kind("sdf_tremor_cannon"),
            pos: [-7000., 0.],
            hp: 10.,
            ammo: vec![1, 0],
            ..default()
        },
        Unit {
            id: 2,
            kind: kind("sdf_scout_walker"),
            pos: [0., 0.],
            hp: 10.,
            ..default()
        },
        Unit {
            id: 3,
            team: 1,
            owner: 1,
            kind: kind("sdf_bastion_mbt"),
            pos: [100., 0.],
            hp: 10.,
            ..default()
        },
    ];
    g.selected = vec![1];
    g.mode = Mode::AttackGround;
    g.zoom = g.zoom_for_width(1200.);
    g.focus_point([3000., 0.]);
    g.cursor = Some(g.project([3000., 0.]));
    g
}

#[test]
fn artillery_preview_uses_the_widest_loaded_gun_in_range() {
    let mut g = artillery_selection();
    let mut other = g.view.state.units[0].clone();
    other.id = 4;
    other.pos = [-9000., 0.];
    g.view.state.units.push(other);
    g.selected.push(4);
    assert!((g.artillery_preview().unwrap().radius - 40.4).abs() < 0.01);
    g.view.state.units[3].ammo[0] = 0;
    assert!((g.artillery_preview().unwrap().radius - 35.).abs() < 0.01);
    g.view.state.units[0].pos = [-18000., 0.];
    assert!(g.artillery_preview().is_none());
}

#[test]
fn artillery_preview_tracks_recon_coverage_of_ground_and_moving_targets() {
    let mut g = artillery_selection();
    let hover = g.artillery_preview().unwrap();
    assert!((hover.radius - 35.).abs() < 0.01);
    assert!(!hover.guided);
    g.view.state.units[1].pos = [3000., 0.];
    let guided = g.artillery_preview().unwrap();
    assert_eq!(guided.radius, 8.);
    assert!(guided.guided);
    g.gestures.artillery = Some(guided);
    assert!(
        hud::layout(&g)
            .iter()
            .any(|item| item.caption() == "Spread 8 m · Recon guided")
    );
    g.view.state.units[1].pos = [0., 0.];
    g.mode = Mode::Move;
    assert!(g.artillery_preview().is_none());
    g.focus_point([100., 0.]);
    g.cursor = Some(g.project([100., 0.]));
    let contact = g.artillery_preview().unwrap();
    assert_eq!(contact.center, [100., 0.]);
    assert!(contact.guided);
    let mut buttons = ButtonInput::default();
    buttons.press(MouseButton::Right);
    g.pointer(&buttons, false);
    assert!(g.artillery_preview().unwrap().guided);
    g.view.state.units[2].pos = [4000., 0.];
    let moved = g.artillery_preview().unwrap();
    assert_eq!(moved.center, [4000., 0.]);
    assert!(!moved.guided);
    assert!((moved.radius - 37.7).abs() < 0.01);
    g.view.state.units[2].hp = 0.;
    assert!(g.artillery_preview().is_none());
    g.gestures.stroke.as_mut().unwrap().intent = Ok(Command::AttackGround([100., 0.]));
    assert!(g.artillery_preview().unwrap().guided);
    g.view.state.units[1].hp = 0.;
    assert!(!g.artillery_preview().unwrap().guided);
}

#[test]
fn right_click_resupplies_at_the_ring_from_either_direction() {
    for send_truck in [false, true] {
        let mut g = Game::default();
        g.launch(Room::Practice);
        let pos = g.map().entries[0][1];
        for id in ["support_truck", "sdf_bastion_mbt"] {
            let card = g
                .deck()
                .cards
                .iter()
                .position(|c| catalog().units[c.unit].id == id)
                .unwrap();
            assert!(g.order(Order::Buy { card, pos }));
        }
        g.perform(Action::Vote);
        let sim = g.sim.as_mut().unwrap();
        sim.units.retain(|u| u.owner == 0);
        sim.units[0].pos = [-2200., 0.];
        sim.units[1].pos = [-2110., 0.];
        sim.units[1].hp -= 1.;
        sim.units[1].ammo[0] -= 1;
        let moving = usize::from(!send_truck);
        let actor = sim.units[moving].id;
        let target = sim.units[1 - moving].pos;
        g.sync();
        g.perform(Action::Select(actor));
        g.zoom = g.zoom_for_width(480.);
        g.focus_point([-2155., 0.]);
        g.cursor = Some(g.project(target));
        let mut mouse = ButtonInput::default();
        mouse.press(MouseButton::Right);
        g.pointer(&mouse, false);
        assert_eq!(g.order_caption(), ("Resupply", true));
        mouse.clear();
        mouse.release(MouseButton::Right);
        g.pointer(&mouse, false);
        let sim = g.sim.as_mut().unwrap();
        for _ in 0..20 * HZ {
            sim.step();
        }
        assert_eq!(sim.units[1 - moving].pos, target);
        let gap = Vec2::from(sim.units[moving].pos).distance(target.into());
        assert!((29.0..=30.).contains(&gap), "stopped {gap} m away");
        let tank = &sim.units[1];
        let data = &catalog().units[tank.kind];
        assert_eq!(tank.hp, data.hp);
        assert_eq!(tank.ammo[0], data.weapons[0].ammo);
        assert_eq!(
            sim.units[0].supply_points,
            750 - 10 - data.weapons[0].supply_cost
        );
    }
}
