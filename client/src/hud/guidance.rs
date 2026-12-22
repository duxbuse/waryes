//! A single next step beside the minimap. Suggestions only use the player's
//! view. The highlighted objective never intercepts a minimap click.
use super::*;
use crate::Point;
use isle_rules::Unit;

struct Tip {
    text: String,
    action: Option<Action>,
    flag: Option<Point>,
}

impl Tip {
    fn new(text: impl Into<String>, action: Option<Action>) -> Self {
        Self {
            text: text.into(),
            action,
            flag: None,
        }
    }
}

pub(super) fn command_unit(g: &Game) -> Option<(&Unit, bool)> {
    g.state()
        .units
        .iter()
        .filter(|u| u.owner == g.team() && u.alive() && catalog().units[u.kind].commander)
        .filter_map(|u| {
            let target = g.unit(u.mounted.unwrap_or(u.id))?;
            (target.owner == g.team() && target.present()).then_some((target, u.mounted.is_some()))
        })
        .min_by_key(|(u, aboard)| (!g.selected.contains(&u.id), u.routing, *aboard, u.id))
}

pub(super) fn inside(z: &maps::Zone, p: Point) -> bool {
    (Vec2::from(p) - Vec2::from(z.pos))
        .abs()
        .cmple(Vec2::from(z.size) * 0.5)
        .all()
}

fn first_step(g: &Game) -> Option<Tip> {
    let s = g.state();
    if !g.can_order()
        || g.guidance_dismissed
        || s.round != 1
        || s.tick >= 12 * 60 * HZ
        || g.deploying()
        || g.placing()
    {
        return None;
    }
    let team = g.team();
    let lobby = s.phase == Phase::Lobby;
    if !lobby && s.zones.iter().any(|z| z.owner == Some(team)) {
        if !s.deliveries.is_empty() || s.units.iter().any(|u| u.owner == team && u.born > 0) {
            return None;
        }
        let affordable = g
            .deck()
            .cards
            .iter()
            .enumerate()
            .any(|(i, c)| g.available(i) > 0 && c.cost() <= s.credits[team]);
        return Some(if affordable {
            Tip::new("Reinforce · Pick a card", None)
        } else {
            Tip::new("Waiting for income", None)
        });
    }
    let Some((unit, aboard)) = command_unit(g) else {
        if !g
            .deck()
            .cards
            .iter()
            .any(|c| catalog().units[c.unit].commander)
        {
            return Some(Tip::new("No commander in deck", None));
        }
        if lobby && !s.units.iter().any(|u| u.owner == team) {
            if !g.docked() && !g.roster_open {
                return Some(Tip::new("Choose units manually", Some(Action::Roster)));
            }
            return Some(Tip::new(
                g.key_hint("{Starter} · Deploy your starter"),
                None,
            ));
        }
        if s.deliveries
            .iter()
            .any(|d| d.owner == team && catalog().units[g.deck().cards[d.card].unit].commander)
        {
            return Some(Tip::new("Commander inbound", None));
        }
        let card = g
            .deck()
            .cards
            .iter()
            .enumerate()
            .filter(|(i, c)| catalog().units[c.unit].commander && g.available(*i) > 0)
            .min_by_key(|(_, c)| c.cost());
        return Some(match card {
            None => Tip::new("No CMD in reserve", None),
            Some((i, c)) if s.credits[team] >= c.cost() => {
                Tip::new("Choose CMD card", Some(Action::Card(i)))
            }
            _ if lobby => Tip::new("Refund to afford CMD", None),
            _ => Tip::new("Save for a commander", None),
        });
    };
    let tag = if aboard { "CMD+" } else { "CMD" };
    if !g.selected.contains(&unit.id) {
        return Some(Tip::new(
            format!("Select {tag}"),
            Some(Action::Select(unit.id)),
        ));
    }
    if g.selected.len() > 1 {
        return Some(Tip::new("Only CMD captures flags", None));
    }
    if unit.routing {
        return Some(Tip::new("Wait for CMD to rally", None));
    }
    if lobby && !unit.orders.is_empty() {
        return Some(Tip::new(g.key_hint("Route planned · {Accept}"), None));
    }
    let destination = unit.orders.first().and_then(|command| match command {
        Command::Move(pos)
        | Command::Fast(pos)
        | Command::AttackMove(pos)
        | Command::Reverse(pos) => Some(*pos),
        _ => None,
    });
    let zone = g
        .map()
        .zones
        .iter()
        .zip(&s.zones)
        .filter(|(_, c)| c.owner != Some(team))
        .min_by_key(|(z, _)| {
            (
                !inside(z, unit.pos),
                !destination.is_some_and(|p| inside(z, p)),
                Vec2::from(z.pos).distance_squared(unit.pos.into()) as u64,
            )
        })?;
    let (z, status) = zone;
    if !lobby && inside(z, unit.pos) {
        if aboard {
            // The inspector owns the actual unload action and checks that
            // this carrier can disembark on its current ground.
            return None;
        }
        return Some(Tip::new(
            if unit.airborne() {
                "Land before capture"
            } else if status.contested {
                "Clear enemy CMD"
            } else {
                "Hold CMD here for 3s"
            },
            None,
        ));
    }
    let mut tip = if destination.is_some_and(|p| inside(z, p)) {
        Tip::new(format!("En route · {}", z.name), None)
    } else if !g.field_rect().contains(g.project(z.pos)) {
        Tip::new(
            format!("Find flag · {}", z.name),
            Some(Action::Focus(z.pos)),
        )
    } else {
        Tip::new(format!("Right-click {}", z.name), None)
    };
    tip.flag = Some(z.pos);
    Some(tip)
}

