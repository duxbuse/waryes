use super::*;
use icons::Icon;
use isle_rules::{PING_TICKS, PingKind, TeamPing};

fn style(kind: PingKind) -> (&'static str, Icon, u32) {
    match kind {
        PingKind::EnemySpotted => ("Enemy spotted", Icon::Optics, 0xff9184),
        PingKind::ArtilleryHere => ("Artillery here", Icon::Indirect, 0xd4aeff),
        PingKind::Attack => ("Attack", Icon::Accuracy, 0x71ddff),
        PingKind::WatchOut => ("Watch out", Icon::Warning, 0xffcf5e),
    }
}

fn active(g: &Game) -> &[TeamPing] {
    if g.view.connected && g.history.cursor.is_none() && g.state().phase != Phase::Finished {
        &g.state().pings
    } else {
        &[]
    }
}

impl Layout {
    // These marks have no hit targets. The underlying counter, terrain
    // or minimap handles clicks exactly as it did before the ping.
    pub(super) fn field_pings(&mut self, g: &Game, space: &mut MarkerSpace) {
        for ping in active(g) {
            let (label, icon, tint) = style(ping.kind);
            let point = g.project(ping.pos);
            let visible = space.on_map(point, 10.) && !panel_at(g, point);
            let anchor = if visible {
                point
            } else {
                // Keep a direction cue when zoomed in, with the exact
                // location always available on the minimap.
                let bounds = g.field_rect().inflate(-18.);
                let delta = point - bounds.center();
                let scale = (delta.abs() / bounds.half_size()).max_element().max(1.);
                bounds.center() + delta / scale
            };
            let sender = if ping.owner == g.team() {
                "You".into()
            } else {
                format!("P{}", ping.sender + 1)
            };
            let width = match ping.kind {
                PingKind::EnemySpotted | PingKind::ArtilleryHere => 176.,
                PingKind::WatchOut => 148.,
                PingKind::Attack => 122.,
            };
            let rows = [18., 48., 78., 108.]
                .into_iter()
                .flat_map(|gap| [anchor.y - gap - 26., anchor.y + gap]);
            if let Some(tag) = space.reserve(anchor, vec2(width, 26.), rows, true) {
                self.caption_leader(anchor, tag, tint);
                let [x, y] = tag.min.to_array();
                self.text([x, y, width, 26.], "", 1., CLEAR, INK).edge = INK;
                self.text([x + 1., y + 1., 24., 24.], "", 1., INK, tint)
                    .icon = Some(icon);
                self.label(
                    [x + 32., y, width - 32., 25.],
                    format!("{sender}  ·  {label}"),
                    13.,
                    tint,
                );
                let remaining = 1. - ping.age as f32 / PING_TICKS as f32;
                self.block([x + 25., y + 24., (width - 25.) * remaining, 2.], tint);
            }
            if visible {
                self.ping_diamond(anchor, 8., tint);
                self.block([anchor.x - 2., anchor.y - 2., 4., 4.], tint);
                if !g.settings.reduced_flashes && ping.age < HZ {
                    self.ping_diamond(anchor, 10. + 18. * ping.age as f32 / HZ as f32, tint);
                }
            } else {
                let dir = (point - anchor).normalize_or_zero();
                for width in [-1., 1.] {
                    let end = anchor - 10. * dir + 8. * width * dir.perp();
                    self.stroke(anchor, end, 6., INK);
                    self.stroke(anchor, end, 3., tint);
                }
            }
        }
    }

    fn ping_diamond(&mut self, centre: Vec2, radius: f32, tint: u32) {
        let side = radius * std::f32::consts::SQRT_2;
        for (extra, color) in [(2., INK), (1., tint), (0., tint), (-1., INK)] {
            let size = side + extra;
            let p = centre - Vec2::splat(size * 0.5);
            let item = self.text([p.x, p.y, size, size], "", 1., CLEAR, CLEAR);
            item.rotation = Rot2::radians(std::f32::consts::FRAC_PI_4);
            item.edge = color;
        }
    }

    pub(super) fn minimap_pings(&mut self, g: &Game) {
        let map = mini(g);
        for ping in active(g) {
            let (_, icon, tint) = style(ping.kind);
            let point = map.center() + Vec2::from(ping.pos) * map.width() / g.map().size;
            let radius = if !g.settings.reduced_flashes && ping.age < HZ {
                11.
            } else {
                9.
            };
            let inset = Vec2::splat(radius);
            // Keep the centre at the true click location, including at gates.
            let p = point - inset;
            let item = self.text([p.x, p.y, 2. * radius, 2. * radius], "", 1., INK, tint);
            item.icon = Some(icon);
            item.edge = INK;
        }
    }
}

#[test]
fn a_team_ping_labels_the_sender_and_leaves_the_map_and_minimap_clickable() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    let pos = g.ground(g.field_rect().center());
    let cursor = g.project(pos);
    let before = hit(&g, cursor);
    let mut s = isle_rules::State::default();
    assert!(s.add_guest(0, s.decks[0].clone()));
    assert!(s.apply(
        2,
        crate::Order::Ping {
            kind: PingKind::EnemySpotted,
            pos
        }
    ));
    g.view.state = s.for_seat(0);
    let items = layout(&g);
    assert!(items.iter().any(|i| i.caption() == "P3  ·  Enemy spotted"));
    let location = mini(&g).center() + Vec2::from(pos) * mini(&g).width() / g.map().size;
    assert!(
        items
            .iter()
            .any(|i| i.icon == Some(icons::Icon::Optics) && i.rect.contains(location))
    );
    assert!(hit(&g, cursor) == before && hit(&g, location).is_none());
    let edge = g.map().size * 0.5;
    g.view.state.pings[0].pos = [-edge, edge];
    let corner = vec2(mini(&g).min.x, mini(&g).max.y);
    assert!(
        layout(&g)
            .iter()
            .any(|i| i.icon == Some(Icon::Optics) && i.rect.center() == corner)
    );
    g.history.cursor = Some(0);
    assert!(
        !layout(&g)
            .iter()
            .any(|i| i.caption().contains("Enemy spotted"))
    );
}
