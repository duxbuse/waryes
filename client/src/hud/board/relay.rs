//! Timed, public relay information. All clocks use the match tick so a
//! reconnect, a paused game and a replay seek show the same announcement.
use super::*;
use isle_rules::{
    RELAY_HOLD_TICKS, RELAY_REMINDER_TICKS, RELAY_SHIFT_METRES, RELAY_WARNING_TICKS, Relay,
};

fn announcement(r: &Relay, tick: u32) -> Option<&'static str> {
    if r.resolved {
        return None;
    }
    if tick < r.opens && r.opens - tick <= 7 * HZ {
        return Some("RELAY INBOUND");
    }
    [
        (RELAY_WARNING_TICKS, "RELAY IN 2 MIN"),
        (RELAY_REMINDER_TICKS, "RELAY IN 1 MIN"),
        (0, "RELAY OPEN"),
    ]
    .into_iter()
    .find_map(|(lead, text)| {
        let start = r.opens.checked_sub(lead)?;
        (tick >= start && tick - start < 12 * HZ).then_some(text)
    })
}

fn nearest_zone<'a>(g: &'a Game, r: &Relay) -> &'a maps::Zone {
    let p = Vec2::from(r.pos);
    g.map()
        .zones
        .iter()
        .min_by_key(|z| p.distance_squared(z.pos.into()).to_bits())
        .unwrap()
}

fn position(g: &Game, r: &Relay) -> String {
    let zone = nearest_zone(g, r);
    let offset = Vec2::from(r.pos) - Vec2::from(zone.pos);
    let sector = (offset.x.atan2(-offset.y) / std::f32::consts::FRAC_PI_4).round() as i32;
    let direction = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"][sector.rem_euclid(8) as usize];
    format!(
        "{:.1} km {direction} of {}",
        offset.length() / 1000.,
        zone.name
    )
}

