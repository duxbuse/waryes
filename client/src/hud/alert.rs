//! A location shortcut, independent of the current selection and order mode.
use super::*;

const LOSS: u32 = 0xff967b;

fn advance_site(g: &Game) -> Option<[f32; 2]> {
    g.advance_focus.filter(|_| {
        g.notice_time > 0.
            && g.room == Room::Practice
            && g.speed == 1
            && g.can_order()
            && g.state().phase == Phase::Playing
    })
}

pub(super) fn area(g: &Game) -> Option<Rect> {
    if g.feedback.banner.is_none() && g.feedback.flag.is_none() && advance_site(g).is_none() {
        return None;
    }
    let center = g.field_rect().center().x;
    let y = if g.diagnostics.is_some() { 130. } else { 76. };
    Some(Rect::new(center - 159., y, center + 159., y + 33.))
}

impl Layout {
    pub(super) fn combat_alert(&mut self, g: &Game) {
        let Some(rect) = area(g) else {
            return;
        };
        let (text, ink, fill, pos) = if let Some(alert) = g.feedback.banner {
            let (name, color) = if alert.lost {
                ("Commander lost", LOSS)
            } else {
                ("Commander hit", GOLD)
            };
            let warnings = &g.feedback.warnings;
            let lost = warnings.iter().filter(|a| a.lost).count();
            let text = match (lost, warnings.len() - lost) {
                (1, 0) | (0, 1) => format!("{name}     •     Show location"),
                (0, hit) => format!("{hit} commanders hit     •     Show latest"),
                (lost, 0) => format!("{lost} commanders lost     •     Show latest"),
                (lost, hit) => format!("CMD   {lost} lost   /   {hit} hit     •     Show loss"),
            };
            (text, INK, color, alert.pos)
        } else if let Some(change) = g.feedback.flag {
            let zone = &g.map().zones[change.zone];
            let (verb, color) = if change.lost {
                ("Lost", LOSS)
            } else {
                ("Captured", GREEN)
            };
            (
                format!("{verb} {}     •     Show", zone.name),
                color,
                INK,
                zone.pos,
            )
        } else if let Some(pos) = advance_site(g) {
            (format!("{}     •     Show", g.notice), INK, GOLD, pos)
        } else {
            return;
        };
        self.text(
            [rect.min.x, rect.min.y, rect.width(), rect.height()],
            text,
            14.,
            ink,
            fill,
        )
        .action = Some(Action::Focus(pos));
    }

    // These pins are purely visual. The map retains its own left-click focus
    // and right-click move actions, even at the edge of the viewport.
    pub(super) fn minimap_alerts(&mut self, g: &Game) {
        let map = mini(g);
        let mark = |pos: [f32; 2]| {
            let p = map.center() + Vec2::from(pos) * map.width() / g.map().size;
            p.clamp(map.min + Vec2::splat(9.), map.max - Vec2::splat(9.))
        };
        if let Some(pos) = advance_site(g)
            && g.feedback.banner.is_none()
            && g.feedback.flag.is_none()
        {
            let p = mark(pos);
            // A hollow frame leaves the map symbol and its click target intact.
            for offset in [-8., 6.] {
                self.block([p.x + offset, p.y - 8., 2., 16.], GOLD);
                self.block([p.x - 8., p.y + offset, 16., 2.], GOLD);
            }
        }
        if let Some(change) = g.feedback.flag {
            let p = mark(g.map().zones[change.zone].pos);
            let (icon, color) = if change.lost {
                ("↓", LOSS)
            } else {
                ("↑", GREEN)
            };
            self.text([p.x - 8., p.y - 8., 16., 16.], icon, 14., color, INK);
        }
        // Warnings are ordered from least to most important. A loss remains
        // legible if two locations coincide at strategic scale.
        for alert in &g.feedback.warnings {
            let p = mark(alert.pos);
            let (icon, color) = if alert.lost {
                ("×", LOSS)
            } else {
                ("!", GOLD)
            };
            self.block([p.x - 9., p.y - 9., 18., 18.], INK);
            self.text([p.x - 7., p.y - 7., 14., 14.], icon, 13., INK, color);
        }
    }
}

#[test]
fn an_advance_stop_at_a_hidden_shot_only_offers_the_observed_impact() {
    use isle_rules::{CombatEvent, CombatUnit, Impact, Outcome};
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    g.perform(Action::Advance);
    let selected = g.selected.clone();
    let id = selected[0];
    g.view
        .state
        .units
        .iter_mut()
        .find(|u| u.id == id)
        .unwrap()
        .orders = vec![Command::Move([0., 0.])];
    g.mode = Mode::Attack;
    let mode = g.mode;
    let previous = g.focus;
    let pos = [3200., 6320.];
    let mut next = g.view.state.clone();
    next.tick += 8;
    next.combat.push(CombatEvent {
        id: 1,
        tick: next.tick,
        source: None,
        impact: Some(Impact {
            pos,
            outcome: Outcome::Penetration,
            unit: Some(CombatUnit {
                pos,
                ..CombatUnit::from(&next.units[0])
            }),
        }),
    });
    g.check_advance(&next);
    g.view.state = next;
    assert_eq!(g.speed, 1);
    assert_eq!(g.focus, previous);
    let items = layout(&g);
    let bar = items
        .iter()
        .find(|i| i.content.contains("Weapons fire") && i.content.contains("Show"))
        .unwrap();
    assert!(hit(&g, bar.rect.center()) == Some(Action::Focus(pos)));
    let map = mini(&g);
    let point = map.center() + Vec2::from(pos) * map.width() / g.map().size;
    assert!(
        items
            .iter()
            .any(|i| i.fill == GOLD && i.rect.contains(point + Vec2::X * 7.))
    );
    assert!(hit(&g, point).is_none());
    assert_eq!(
        items
            .iter()
            .filter(|i| i.content.contains("Weapons fire"))
            .count(),
        1
    );
    g.perform(bar.action.unwrap());
    assert!(g.project(pos).distance(g.field_rect().center()) < 2.);
    assert_eq!(g.selected, selected);
    assert!(g.mode == mode);
    assert_eq!(g.unit(id).unwrap().orders, [Command::Move([0., 0.])]);
    g.notice_time = 0.;
    assert!(area(&g).is_none());
}