impl Layout {
    pub(super) fn guidance(&mut self, g: &Game) {
        let Some(tip) = first_step(g) else { return };
        if let Some(pos) = tip.flag {
            let map = mini(g);
            let p = map.center() + Vec2::from(pos) * map.width() / g.map().size;
            for d in [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y] {
                let c = p + d * 8.;
                let half = Vec2::splat(7.) - 6. * d.abs();
                self.block([c.x - half.x, c.y - half.y, 2. * half.x, 2. * half.y], GOLD);
            }
        }
        let (x, y, w, h) = if g.docked() {
            (12., g.size.y - 406., 274., 28.)
        } else {
            (g.size.x - 228., board::hint_top(g), 216., 24.)
        };
        let fill = if tip.action.is_some() { RAISED } else { INK };
        self.text([x, y, w - 30., h], tip.text, 13., GOLD, fill)
            .action = tip.action;
        self.small(
            [x + w - 26., y, 26., h],
            "×",
            Action::DismissGuidance,
            false,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offscreen_flag_can_be_found_without_sending_the_commander() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.perform(Action::Starter);
        g.perform(Action::Vote);
        g.perform(Action::Clear);
        let pick = layout(&g)
            .into_iter()
            .find(|i| i.content.starts_with("Select CMD"));
        let Some(Action::Select(id)) = pick.and_then(|item| item.action) else {
            panic!("No commander shortcut after clearing selection")
        };
        g.perform(Action::Select(id));
        let orders = g.unit(id).unwrap().orders.clone();
        let find = layout(&g)
            .into_iter()
            .find(|i| i.content.starts_with("Find flag"));
        let Some(Action::Focus(pos)) = find.and_then(|item| item.action) else {
            panic!("No way to focus the suggested offscreen flag")
        };
        assert!(!g.field_rect().contains(g.project(pos)));
        g.perform(Action::Focus(pos));
        assert!(g.field_rect().contains(g.project(pos)));
        assert_eq!(g.selected, [id]);
        assert_eq!(g.unit(id).unwrap().orders, orders);
        assert!(
            layout(&g)
                .iter()
                .any(|item| item.content.starts_with("Right-click "))
        );
    }

    #[test]
    fn mixed_group_only_offers_one_command_unit_shortcut() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.perform(Action::Starter);
        let items = layout(&g);
        assert_eq!(
            items
                .iter()
                .filter(|i| matches!(i.action, Some(Action::Select(_)))
                    && panel_at(&g, i.rect.center()))
                .count(),
            1
        );
        assert!(items.iter().any(|i| i.content.contains("Only CMD")));
    }