impl Layout {
    pub(super) fn relay_marker(
        &mut self,
        g: &Game,
        r: &Relay,
        space: &mut MarkerSpace,
        action: Action,
    ) {
        let tick = g.state().tick;
        let safe = g.field_rect();
        let pull = r.pulling_team();
        let seconds = r.slide_ticks_left(tick).div_ceil(HZ);
        let moving = seconds > 0;
        let banner = if let Some(team) = pull {
            let direction = if team == 0 { "WEST" } else { "EAST" };
            let label = if moving {
                format!("ZONES MOVING   •   {RELAY_SHIFT_METRES} m {direction}   •   {seconds} s")
            } else {
                format!("ZONES MOVED   •   {RELAY_SHIFT_METRES} m {direction}")
            };
            Some((label, nearest_zone(g, r).pos))
        } else {
            announcement(r, tick).map(|title| (format!("{title}   •   {}", position(g, r)), r.pos))
        };
        if let Some((label, focus)) = banner {
            let top = safe.min.y + 24.;
            // Explain the corners briefly, then leave a compact countdown.
            let explain = moving && seconds > isle_rules::RELAY_SLIDE_TICKS / HZ - 5;
            let compact = moving && !explain;
            let height = if compact { 28. } else { 40. };
            let size = vec2(
                396_f32.min(safe.width() - 8.),
                if explain { 60. } else { height },
            );
            if let Some(rect) = space.reserve(
                vec2(safe.center().x, top),
                size,
                [
                    top,
                    top + 44.,
                    top + 88.,
                    top + 132.,
                    safe.max.y - size.y - 14.,
                ],
                true,
            ) {
                let [x, y] = rect.min.to_array();
                let (fg, bg) = if compact { (GOLD, INK) } else { (INK, GOLD) };
                let item = self.text([x, y, size.x, height], label, 15., fg, bg);
                item.action = Some(Action::Focus(focus));
                item.edge = INK;
                if explain {
                    self.text(
                        [x, y + 40., size.x, 20.],
                        "Capture inside moving borders · Gold marks the destination",
                        12.,
                        GOLD,
                        INK,
                    )
                    .action = Some(Action::Focus(focus));
                }
                if pull.is_some() {
                    return;
                }
            }
        }

        let p = g.project(r.pos);
        let wide = g.zoom < 1.5 && !r.resolved;
        let size = if wide {
            vec2(116., 24.)
        } else {
            vec2(172., 32.)
        };
        let slot = [space.field, safe].into_iter().find_map(|bounds| {
            let bounds = bounds.inflate(-3.);
            if bounds.width() < size.x || bounds.height() < size.y {
                return None;
            }
            let x =
                p.x.clamp(bounds.min.x + size.x / 2., bounds.max.x - size.x / 2.);
            // Clear the ring at tactical scale and the raised dish up close.
            let rim = 0.4 * isle_rules::RELAY_SIZE / g.metres_per_pixel();
            let gap = rim.clamp(
                if wide { 18. } else { 32. },
                0.3 * bounds.height().max(110.),
            );
            let y = (p.y - gap - size.y - if wide { 4. } else { 10. })
                .clamp(bounds.min.y, bounds.max.y - size.y);
            space.reserve(
                vec2(x, y),
                size,
                [y, y + 36., y - 36., p.y + 42., bounds.max.y - size.y],
                true,
            )
        });
        let Some(rect) = slot else { return };
        let (msg, tint) = if r.resolved {
            if let Some(team) = r.pulling_team() {
                (
                    if moving {
                        format!("Zones moving · {seconds} s")
                    } else {
                        format!("Zones shifted {RELAY_SHIFT_METRES} m")
                    },
                    TEAM[team],
                )
            } else {
                ("Relay denied".to_owned(), GOLD)
            }
        } else if g.cursor.is_some_and(|p| rect.contains(p)) {
            if r.can_pull(g.team()) {
                (format!("Pull zones {RELAY_SHIFT_METRES} m"), GOLD)
            } else {
                ("Deny zone shift".to_owned(), GOLD)
            }
        } else if r.opens > tick {
            (format!("RELAY   •   {}", clock(r.opens - tick)), GOLD)
        } else if r.contested {
            ("RELAY   •   Contested".to_owned(), GOLD)
        } else if let Some(side) = r.side {
            (
                format!(
                    "HOLD   {} / {} s",
                    r.held / HZ,
                    tick_seconds(RELAY_HOLD_TICKS)
                ),
                TEAM[side],
            )
        } else {
            (
                format!("OPEN   •   {}", clock(r.until.saturating_sub(tick))),
                GOLD,
            )
        };
        let item = self.text(
            [rect.min.x, rect.min.y, size.x, size.y],
            if wide {
                msg.replace("   •   ", " · ")
            } else {
                msg
            },
            if wide { 11. } else { 14. },
            tint,
            INK,
        );
        item.edge = GOLD;
        item.action = Some(action);
    }
}

#[test]
fn an_open_relay_leaves_the_waterfront_visible_on_the_full_map() {
    let mut g = Game {
        board: 3,
        ..default()
    };
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    g.zoom = 1.;
    g.focus_point([0., 0.]);
    let pos = [-2150., -1200.];
    g.view.state.tick = 645 * HZ;
    g.view.state.relay = Some(isle_rules::Relay {
        pos,
        opens: 600 * HZ,
        until: 900 * HZ,
        ..default()
    });
    let label = |g: &Game| {
        layout(g)
            .into_iter()
            .find(|i| i.action == Some(Action::Target(pos)))
            .unwrap()
    };
    let item = label(&g);
    assert!(item.content.contains("04:15"));
    assert!(item.rect.width() <= 120. && (22.0..=26.).contains(&item.rect.height()));
    g.cursor = Some(item.rect.center());
    assert_eq!(label(&g).rect, item.rect);
    assert!(hit(&g, item.rect.center()) == item.action);
}