#[test]
fn a_new_notification_and_replay_cannot_reuse_an_old_contact() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    g.perform(Action::Advance);
    let mut next = g.view.state.clone();
    next.zones[0].contested = true;
    g.check_advance(&next);
    assert!(advance_site(&g).is_some());
    g.history.cursor = Some(0);
    assert!(advance_site(&g).is_none());
    g.history.cursor = None;
    g.message("Order accepted");
    assert!(area(&g).is_none());
    assert!(
        layout(&g)
            .iter()
            .any(|i| i.content == "Order accepted" && i.action.is_none())
    );
}

#[test]
fn only_friendly_control_changes_offer_one_short_lived_focus_shortcut() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    let pos = g.map().zones[0].pos;
    let notices = |g: &Game| {
        layout(g)
            .into_iter()
            .filter(|i| matches!(i.action, Some(Action::Focus(_))))
            .collect::<Vec<_>>()
    };
    g.view.state.zones[0].owner = Some(0);
    g.feedback.update(&g.view.state, 0, 0.);
    assert!(notices(&g).is_empty(), "do not announce the initial board");
    g.view.state.zones[1].owner = Some(1);
    g.feedback.update(&g.view.state, 0, 0.1);
    assert!(notices(&g).is_empty(), "neutral enemy capture");
    g.view.state.zones[0].owner = Some(1);
    g.view.state.zones[5].owner = Some(0);
    g.feedback.update(&g.view.state, 0, 0.1);
    let items = notices(&g);
    assert_eq!(items.len(), 1);
    assert!(items[0].content.contains("Lost") && items[0].content.contains("Coldwatch"));
    assert!(hit(&g, items[0].rect.center()) == Some(Action::Focus(pos)));
    g.feedback.update(&g.view.state, 0, 0.);
    assert_eq!(notices(&g).len(), 1);
    g.feedback.update(&g.view.state, 0, 5.);
    assert!(notices(&g).is_empty());
    g.view.state.zones[0].owner = Some(0);
    g.feedback.update(&g.view.state, 0, 0.);
    assert!(notices(&g)[0].content.contains("Captured"));
    g.feedback.disconnect();
    g.view.state.zones[0].owner = Some(1);
    g.feedback.update(&g.view.state, 0, 0.);
    assert!(notices(&g).is_empty());
}

#[test]
fn both_warning_locations_stay_on_the_minimap_without_stealing_orders() {
    use isle_rules::{CombatEvent, CombatUnit, Impact, Outcome};
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    let sites = [g.map().zones[1].pos, g.map().zones[4].pos];
    g.message("1×   ·   New contact");
    g.advance_focus = Some(g.map().zones[3].pos);
    for (i, pos) in sites.into_iter().enumerate() {
        let id = i as u32 + 1;
        g.view.state.combat.push(CombatEvent {
            id,
            tick: 0,
            source: None,
            impact: Some(Impact {
                pos,
                unit: Some(CombatUnit {
                    id,
                    owner: g.team(),
                    kind: catalog().units.iter().position(|u| u.commander).unwrap(),
                    pos,
                    airborne: false,
                }),
                outcome: if i == 0 {
                    Outcome::Destroyed
                } else {
                    Outcome::Penetration
                },
            }),
        });
    }
    g.feedback.update(&g.view.state, 0, 0.);
    for size in [vec2(1280., 720.), vec2(1280., 1563.)] {
        g.size = size;
        let items = layout(&g);
        let banner = items
            .iter()
            .find(|i| i.action == Some(Action::Focus(sites[0])))
            .unwrap();
        assert!(banner.content.contains("1 lost") && banner.content.contains("1 hit"));
        assert!(!items.iter().any(|i| i.content.contains("New contact")));
        for (pos, icon) in sites.into_iter().zip(["×", "!"]) {
            let point = mini(&g).center() + Vec2::from(pos) * mini(&g).width() / g.map().size;
            assert!(
                items
                    .iter()
                    .any(|i| i.content == icon && i.rect.contains(point))
            );
            assert!(hit(&g, point).is_none());
        }
    }
}

#[test]
fn following_an_alert_preserves_the_selection_even_after_a_loss() {
    use isle_rules::{CombatEvent, CombatUnit, Impact, Outcome};
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Starter);
    g.perform(Action::Vote);
    let selected = g.selected.clone();
    assert!(!selected.is_empty());
    let pos = [4000., 4000.];
    let unit = CombatUnit {
        id: 900,
        kind: catalog().units.iter().position(|u| u.commander).unwrap(),
        pos,
        owner: 0,
        airborne: false,
    };
    g.view.state.combat.push(CombatEvent {
        id: 1,
        tick: g.view.state.tick,
        source: None,
        impact: Some(Impact {
            pos,
            unit: Some(unit),
            outcome: Outcome::Destroyed,
        }),
    });
    g.feedback.update(&g.view.state, 0, 0.);
    let action = layout(&g)
        .into_iter()
        .find(|i| i.content.contains("Commander lost"))
        .unwrap()
        .action;
    assert!(action == Some(Action::Focus(pos)));
    g.perform(action.unwrap());
    assert_eq!(selected, g.selected);
    assert!(g.project(pos).distance(g.field_rect().center()) < 2.);
}
