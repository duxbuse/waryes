//! One row per owned plane, including the time before its first arrival.
use super::*;
use isle_rules::AIRWING_LIMIT;

impl Layout {
    pub(super) fn airwing(&mut self, g: &Game) {
        self.suspend_controls();
        let s = g.state();
        let team = g.team();
        let [x, y] = ((g.size - vec2(842., 570.)) * 0.5).to_array();
        let ready = s
            .hangar
            .iter()
            .filter(|a| a.owner == team && a.ready <= s.tick)
            .count();
        let count = s.air_slots(team).count();
        self.block([x, y, 842., 570.], INK);
        self.block([x + 24., y + 22., 5., 30.], GOLD);
        self.label([x + 44., y + 13., 180., 47.], "AIRWING", 26., IVORY);
        self.label(
            [x + 226., y + 14., 420., 45.],
            format!("{count} / {AIRWING_LIMIT} owned     •     {ready} ready"),
            16.,
            GOLD,
        );
        self.small(
            [x + 690., y + 17., 128., 38.],
            g.key_hint("Close   [{Airwing}]"),
            Action::Airwing,
            false,
        );
        for (offset, text) in [
            (32., "SLOT"),
            (92., "AIRCRAFT"),
            (344., "STATUS"),
            (487., "DETAILS"),
        ] {
            self.label([x + offset, y + 66., 128., 24.], text, 12., MUTED);
        }
        for slot in 0..AIRWING_LIMIT {
            let top = y + 96. + slot as f32 * 46.;
            self.block([x + 24., top, 794., 42.], NAVY);
            self.label(
                [x + 33., top, 49., 42.],
                format!("{:02}", slot + 1),
                15.,
                MUTED,
            );
            let name = |card: usize| &catalog().units[g.deck().cards[card].unit].name;
            let (plane, status, details, color, button) = if let Some(u) = s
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
                    Some(("Locate", Action::TrackPlane(u.id))),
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
                            Some(("Refund", Action::RefundPlane(a.id)))
                        } else {
                            Some(("Call in free", Action::Relaunch(a.id)))
                        },
                    )
                } else {
                    (
                        name(a.card),
                        format!("{:?}", a.service),
                        format!("{left}s remaining"),
                        GOLD,
                        None,
                    )
                }
            } else {
                self.label([x + 92., top, 230., 42.], "Empty", 14., MUTED);
                continue;
            };
            self.label([x + 92., top, 245., 42.], short(plane, 25), 15., IVORY);
            self.label([x + 344., top, 140., 42.], status, 15., color);
            self.label([x + 487., top, 206., 42.], details, 13., MUTED);
            if let Some((text, action)) = button {
                self.small(
                    [x + 697., top + 5., 114., 32.],
                    text,
                    action,
                    matches!(action, Action::Relaunch(_)),
                );
            }
        }
        self.label(
            [x + 24., y + 520., 796., 32.],
            g.key_hint("Buy planes under AIR. Press {Evac} to evacuate. The longest service job sets the wait."),
            14.,
            MUTED,
        );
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
                        Action::Airwing | Action::Relaunch(_) | Action::TrackPlane(_)
                    ));
                    assert!(i.rect.min.cmpge(Vec2::ZERO).all() && i.rect.max.cmple(size).all());
                    assert!(buttons.iter().all(|r| r.intersect(i.rect).area() == 0.));
                    buttons.push(i.rect);
                }
            }
            assert_eq!(buttons.len(), 4);
        }
    }
}
