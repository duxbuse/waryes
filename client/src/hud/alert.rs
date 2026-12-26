//! A location shortcut, independent of the current selection and order mode.
use super::*;

const LOSS: u32 = 0xff967b;

pub(super) fn area(g: &Game) -> Option<Rect> {
    if g.feedback.banner.is_none() && g.feedback.flag.is_none() {
        return None;
    }
    let center = g.field_rect().center().x;
    let y = if g.diagnostics.is_some() { 130. } else { 76. };
    Some(Rect::new(center - 159., y, center + 159., y + 33.))
}

impl Layout {
    pub(super) fn combat_alert(&mut self, g: &Game) {
        if g.feedback.start_banner > 0. {
            self.text(
                [g.field_rect().center().x - 150., 134., 300., 46.],
                "BATTLE STARTED",
                21.,
                INK,
                GOLD,
            );
        }
        let Some(rect) = area(g) else {
            return;
        };
        let (text, ink, fill, pos) = if let Some(alert) = g.feedback.banner {
            let (name, color) = if alert.lost {
                ("Commander lost", LOSS)
            } else {
                ("Commander hit", GOLD)
            };
            let warnings: Vec<_> = g.feedback.warnings.iter().filter(|w| w.commander).collect();
            let lost = warnings.iter().filter(|a| a.lost).count();
            let text = match (lost, warnings.len() - lost) {
                (0, 0) if alert.lost => "Unit destroyed     •     Show location".into(),
                (0, 0) => "Under fire     •     Show location".into(),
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
        if let Some(change) = g.feedback.flag {
            let p = mark(g.state().zone_position(g.map().zones[change.zone].pos));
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