    #[test]
    fn loaded_commander_only_prompts_unloading_when_at_the_flag() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.perform(Action::Starter);
        let (transport, aboard) = command_unit(&g).unwrap();
        assert!(aboard);
        let id = transport.id;
        g.perform(Action::Select(id));
        let unload_prompts = |g: &Game| {
            layout(g)
                .into_iter()
                .filter(|i| {
                    i.content.to_lowercase().contains("unload")
                        && i.content != "Unload   Q"
                        && !i.content.starts_with("Unload at")
                })
                .collect::<Vec<_>>()
        };
        assert!(
            unload_prompts(&g).is_empty(),
            "unload is disabled during deployment"
        );
        g.perform(Action::Vote);
        g.selected = vec![id];
        let pos = g.map().nearby_ground(g.map().zones[0].pos).unwrap();
        let index = g.view.state.units.iter().position(|u| u.id == id).unwrap();
        g.view.state.units[index].orders = vec![Command::Move(pos)];
        assert!(
            unload_prompts(&g).is_empty(),
            "keep the squad aboard during travel"
        );
        g.view.state.units[index].pos = pos;
        g.view.state.units[index].orders.clear();
        let prompts = unload_prompts(&g);
        assert_eq!(prompts.len(), 1);
        assert!(prompts[0].action == Some(Action::Command(Command::Unload)));
        assert!(g.toolbar_enabled(Action::Command(Command::Unload)));
        g.view.state.units[index].routing = true;
        assert!(unload_prompts(&g).is_empty());
    }

    #[test]
    fn guidance_follows_a_loaded_commander_to_capture_and_reinforcement() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.perform(Action::Vote);
        g.perform(Action::Clear);
        let pos = g.map().zones[0].pos;
        let unit = |id, name: &str| Unit {
            id,
            pos,
            hp: 4.,
            kind: catalog().units.iter().position(|u| u.id == name).unwrap(),
            ..default()
        };
        let mut squad = unit(1, "sdf_command_squad");
        squad.mounted = Some(2);
        g.view.state.units = vec![squad, unit(2, "sdf_centurion_apc")];
        let pick = first_step(&g).unwrap();
        assert_eq!(pick.text, "Select CMD+");
        assert!(pick.action == Some(Action::Select(2)));
        g.perform(pick.action.unwrap());
        assert!(layout(&g).iter().any(|i| i.content.contains("Unload CMD")
            && i.action == Some(Action::Command(Command::Unload))));
        g.view.state.zones[0].owner = Some(0);
        assert!(
            !layout(&g)
                .iter()
                .any(|i| i.content.contains("Unload CMD to capture"))
        );
        g.view.state.zones[0].owner = None;
        g.view.state.units[0].mounted = None;
        assert!(first_step(&g).unwrap().action == Some(Action::Select(1)));
        g.perform(Action::Select(1));
        assert!(first_step(&g).unwrap().text.contains("3s"));
        g.view.state.zones[0].contested = true;
        assert!(first_step(&g).unwrap().text.contains("enemy CMD"));
        g.view.state.zones[0].contested = false;
        g.view.state.zones[0].owner = Some(0);
        g.view.state.credits[0] = 0;
        assert!(first_step(&g).unwrap().action.is_none());
        g.view.state.credits[0] = 1500;
        assert!(first_step(&g).unwrap().text.contains("Reinforce"));
        g.view.state.deliveries.push(default());
        assert!(first_step(&g).is_none());
    }

    #[test]
    fn guidance_fits_the_gutter_and_dismissal_survives_a_new_game() {
        let mut g = Game::default();
        for size in [vec2(1280., 720.), vec2(1280., 1563.)] {
            g.size = size;
            g.launch(Room::Practice);
            g.perform(Action::Starter);
            let items = layout(&g);
            let close = items
                .iter()
                .find(|i| i.action == Some(Action::DismissGuidance))
                .unwrap();
            assert!(hit(&g, close.rect.center()) == close.action);
            assert_eq!(close.rect.intersect(g.field_rect()).area(), 0.);
            assert!(
                items
                    .iter()
                    .filter(|i| i.action.is_some() && i.action != close.action)
                    .all(|i| i.rect.intersect(close.rect).area() == 0.)
            );
        }
        g.perform(Action::DismissGuidance);
        g.launch(Room::Practice);
        assert!(
            !layout(&g)
                .iter()
                .any(|i| i.action == Some(Action::DismissGuidance))
        );
        assert!(layout(&g).iter().any(|i| i.action == Some(Action::Starter)));
    }
}
