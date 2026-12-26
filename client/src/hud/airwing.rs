//! One row per owned plane, including the time before its first arrival.
use super::*;
use isle_rules::AIRWING_LIMIT;

const ROW: f32 = 52.;
const WIDTH: f32 = 388.;

pub(super) fn area() -> Rect {
    Rect::from_corners(
        vec2(10., 48.),
        vec2(10. + WIDTH, 48. + 108. + ROW * AIRWING_LIMIT as f32),
    )
}

impl Layout {
    pub(super) fn airwing(&mut self, g: &Game) {
        // The entry and arrival controls still apply to the selected flight.
        for item in &mut self.0 {
            if !matches!(
                item.action,
                Some(Action::Gate(_) | Action::Mode(Mode::Move | Mode::Fast | Mode::Reverse))
            ) {
                item.action = None;
            }
            item.disabled = false;
        }
        let s = g.state();
        let team = g.team();
        let [x, y] = area().min.to_array();
        let ready = s
            .hangar
            .iter()
            .filter(|a| a.owner == team && a.ready <= s.tick)
            .count();
        let count = s.air_slots(team).count();
        self.block([x, y, WIDTH, area().height()], INK);
        self.block([x, y, 4., 61.], GOLD);
        self.label([x + 16., y + 5., 220., 28.], "AIRWING", 19., IVORY);
        self.label(
            [x + 16., y + 32., 260., 22.],
            format!("{count} / {AIRWING_LIMIT} owned     •     {ready} ready"),
            13.,
            GOLD,
        );
        self.small(
            [x + 300., y + 12., 76., 34.],
            "Close",
            Action::Airwing,
            false,
        );
        if s.phase == Phase::Playing && ready > 0 {
            let bottom = area().max.y - 41.;
            if g.selected_planes.is_empty() {
                self.label(
                    [x + 16., bottom, WIDTH - 32., 32.],
                    "Select one or more ready planes",
                    14.,
                    GOLD,
                );
            } else {
                let evade = ToggleState::from_enabled(
                    s.hangar
                        .iter()
                        .filter(|a| a.owner == team && g.selected_planes.contains(&a.id))
                        .map(|a| !a.crew.auto_evade_disabled),
                );
                self.label(
                    [x + 12., bottom, 205., 32.],
                    format!("{} selected · Click a destination", g.selected_planes.len()),
                    13.,
                    GOLD,
                );
                self.small(
                    [x + 220., bottom, 156., 32.],
                    evade.caption("Auto evade"),
                    Action::Command(Command::AutoEvade(evade != ToggleState::On)),
                    evade == ToggleState::On,
                );
            }
        }
        for slot in 0..AIRWING_LIMIT {
            let top = y + 64. + slot as f32 * ROW;
            let row = self.text([x + 10., top, WIDTH - 20., ROW - 4.], "", 1., IVORY, NAVY);
            let slot_label = format!("{:02}", slot + 1);
            let mut service = None;
            let name = |card: usize| &catalog().units[g.deck().cards[card].unit].name;
            let (plane, status, details, color, action) = if let Some(u) = s
                .units
                .iter()
                .find(|u| u.owner == team && u.air_slot == Some(slot))
            {
                let state = if u.evacuating() {
                    "Evacuating"
                } else if s.phase == Phase::Lobby {
                    "Deployed"
                } else {
                    "In flight"
                };
                let fuel = u.fuel_left(s.tick).div_ceil(HZ);
                (
                    name(u.card),
                    state.to_string(),
                    format!(
                        "{:.1} HP · {} ammo · {fuel}s fuel",
                        u.hp,
                        u.ammo.iter().sum::<u32>()
                    ),
                    if u.evacuating() { GOLD } else { TEAM[team] },
                    Some(Action::TrackPlane(u.id)),
                )
            } else if let Some(d) = s
                .deliveries
                .iter()
                .find(|d| d.owner == team && d.crew.is_some_and(|c| c.slot == slot))
            {
                (
                    name(d.card),
                    "Inbound".into(),
                    format!(
                        "Gate {}  •  {}s",
                        d.gate + 1,
                        (d.tick - s.tick).div_ceil(HZ)
                    ),
                    TEAM[team],
                    None,
                )
            } else if let Some(a) = s
                .hangar
                .iter()
                .find(|a| a.owner == team && a.crew.slot == slot)
            {
                let left = a.ready.saturating_sub(s.tick).div_ceil(HZ);
                if left == 0 {
                    (
                        name(a.card),
                        "Ready".into(),
                        format!(
                            "Rank {}  •  {} pts destroyed",
                            a.crew.veterancy + 1,
                            a.crew.points_destroyed
                        ),
                        GREEN,
                        if s.phase == Phase::Lobby {
                            Some(Action::RefundPlane(a.id))
                        } else {
                            Some(Action::TogglePlane(a.id))
                        },
                    )
                } else {
                    service = logistics::Indicator::aircraft(a, s.tick);
                    (
                        name(a.card),
                        format!("{:?}", a.service),
                        format!("{left}s remaining"),
                        GOLD,
                        None,
                    )
                }
            } else {
                self.label([x + 21., top, 28., 48.], slot_label, 14., MUTED);
                self.label([x + 56., top, 210., 48.], "Empty", 14., MUTED);
                continue;
            };
            let selected =
                matches!(action, Some(Action::TogglePlane(id)) if g.selected_planes.contains(&id));
            if let Some(Action::TogglePlane(_)) = action {
                row.action = action;
                row.fill = if selected { SELECTED } else { RAISED };
                row.edge = if selected { GOLD } else { RULE };
            }
            if selected {
                self.block([x + 10., top, 4., 48.], GOLD);
            }
            self.label(
                [x + 21., top, 28., 48.],
                slot_label,
                14.,
                if selected { GOLD } else { MUTED },
            );
            self.label([x + 56., top + 2., 216., 23.], short(plane, 24), 14., IVORY);
            self.label([x + 56., top + 24., 216., 21.], details, 12., MUTED);
            if let Some(icon) = service {
                icon.draw(self, [x + 278., top + 15., 18., 18.], s.tick);
            }
            let button = match action {
                Some(Action::TrackPlane(_)) => Some("Locate"),
                Some(Action::RefundPlane(_)) => Some("Refund"),
                _ => None,
            };
            let height = if button.is_some() { 21. } else { 48. };
            let inset = if service.is_some() { 24. } else { 0. };
            self.text(
                [x + 272. + inset, top, 102. - inset, height],
                if selected { "Selected" } else { &status },
                13.,
                if selected { GOLD } else { color },
                CLEAR,
            );
            if let (Some(text), Some(action)) = (button, action) {
                self.small([x + 278., top + 21., 90., 24.], text, action, false);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use isle_rules::{Order, State};

    #[test]
    fn dialog_tracks_each_phase_without_overlaying_purchase_controls() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        let s = g.sim.as_mut().unwrap();
        *s = State::default();
        let deck = catalog()
            .starters
            .iter()
            .find(|d| d.id == "starter_sdf_101st_airborne")
            .unwrap()
            .clone();
        let cards = deck
            .cards
            .iter()
            .enumerate()
            .filter(|(_, c)| catalog().units[c.unit].category == "AIR")
            .map(|(i, _)| i)
            .collect::<Vec<_>>();
        assert!(s.apply(0, Order::Deck(deck)));
        s.credits[0] = 10000;
        let pos = s.map().entries[0][0];
        for &card in &cards[..5] {
            assert!(s.apply(0, Order::Buy { card, pos }));
        }
        for seat in 0..2 {
            assert!(s.apply(seat, Order::Ready));
        }
        for plane in s.hangar.clone() {
            assert!(s.apply(
                0,
                Order::Relaunch {
                    id: plane.id,
                    pos: [0., 0.],
                    gate: Some(1),
                    movement: isle_rules::Travel::Fast
                }
            ));
        }
        for _ in 0..15 * HZ {
            s.step();
        }
        let edge = -s.map().size * 0.5;
        for u in s.units.iter_mut().take(3) {
            u.pos[0] = edge + 1.;
            u.heading = std::f32::consts::PI;
        }
        s.units[0].born = s.tick;
        s.units[0].points_destroyed = 465;
        s.units[1].hp = 2.;
        s.units[2].ammo.fill(0);
        for i in [0, 3] {
            assert!(s.apply(
                0,
                Order::Command {
                    ids: vec![s.units[i].id],
                    action: Command::Evacuate,
                    queue: false
                }
            ));
        }
        for _ in 0..=HZ {
            s.step();
        }
        assert!(s.apply(
            0,
            Order::Buy {
                card: cards[5],
                pos
            }
        ));
        g.sync();
        g.perform(Action::Airwing);
        for size in [vec2(1280., 720.), vec2(1280., 1563.)] {
            g.size = size;
            let items = layout(&g);
            assert!(
                items
                    .iter()
                    .any(|i| i.content.contains("465 pts destroyed"))
            );
            for status in [
                "Ready",
                "Repair",
                "Rearm",
                "Evacuating",
                "In flight",
                "Inbound",
                "6 / 9 owned     •     1 ready",
            ] {
                assert!(items.iter().any(|i| i.content == status), "{status}");
            }
            let mut buttons = Vec::<Rect>::new();
            for i in &items {
                if let Some(action) = i.action {
                    assert!(matches!(
                        action,
                        Action::Airwing | Action::TogglePlane(_) | Action::TrackPlane(_)
                    ));
                    assert!(i.rect.min.cmpge(Vec2::ZERO).all() && i.rect.max.cmple(size).all());
                    assert!(buttons.iter().all(|r| r.intersect(i.rect).area() == 0.));
                    buttons.push(i.rect);
                }
            }
            assert_eq!(buttons.len(), 4);
        }
        // Follow all three jobs on the same plane, even when the countdown
        // names only the job that determines the next launch.
        let plane = &mut g.view.state.hangar[0];
        let slot = plane.crew.slot;
        let start = g.view.state.tick.next_multiple_of(3 * HZ);
        plane.ready = start + 3 * HZ;
        plane.service_until = [plane.ready; 3];
        let row = area().min.y + 64. + slot as f32 * ROW;
        for (second, expected) in [Some(Icon::Ammo), Some(Icon::Fuel), Some(Icon::Health), None]
            .into_iter()
            .enumerate()
        {
            g.view.state.tick = start + second as u32 * HZ;
            let mut panel = Layout::default();
            panel.airwing(&g);
            let icon = panel.0.iter().find_map(|item| {
                (row..row + ROW)
                    .contains(&item.rect.center().y)
                    .then_some(item.icon)
                    .flatten()
            });
            assert_eq!(icon, expected);
        }
    }
}
