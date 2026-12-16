use super::*;
use crate::orders::{CATEGORIES, PAGE};
use isle_rules::{Control, INCOME_TICKS, Unit};

pub(crate) fn mini(g: &Game) -> Rect {
    Rect::new(
        g.size.x - 224.,
        g.size.y - 224.,
        g.size.x - 16.,
        g.size.y - 16.,
    )
}
pub(crate) fn panel_at(g: &Game, p: Vec2) -> bool {
    !g.field_rect().contains(p)
}
pub(crate) fn roster_area(g: &Game) -> Rect {
    if g.docked() {
        Rect::new(12., g.size.y - 372., 800., g.size.y - 104.)
    } else {
        Rect::new(12., 70., 242., 706.)
    }
}
struct PlaceInfo {
    title: &'static str,
    kind: &'static str,
    detail: String,
    note: String,
}

fn inspect_ground(g: &Game, p: Vec2, radar: bool) -> Option<PlaceInfo> {
    let map = g.map();
    let scale = map.size / 100.;
    let rail = crate::terrain::railway(g.map_id());
    // Three minimap pixels are enough to find a small village or a dam.
    let radius = if radar {
        map.size * 3. / mini(g).width()
    } else {
        0.
    };
    let site = if radar {
        map.buildings
            .iter()
            .enumerate()
            .filter_map(|(i, b)| {
                let d = (Vec2::from(b.pos) - p).abs();
                (d.max_element() <= radius).then_some((i, d.length_squared()))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    } else {
        g.state()
            .building_at(p.into())
            .filter(|&i| i < map.buildings.len())
            .or_else(|| map.structure_at(p.into()))
    };
    if let Some(i) = site {
        let b = &map.buildings[i];
        let supply = map.supply(i);
        let detail = if b.settlement.is_farm() {
            let (homes, fields) = crate::terrain::farm_counts(g.map_id(), i);
            format!("{homes} homes  ·  {fields} fields")
        } else if let Some(line) = rail
            .routes
            .iter()
            .filter(|line| [line.from, line.to].contains(&i))
            .min_by(|a, z| {
                let distance = |line: &crate::terrain::Route| {
                    let end = if line.from == i {
                        line.path.first()
                    } else {
                        line.path.last()
                    };
                    end.unwrap().distance_squared(p)
                };
                distance(a).total_cmp(&distance(z))
            })
        {
            let next = if i == line.from { line.to } else { line.from };
            format!("Rail  ·  {}", map.buildings[next].name)
        } else {
            let nearest = rail.stops.iter().min_by(|a, z| {
                a.at.distance_squared(b.pos.into())
                    .total_cmp(&z.at.distance_squared(b.pos.into()))
            })?;
            format!("Station  ·  {}", map.buildings[nearest.id].name)
        };
        return Some(PlaceInfo {
            title: b.name,
            kind: b.settlement.label(),
            detail,
            note: format!("Water  ·  {}", supply.name),
        });
    }
    let position = p.to_array();
    if let Some(park) = map.park_at(position) {
        return Some(PlaceInfo {
            title: park.name,
            kind: park.label(),
            detail: format!("{:.1} km² protected", park.area_km2(scale)),
            note: if park.is_national() {
                "Ranger station"
            } else if park.is_forest() {
                "Woodland trail"
            } else {
                "Nature trail"
            }
            .into(),
        });
    }
    if let Some(r) = map.reservoirs.iter().find(|r| {
        r.contains(position, scale) || p.distance(Vec2::from(r.dam(scale))) <= radius.max(140.)
    }) {
        let served: Vec<_> = map
            .buildings
            .iter()
            .enumerate()
            .filter(|(i, _)| std::ptr::eq(map.supply(*i), r))
            .map(|(_, site)| site)
            .collect();
        let main = served
            .iter()
            .max_by_key(|b| (b.settlement.is_city(), !b.settlement.is_farm()))?;
        return Some(PlaceInfo {
            title: r.name,
            kind: if r.metropolitan {
                "City reservoir"
            } else {
                "Town reservoir"
            },
            detail: format!("Supplies {}", main.name),
            note: if served.len() > 1 {
                format!("{} settlements served", served.len())
            } else {
                "Municipal supply".into()
            },
        });
    }
    let tolerance = if radar {
        radius * 0.62
    } else {
        (6. * g.metres_per_pixel()).clamp(22., 250.)
    };
    let close = |path: &[Vec2]| {
        path.array_windows::<2>()
            .filter_map(|&[a, b]| {
                let d = b - a;
                let nearest = a + d * ((p - a).dot(d) / d.length_squared()).clamp(0., 1.);
                let distance = nearest.distance_squared(p);
                (distance <= tolerance * tolerance).then_some(distance)
            })
            .min_by(f32::total_cmp)
    };
    if let Some(route) = rail
        .routes
        .iter()
        .find(|r| close(&r.path).is_some())
        .or_else(|| {
            let i = rail.stops.iter().find(|s| s.contains(p))?.id;
            rail.routes.iter().find(|r| r.from == i || r.to == i)
        })
    {
        return Some(PlaceInfo {
            title: route.goods,
            kind: if !map.ground(position) {
                "Rail bridge only"
            } else {
                "Freight railway"
            },
            detail: map.buildings[route.from].name.into(),
            note: format!("↔  {}", map.buildings[route.to].name),
        });
    }
    if let Some(exit) = rail.extensions.iter().find(|e| close(&e.path).is_some()) {
        return Some(PlaceInfo {
            title: exit.line,
            kind: "Freight railway",
            detail: map.buildings[exit.from].name.into(),
            note: "↔  Beyond the map".into(),
        });
    }
    if !radar && g.metres_per_pixel() > 45. {
        return None;
    }
    let (_, town) = crate::terrain::water_mains(g.map_id())
        .iter()
        .filter_map(|m| close(&m.path).map(|d| (d, m.town)))
        .min_by(|a, b| a.0.total_cmp(&b.0))?;
    Some(PlaceInfo {
        title: "Water main",
        kind: "Municipal supply",
        detail: map.supply(town).name.into(),
        note: format!("→  {}", map.buildings[town].name),
    })
}

fn inspected_place(g: &Game) -> Option<PlaceInfo> {
    let field = g.field_rect();
    if let Some(pos) = g.cursor {
        let radar = mini(g);
        if radar.contains(pos) {
            return inspect_ground(
                g,
                (pos - radar.center()) * (g.map().size / radar.width()),
                true,
            );
        }
        if field.contains(pos)
            && let Some(place) = inspect_ground(g, g.ground(pos).into(), false)
        {
            return Some(place);
        }
    }
    if field.width() * g.metres_per_pixel() <= 20000. {
        return inspect_ground(g, g.ground(field.center()).into(), false);
    }
    None
}
fn tint(z: &Control) -> u32 {
    if z.contested {
        GOLD
    } else {
        z.owner.map_or(IVORY, |i| TEAM[i])
    }
}
fn clock(t: u32) -> String {
    let n = t.div_ceil(HZ);
    format!("{:02}:{:02}", n / 60, n % 60)
}

impl Layout {
    pub(super) fn board(&mut self, g: &Game) {
        let [w, h] = g.size.to_array();
        let mid = w / 2.;
        let s = g.state();
        let t = g.team();
        self.markers(g);
        if let Some(preview) = g.sight {
            let p = g.field_rect().min + Vec2::splat(8.);
            let x = p.x;
            let y = p.y;
            let h = if preview.optics.is_some() { 82. } else { 166. };
            self.block([x, y, 182., h], INK);
            self.label(
                [x + 10., y + 4., 160., 23.],
                "C     LINE OF SIGHT",
                13.,
                GOLD,
            );
            self.label([x + 10., y + 26., 82., 20.], "●  Visible", 13., 0x7ec5ff);
            self.label([x + 92., y + 26., 84., 20.], "●  Blocked", 13., 0xff8179);
            let mut row = y + 51.;
            for (i, (name, radius, tint)) in crate::sight::RINGS.into_iter().enumerate() {
                if preview.optics.is_some_and(|k| k != i) {
                    continue;
                }
                let tint = if preview.optics.is_some() {
                    0x7ec5ff
                } else {
                    tint
                };
                self.block([x + 11., row + 8., 12., 3.], tint);
                self.label([x + 30., row, 86., 20.], name, 13., IVORY);
                self.label([x + 119., row, 58., 20.], format!("{radius} m"), 13., MUTED);
                row += 21.;
            }
        }
        let distance = g.grid_metres();
        let width = distance / g.metres_per_pixel();
        let left = 323. - width * 0.5;
        let units = if distance >= 1000. {
            format!("{} km", distance / 1000.)
        } else {
            format!("{distance} m")
        };
        self.block([250., 12., 146., 51.], INK);
        self.text([250., 14., 146., 24.], units, 14., IVORY, CLEAR);
        self.block([left, 47., width, 2.], GOLD);
        for x in [left, left + width * 0.5, left + width] {
            self.block([x - 1., 42., 2., 9.], GOLD);
        }
        self.small(
            [mid + 245., 12., (w - mid - 577.).min(125.), 51.],
            "Inspect",
            Action::Inspect,
            false,
        );
        self.block([12., 12., 230., 51.], INK);
        self.label([23., 13., 210., 26.], g.map().name, 17., IVORY);
        self.label(
            [23., 38., 210., 22.],
            format!(
                "{}   /   {} KM    •    R{:02}",
                SIDE[t],
                g.map().size as u32 / 1000,
                s.round
            ),
            12.,
            TEAM[t],
        );
        self.block([mid - 239., 12., 478., 52.], INK);
        for i in 0..2 {
            let x = mid - 231. + i as f32 * 295.;
            self.block([x, 17., 166., 3.], TEAM[i]);
            self.text(
                [x, 21., 167., 39.],
                format!("{}    {}", SIDE[i], s.scores[i]),
                18.,
                TEAM[i],
                CLEAR,
            );
        }
        self.text(
            [mid - 62., 14., 124., 29.],
            clock(s.duration().saturating_sub(s.tick)),
            21.,
            IVORY,
            NAVY,
        );
        self.text(
            [mid - 62., 42., 124., 20.],
            if s.overtime {
                "OVERTIME".into()
            } else {
                format!("{} TO WIN", s.goal())
            },
            11.,
            GOLD,
            NAVY,
        );
        let (status, tint) = link(g);
        self.text([w - 326., 13., 205., 45.], status, 14., tint, INK);
        self.small([w - 114., 13., 102., 45.], "F1   Menu", Action::Menu, false);
        if g.docked() {
            let y = g.field_rect().max.y;
            self.block([0., y, w, h - y], 0x0a1118);
            self.block([12., y, w - 24., 1.], RAISED);
            if g.history.cursor.is_none() {
                self.terrain_readout(g);
            }
        }
        self.minimap(g);
        if let Some(i) = g.history.cursor {
            self.block([mid - 348., h - 106., 696., 90.], INK);
            let fraction = i as f32 / g.history.frames.len().saturating_sub(1).max(1) as f32;
            self.block([mid - 333., h - 92., 666., 5.], RAISED);
            self.block([mid - 333., h - 92., 666. * fraction, 5.], GOLD);
            self.block([mid - 337. + 666. * fraction, h - 96., 8., 13.], IVORY);
            self.text([mid - 333., h - 102., 666., 24.], "", 1., CLEAR, CLEAR)
                .action = Some(Action::Scrub);
            self.label(
                [mid - 334., h - 73., 226., 48.],
                format!("REPLAY    {}    /    {}×", clock(s.tick), g.speed),
                16.,
                GOLD,
            );
            self.0.last_mut().unwrap().action = Some(Action::Speed);
            for (i, (text, act)) in [
                ("−10s", Action::Seek(-10)),
                (if g.paused { "Play" } else { "Pause" }, Action::Pause),
                ("+10s", Action::Seek(10)),
                ("Result", Action::EndReplay),
            ]
            .into_iter()
            .enumerate()
            {
                self.small(
                    [mid - 89. + i as f32 * 108., h - 70., 100., 43.],
                    text,
                    act,
                    false,
                );
            }
            return;
        }
        self.roster(g);
        let start = self.0.len();
        self.details(g);
        if g.docked() {
            // The inspector and wave editor share the same local coordinates.
            let shift = vec2(-240., h - 442.);
            for item in &mut self.0[start..] {
                item.rect.min += shift;
                item.rect.max += shift;
            }
        }
        self.toolbar(g);
        if !g.can_order() {
            for i in &mut self.0 {
                if !matches!(
                    i.action,
                    Some(Action::Menu | Action::ResetView | Action::Inspect | Action::Zoom(_))
                ) {
                    i.action = None;
                }
            }
        }
    }
    fn markers(&mut self, g: &Game) {
        let s = g.state();
        let mut bars = Vec::new();
        if let Some(r) = &s.relay {
            let p = g.project(r.pos);
            let (msg, tint) = if let Some(n) = r.recovered {
                (format!("Recovered  +{n}"), r.side.map_or(GOLD, |i| TEAM[i]))
            } else if r.opens > s.tick {
                (
                    format!("Relay opens  {}s", (r.opens - s.tick).div_ceil(HZ)),
                    GOLD,
                )
            } else if r.contested {
                ("Relay contested".into(), GOLD)
            } else if let Some(side) = r.side {
                (format!("Relay   {} / 15s", r.held / HZ), TEAM[side])
            } else {
                (
                    format!(
                        "Relay expires  {}s",
                        r.until.saturating_sub(s.tick).div_ceil(HZ)
                    ),
                    GOLD,
                )
            };
            let field = g.field_rect();
            let x = p.x.clamp(field.min.x + 77., field.max.x - 77.);
            let y = (p.y - 44.).clamp(field.min.y + 2., field.max.y - 58.);
            bars.push(Rect::new(x - 74., y, x + 74., y + 26.));
            self.text([x - 74., y, 148., 26.], msg, 12., tint, INK)
                .action = Some(Action::Target(r.pos));
        }
        for (zone, c) in g.map().zones.iter().zip(&s.zones) {
            let [x, y] = g.project(zone.pos).to_array();
            let mut top = y - 24. - (11. / g.metres_per_pixel()).max(22.);
            if panel_at(g, vec2(x, top)) {
                continue;
            }
            let label = if c.contested {
                format!("{}  !", zone.name)
            } else {
                format!("{}  +{}", zone.name, zone.points)
            };
            let w = label.chars().count() as f32 * 7.6 + 14.;
            if bars.iter().any(|&r| {
                Rect::new(x - w / 2., top, x + w / 2., top + 26.)
                    .intersect(r)
                    .area()
                    > 0.
            }) {
                top = y + 18.;
            }
            bars.push(Rect::new(x - w / 2., top, x + w / 2., top + 26.));
            self.text([x - w / 2., top, w, 23.], label, 12., tint(c), INK)
                .action = Some(Action::Target(zone.pos));
            if let Some(team) = c.capturing {
                self.block([x - w / 2., top + 22., w * c.progress, 4.], TEAM[team]);
            }
        }

        for u in s.units.iter().filter(|u| u.mounted.is_none() && u.hp > 0.) {
            let pos = g.displayed.get(&u.id).copied().unwrap_or(u.pos.into());
            let [x, y] = crate::field::unit_anchor(g, u, pos.into()).to_array();
            let selected = g.selected.contains(&u.id);
            let kind = &catalog().units[u.kind];
            let mine = u.owner == g.team();
            let warm = if selected {
                GOLD
            } else if !mine && u.team == g.team() {
                GREEN
            } else {
                TEAM[u.team]
            };
            let top = y - 20. - crate::field::label_gap(g, u);
            if panel_at(g, vec2(x, top)) {
                continue;
            }
            let attempts = if g.zoom < 1.5 { 2 } else { 3 };
            let Some(r) = [0., -20., -40.]
                .iter()
                .take(attempts)
                .map(|dy| Rect::new(x - 17., top + dy, x + 17., top + dy + 18.))
                .find(|r| {
                    !panel_at(g, r.min)
                        && !panel_at(g, r.max)
                        && !bars.iter().any(|&b| r.intersect(b).area() > 0.)
                })
            else {
                let pip = Rect::new(x - 3., y - 3., x + 3., y + 3.);
                if !bars.iter().any(|&b| pip.intersect(b).area() > 0.) {
                    self.block([x - 3., y - 3., 6., 6.], warm);
                }
                continue;
            };
            bars.push(r);
            let label = if u.routing {
                "!"
            } else if u.building.is_some() {
                "IN"
            } else {
                &kind.category
            };
            let tag = self.text(
                [r.min.x, r.min.y, 34., 15.],
                label,
                10.,
                if mine { INK } else { warm },
                if mine { warm } else { INK },
            );
            if g.can_order() && g.buying.is_none() && g.pending_group.is_empty() {
                tag.action = Some(Action::Select(u.id));
            }
            if !g.settings.show_health(selected) {
                continue;
            }
            self.block([r.min.x, r.min.y + 15., 34., 3.], INK);
            self.block(
                [
                    r.min.x,
                    r.min.y + 15.,
                    34. * (u.hp / kind.hp).clamp(0., 1.),
                    3.,
                ],
                warm,
            );
        }
        for (_, pos) in g.formation_preview() {
            let p = g.project(pos);
            if !panel_at(g, p) {
                self.block([p.x - 5., p.y - 5., 10., 10.], INK);
                self.block([p.x - 3., p.y - 3., 6., 6.], GREEN);
            }
        }
        if let (Some(a), Some(b)) = (g.drag, g.cursor) {
            let r = Rect::from_corners(a, b);
            for x in [r.min.x, r.max.x] {
                self.block([x, r.min.y, 1.5, r.height()], GOLD);
            }
            for y in [r.min.y, r.max.y] {
                self.block([r.min.x, y, r.width(), 1.5], GOLD);
            }
        }
    }
    fn terrain_readout(&mut self, g: &Game) {
        let x = g.size.x - 228.;
        let y = g.size.y - 372.;
        self.block([x, y, 216., 96.], INK);
        let Some(p) = g
            .cursor
            .filter(|&pos| !panel_at(g, pos))
            .map(|pos| g.ground(pos))
        else {
            self.label([x + 12., y + 7., 198., 24.], "TERRAIN", 12., GOLD);
            self.label(
                [x + 12., y + 31., 198., 54.],
                "Hover over the map to check a crossing.",
                14.,
                MUTED,
            );
            return;
        };
        let map = g.map();
        let (text, ink) = if p.iter().any(|n| n.abs() > map.size * 0.5) {
            ("Beyond map edge", MUTED)
        } else if !map.ground(p) {
            ("Open water", TEAM[0])
        } else if !map.walkable(p) {
            ("Solid obstacle", GOLD)
        } else if map.shore(p) < 0. {
            ("Causeway", GOLD)
        } else if let Some(id) = g.state().building_at(p) {
            (map.buildings.get(id).map_or("Dug in", |b| b.name), GOLD)
        } else if map.road(p) {
            ("Highway", GOLD)
        } else if map.paved(p) {
            ("Local road", GOLD)
        } else if map.cover(p) > 0.1 {
            ("Woodland", GREEN)
        } else {
            ("Open ground", IVORY)
        };
        self.label([x + 12., y + 6., 198., 30.], text, 17., ink);
        self.label(
            [x + 12., y + 34., 198., 26.],
            format!(
                "E  {:.1}     S  {:.1}  km",
                (p[0] + map.size * 0.5) / 1000.,
                (p[1] + map.size * 0.5) / 1000.
            ),
            13.,
            MUTED,
        );
        self.label(
            [x + 12., y + 60., 198., 26.],
            if map.walkable(p) {
                "Ground route"
            } else {
                "No ground route"
            },
            14.,
            ink,
        );
    }

    fn minimap(&mut self, g: &Game) {
        let r = mini(g);
        let x = r.min.x;
        let y = r.min.y;
        self.block([x - 4., y - 4., 216., 216.], INK);
        self.text([x, y, 208., 208.], "", 1., IVORY, NAVY).minimap = Some(g.map_id());
        if g.settings.fog
            && let Some(texture) = &g.fog_texture
        {
            self.text([x, y, 208., 208.], "", 1., IVORY, CLEAR).fog = Some(texture.clone());
        }
        let at = |p: Vec2| r.center() + p * 208. / g.map().size;
        for (zone, c) in g.map().zones.iter().zip(&g.state().zones) {
            let p = at(zone.pos.into());
            self.block([p.x - 5., p.y - 5., 10., 10.], tint(c));
        }
        for (gate, pos) in g.map().entries[g.team()].iter().enumerate() {
            let p = at((*pos).into());
            self.text(
                [p.x - 8., p.y - 8., 16., 16.],
                (gate + 1).to_string(),
                11.,
                INK,
                if g.gate == Some(gate) {
                    GOLD
                } else {
                    TEAM[g.team()]
                },
            );
        }
        for u in g.state().units.iter().filter(|u| u.mounted.is_none()) {
            let p = at(u.pos.into());
            self.block(
                [p.x - 2., p.y - 2., 4., 4.],
                if g.selected.contains(&u.id) {
                    GOLD
                } else if u.team == g.team() && u.owner != g.team() {
                    GREEN
                } else {
                    TEAM[u.team]
                },
            );
        }
        if let Some(relay) = &g.state().relay {
            let p = at(relay.pos.into());
            self.text([p.x - 9., p.y - 9., 18., 18.], "R", 11., INK, GOLD);
        }
        let area = g.visible_world();
        let v = Rect::from_corners(at(area.min / g.scale()), at(area.max / g.scale())).intersect(r);
        // At street scale the view itself can be smaller than a minimap pixel.
        // Mark the centre separately without overstating the visible area.
        if v.width() < 9.0 {
            let p = v.center();
            for d in [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y] {
                let c = p + d * 6.;
                let half = Vec2::splat(1.) + d.abs() * 2.;
                self.block([c.x - half.x, c.y - half.y, half.x * 2., half.y * 2.], GOLD);
            }
        }
        for x in [v.min.x, v.max.x] {
            self.block([x, v.min.y, 1., v.height()], MUTED);
        }
        for y in [v.min.y, v.max.y] {
            self.block([v.min.x, y, v.width(), 1.], MUTED);
        }
        self.small([x, y - 42., 47., 31.], "−", Action::Zoom(0.77), false);
        self.small(
            [x + 53., y - 42., 101., 31.],
            "Home",
            Action::ResetView,
            false,
        );
        self.small([x + 160., y - 42., 48., 31.], "+", Action::Zoom(1.3), false);
    }
    fn roster(&mut self, g: &Game) {
        let s = g.state();
        let team = g.team();
        let deck = g.deck();
        let lobby = s.phase == Phase::Lobby;
        let rect = roster_area(g);
        let dock = g.docked();
        let y = rect.min.y;
        self.block([rect.min.x, y, rect.width(), rect.height()], INK);
        if lobby && g.can_order() && !s.units.iter().any(|u| u.owner == team) {
            self.small([20., y + 4., 24., 24.], "‹", Action::Deck(-1), false);
            self.text(
                [46., y + 3., 161., 27.],
                short(&deck.name, 19),
                12.,
                TEAM[team],
                NAVY,
            );
            self.small([209., y + 4., 24., 24.], "›", Action::Deck(1), false);
        } else {
            self.label(
                [23., y + 3., 212., 27.],
                short(&deck.name, 24),
                14.,
                TEAM[team],
            );
        }
        self.label(
            [23., y + 32., 110., 30.],
            format!("{} cr", s.credits[team]),
            21.,
            GOLD,
        );
        let next = (INCOME_TICKS - s.tick % INCOME_TICKS).div_ceil(HZ);
        self.text(
            [131., y + 32., 102., 29.],
            if lobby {
                "DEPLOY".into()
            } else if s.tick / INCOME_TICKS + 1 < s.regulation() / INCOME_TICKS {
                format!("+200 in {next}s")
            } else {
                "Final wave".into()
            },
            13.,
            MUTED,
            NAVY,
        );
        for (i, c) in CATEGORIES.iter().enumerate() {
            self.text(
                if dock {
                    [255. + i as f32 * 60., y + 9., 55., 32.]
                } else {
                    [
                        21. + (i % 5) as f32 * 43.,
                        139. + (i / 5) as f32 * 27.,
                        40.,
                        24.,
                    ]
                },
                *c,
                12.,
                if g.category == i { INK } else { IVORY },
                if g.category == i { GOLD } else { RAISED },
            )
            .action = Some(Action::Category(i));
        }
        let cards = g.cards();
        for (row, &n) in cards.iter().skip(g.page * PAGE).take(PAGE).enumerate() {
            let c = deck.cards[n];
            let u = &catalog().units[c.unit];
            let (x, y, width, height) = if dock {
                (
                    255. + (row / 4) as f32 * 271.,
                    y + 52. + (row % 4) as f32 * 53.,
                    264.,
                    47.,
                )
            } else {
                (20., 198. + row as f32 * 40., 214., 37.)
            };
            let text_y = y + (height - 37.) / 2.;
            let active = g.buying == Some(n);
            let count = g.available(n);
            self.text(
                [x, y, width, height],
                "",
                1.,
                IVORY,
                if active { RAISED } else { NAVY },
            )
            .action = Some(Action::Card(n));
            self.label(
                [x + 7., text_y, width - 56., 20.],
                short(&u.name, 17),
                13.,
                if count == 0 {
                    MUTED
                } else if active {
                    GOLD
                } else {
                    IVORY
                },
            );
            self.text(
                [x + width - 58., text_y + 1., 54., 19.],
                c.cost().to_string(),
                13.,
                if c.cost() <= s.credits[team] {
                    GOLD
                } else {
                    MUTED
                },
                CLEAR,
            );
            let mount = c
                .transport
                .map(|id| short(&catalog().units[id].name, 14))
                .unwrap_or_else(|| u.category.clone());
            self.label(
                [x + 7., text_y + 18., width - 49., 18.],
                format!(
                    "{}  •  {}{}",
                    mount,
                    ["T", "V", "E"][c.veterancy.min(2) as usize],
                    if u.forward > 0. {
                        format!(" +{}k", u.forward / 1000.)
                    } else {
                        String::new()
                    }
                ),
                11.,
                MUTED,
            );
            self.text(
                [x + width - 49., text_y + 17., 45., 18.],
                format!("×{count}"),
                12.,
                TEAM[team],
                CLEAR,
            );
        }
        let pages = cards.len().div_ceil(PAGE).max(1);
        let pages_y = if dock { y + 76. } else { 521. };
        self.small([21., pages_y, 47., 27.], "‹", Action::Page(-1), false);
        self.text(
            [72., pages_y, 114., 27.],
            format!("{}   /   {pages}", g.page + 1),
            13.,
            MUTED,
            NAVY,
        );
        self.small([190., pages_y, 43., 27.], "›", Action::Page(1), false);
        self.label([23., pages_y + 30., 206., 25.], "GROUPS", 12., MUTED);
        for (i, group) in deck.groups.iter().enumerate() {
            self.small(
                [21., pages_y + 57. + i as f32 * 30., 212., 27.],
                short(&group.name, 24),
                Action::Group(i),
                false,
            );
        }
    }

    fn details(&mut self, g: &Game) {
        let x = g.size.x - 228.;
        let s = g.state();
        self.block([x, 70., 216., 357.], INK);
        if s.phase == Phase::Lobby {
            if g.can_order() {
                let count = s.units.iter().filter(|u| u.owner == g.team()).count();
                if count > 0 {
                    self.text(
                        [x + 8., 79., 200., 37.],
                        format!("{count} units deployed"),
                        14.,
                        GREEN,
                        NAVY,
                    );
                } else {
                    self.small(
                        [x + 8., 79., 200., 37.],
                        "Deploy starter   [P]",
                        Action::Starter,
                        false,
                    );
                }
                self.small(
                    [x + 8., 122., 200., 31.],
                    "Reset deployment",
                    Action::Reset,
                    false,
                );
                self.button(
                    [x + 8., 159., 200., 40.],
                    if g.session.is_some() {
                        "Ready"
                    } else {
                        "Start battle"
                    },
                    Action::Vote,
                    true,
                );
            } else {
                self.text(
                    [x + 9., 80., 198., 108.],
                    if !s.ready[g.seat()] {
                        "Synchronising your deck…".to_string()
                    } else {
                        let guests = s.cpu.iter().filter(|c| c.human);
                        let ready = guests.clone().filter(|c| c.ready).count()
                            + s.ready.iter().filter(|r| **r).count();
                        format!(
                            "Ready   {ready} / {}   •   Waiting for deployment",
                            guests.count() + 2
                        )
                    },
                    16.,
                    GREEN,
                    NAVY,
                );
            }
        } else {
            self.small(
                [x + 8., 79., 200., 36.],
                if g.wave.confirmed {
                    "Edit confirmed wave"
                } else if g.wave.editing {
                    "Finish planning"
                } else if g.wasd_orders() {
                    "Plan wave   [W]"
                } else {
                    "Plan wave"
                },
                Action::Plan,
                g.wave.editing,
            );
            if !g.wave.items.is_empty() {
                let budget = g.wave_budget();
                let note = match budget {
                    Some((0, cash)) => format!("{} cr · Now · {cash} left", g.wave_cost()),
                    Some((n, cash)) => format!(
                        "{} cr · {n} wave{} · {cash} left",
                        g.wave_cost(),
                        if n == 1 { "" } else { "s" }
                    ),
                    None if g.wave.items.len() > 64 => "64 orders per wave".into(),
                    None => format!("{} cr · Insufficient funds", g.wave_cost()),
                };
                self.text([x + 8., 117., 200., 24.], note, 12., GOLD, CLEAR);
                if g.wave.confirmed {
                    self.text(
                        [x + 8., 144., 200., 29.],
                        format!("Confirmed · {} orders", g.wave.items.len()),
                        14.,
                        GREEN,
                        CLEAR,
                    );
                } else if budget.is_some() {
                    self.small(
                        [x + 8., 144., 200., 29.],
                        format!("Confirm wave  ({})", g.wave.items.len()),
                        Action::ConfirmWave,
                        true,
                    );
                } else {
                    self.text(
                        [x + 8., 144., 200., 29.],
                        "Reduce wave size",
                        14.,
                        TEAM[1],
                        NAVY,
                    );
                }
                self.small([x + 8., 178., 97., 25.], "Undo", Action::Undo, false);
                self.small(
                    [x + 111., 178., 97., 25.],
                    "Clear",
                    Action::ClearWave,
                    false,
                );
            } else {
                let d = s.deliveries.iter().min_by_key(|d| d.tick);
                self.text(
                    [x + 8., 122., 200., 31.],
                    if let Some(d) = d {
                        format!(
                            "{} inbound   /   {}s",
                            s.deliveries.len(),
                            d.tick.saturating_sub(s.tick).div_ceil(HZ)
                        )
                    } else {
                        "No arrivals pending".into()
                    },
                    14.,
                    MUTED,
                    NAVY,
                );
                if g.room == Room::Practice {
                    self.small(
                        [x + 8., 164., 95., 32.],
                        if g.paused { "Resume" } else { "Pause" },
                        Action::Pause,
                        g.paused,
                    );
                    self.small(
                        [x + 109., 164., 99., 32.],
                        format!("{}× speed", g.speed),
                        Action::Speed,
                        false,
                    );
                }
            }
        }
        self.block([x + 10., 211., 196., 1.], RAISED);
        if s.phase == Phase::Playing && (g.buying.is_some() || !g.pending_group.is_empty()) {
            let cards = g.buying.as_slice().iter().chain(&g.pending_group);
            let total = cards
                .clone()
                .map(|&i| g.deck().cards[i].cost())
                .sum::<u32>();
            let label = if let Some(i) = g.buying {
                let c = g.deck().cards[i];
                short(&catalog().units[c.unit].name, 24)
            } else {
                format!("{} reinforcements", cards.count())
            };
            self.label([x + 10., 217., 196., 36.], label, 14., GOLD);
            self.label(
                [x + 10., 254., 196., 24.],
                format!("{total} cr     /     ENTRY POINT"),
                12.,
                MUTED,
            );
            for i in 0usize..4 {
                let gate = i.checked_sub(1);
                self.small(
                    [x + 10. + i as f32 * 50., 282., 46., 29.],
                    ["Auto", "1", "2", "3"][i],
                    Action::Gate(gate),
                    g.gate == gate,
                );
            }
            self.label([x + 10., 320., 196., 24.], "ARRIVAL ORDER", 12., MUTED);
            for (i, mode) in [Mode::Move, Mode::Fast, Mode::Reverse, Mode::Attack]
                .into_iter()
                .enumerate()
            {
                self.small(
                    [
                        x + 10. + (i % 2) as f32 * 100.,
                        348. + (i / 2) as f32 * 34.,
                        96.,
                        30.,
                    ],
                    ["Move", "Fast", "Reverse", "Attack"][i],
                    Action::Mode(mode),
                    g.mode == mode,
                );
            }
        } else if g.wave.editing && !g.wave.items.is_empty() {
            let page = g.wave.page;
            let pages = g.wave.items.len().div_ceil(4);
            self.small([x + 10., 219., 36., 30.], "‹", Action::WavePage(-1), false);
            self.text(
                [x + 48., 219., 119., 30.],
                format!("DRAFT   {} / {pages}", page + 1),
                12.,
                GOLD,
                NAVY,
            );
            self.small([x + 170., 219., 36., 30.], "›", Action::WavePage(1), false);
            for (i, item) in g.wave.items.iter().enumerate().skip(page * 4).take(4) {
                let card = g.deck().cards[item.card];
                let y = 255. + (i % 4) as f32 * 41.;
                self.label(
                    [x + 11., y, 157., 18.],
                    short(&catalog().units[card.unit].name, 18),
                    12.,
                    IVORY,
                );
                let gate = item
                    .gate
                    .map_or_else(|| "Auto".into(), |i| format!("Gate {}", i + 1));
                self.label(
                    [x + 11., y + 18., 157., 17.],
                    format!("{} cr · {gate} · {:?}", card.cost(), item.movement),
                    11.,
                    MUTED,
                );
                self.small([x + 173., y, 32., 34.], "×", Action::DropOrder(i), false);
            }
        } else if let Some(card) = g.buying {
            let c = g.deck().cards[card];
            let u = &catalog().units[c.unit];
            self.label([x + 11., 219., 194., 42.], short(&u.name, 34), 15., GOLD);
            self.label(
                [x + 11., 264., 194., 40.],
                c.transport
                    .map(|i| format!("+ {}", catalog().units[i].name))
                    .unwrap_or_else(|| u.category.clone()),
                13.,
                IVORY,
            );
            for (i, t) in [
                format!("{} HP   /   {} km/h", u.hp, u.road),
                format!("Vision   {} m", u.sight),
                format!("Stock   {}   /   {} cr", g.available(card), c.cost()),
                format!("Forward   +{} m", u.forward),
            ]
            .iter()
            .enumerate()
            {
                self.label([x + 11., 309. + i as f32 * 25., 195., 25.], t, 14., MUTED);
            }
        } else if let Some(u) = g.selected.first().and_then(|&id| g.unit(id)) {
            self.inspector(g, x, u);
        } else {
            if let Some(place) = inspected_place(g) {
                self.label([x + 11., 218., 194., 30.], place.title, 17., GOLD);
                self.label([x + 11., 248., 194., 25.], place.kind, 15., IVORY);
                self.label([x + 11., 278., 194., 26.], place.detail, 13., MUTED);
                self.label([x + 11., 304., 194., 26.], place.note, 13., MUTED);
            } else {
                self.label([x + 11., 218., 200., 28.], "ORDERS", 13., GOLD);
                self.label(
                    [x + 11., 249., 193., 94.],
                    if s.phase == Phase::Lobby {
                        "Deploy a starter or pick a card and click behind your coloured line."
                    } else {
                        "Drag to select. Right-click to move. Hold Shift to queue orders."
                    },
                    15.,
                    IVORY,
                );
            }
            self.label([x + 11., 341., 193., 24.], "WASD    Pan camera", 14., MUTED);
            self.small(
                [x + 10., 371., 196., 37.],
                "Select all    Ctrl+A",
                Action::All,
                false,
            );
        }
    }
    fn inspector(&mut self, g: &Game, x: f32, u: &Unit) {
        let d = &catalog().units[u.kind];
        self.label(
            [x + 11., 218., 199., 26.],
            format!("{} SELECTED", g.selected.len()),
            13.,
            GOLD,
        );
        self.label([x + 11., 246., 196., 41.], short(&d.name, 38), 16., IVORY);
        let cargo = g.state().units.iter().find(|v| v.mounted == Some(u.id));
        let status = if let Some(passenger) = cargo {
            short(&catalog().units[passenger.kind].name, 23)
        } else if u.routing {
            "Routing".into()
        } else if u.returning {
            "Returning".into()
        } else if matches!(u.orders.first(), Some(Command::DigIn)) {
            format!(
                "Digging  /  {}s",
                (30 * HZ).saturating_sub(u.elapsed).div_ceil(HZ)
            )
        } else if let Some(site) = u.building.and_then(|i| g.state().building(i)) {
            format!(
                "{}   {:.0} HP",
                if site.defensive { "Dug in" } else { "Garrison" },
                site.hp
            )
        } else if u.return_fire {
            "Return fire only".into()
        } else if u.building.is_some() {
            "Garrisoned".into()
        } else if !u.path.is_empty() {
            "Moving".into()
        } else {
            "Holding".into()
        };
        for (i, t) in [
            format!("{:.0} / {} HP    •    Rank {}", u.hp, d.hp, u.veterancy + 1),
            format!("Morale  {:.0}   /   Supp. {:.0}", u.morale, u.suppression),
            format!(
                "Ammo  {}    •    Kills {}",
                u.ammo.iter().sum::<u32>(),
                u.kills
            ),
            status,
        ]
        .into_iter()
        .enumerate()
        {
            self.label([x + 11., 286. + i as f32 * 24., 195., 23.], t, 13., MUTED);
        }
        self.small(
            [x + 10., 389., 196., 29.],
            "Select all   /   Ctrl+A",
            Action::All,
            false,
        );
    }
    fn toolbar(&mut self, g: &Game) {
        let mid = if g.docked() { 406. } else { g.size.x * 0.5 };
        let y = g.size.y - 95.;
        let hold = g
            .selected
            .iter()
            .filter_map(|&id| g.unit(id))
            .all(|u| u.return_fire)
            && !g.selected.is_empty();
        let selected = g.wasd_orders();
        let row = [
            ("Move   M", Action::Mode(Mode::Move)),
            ("Fast   F", Action::Mode(Mode::Fast)),
            (
                if selected { "Attack   A" } else { "Attack" },
                Action::Mode(Mode::Attack),
            ),
            ("Reverse   R", Action::Mode(Mode::Reverse)),
            (
                if selected { "Stop   S" } else { "Stop" },
                Action::Command(Command::Stop),
            ),
            (
                if selected { "Dig in   D" } else { "Dig in" },
                Action::Command(Command::DigIn),
            ),
            ("Unload   E", Action::Command(Command::Unload)),
            ("Occupy   G", Action::Mode(Mode::Garrison)),
            ("Exit   U", Action::Command(Command::Ungarrison)),
            (
                if g.state().phase == Phase::Lobby {
                    "Refund   L"
                } else {
                    "Sell   X"
                },
                Action::Command(Command::Sell),
            ),
            (
                if hold { "Fire freely" } else { "Hold   H" },
                Action::Command(Command::ReturnFire(!hold)),
            ),
            ("Clear", Action::Clear),
        ];
        self.block([mid - 376., y, 752., 83.], INK);
        for (i, (title, a)) in row.into_iter().enumerate() {
            self.small(
                [
                    mid - 368. + (i % 6) as f32 * 123.,
                    y + 7. + (i / 6) as f32 * 37.,
                    119.,
                    32.,
                ],
                title,
                a,
                matches!(a, Action::Mode(mode) if mode==g.mode && (!g.selected.is_empty()||g.buying.is_some()||!g.pending_group.is_empty())),
            );
        }
        let (hint, compact) = if g.buying.is_some() || !g.pending_group.is_empty() {
            (
                "Click a destination   •   Shift repeats   •   Right-click or Esc cancels",
                "Shift repeats  •  Esc cancels",
            )
        } else if g.wave.editing {
            (
                "Choose a card or group, then click its destination.",
                "Pick cards and destinations",
            )
        } else if g.state().phase == Phase::Lobby && g.can_order() {
            if !g.state().units.iter().any(|u| u.owner == g.team()) {
                (
                    "Press P to deploy a starter group.",
                    "P   /   Deploy starter group",
                )
            } else {
                (
                    "Home shows all flags. Right-click an objective, then press Enter.",
                    "Home  •  Right-click a flag",
                )
            }
        } else {
            return;
        };
        if g.docked() {
            self.text([12., g.size.y - 406., 788., 28.], hint, 13., IVORY, INK);
        } else {
            self.text([g.size.x - 228., 431., 216., 21.], compact, 12., GOLD, INK);
        }
    }
}

#[test]
fn deployment_prompt_does_not_hide_the_southern_boundary() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Starter);
    for size in [vec2(1280., 720.), vec2(1280., 1563.)] {
        g.size = size;
        let mut layout = Layout::default();
        layout.toolbar(&g);
        let prompt = layout
            .0
            .iter()
            .find(|i| i.content.contains("Right-click"))
            .unwrap();
        assert!(prompt.rect.intersect(g.field_rect()).area() == 0.);
    }
}

#[test]
fn minimap_shades_the_map_below_markers_only_when_enabled() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.fog_texture = Some(Handle::default());
    for enabled in [true, false] {
        g.settings.fog = enabled;
        let mut layout = Layout::default();
        layout.minimap(&g);
        let base = layout
            .0
            .iter()
            .position(|item| item.minimap.is_some())
            .unwrap();
        let layer = layout.0.iter().position(|item| item.fog.is_some());
        assert_eq!(layer, enabled.then_some(base + 1));
        if let Some(index) = layer {
            assert_eq!(layout.0[index].rect, layout.0[base].rect);
            assert!(index + 1 < layout.0.len());
        }
    }
}

#[test]
fn minimap_uses_a_single_background_for_the_full_road_network() {
    for id in 0..maps::COUNT {
        let mut g = Game {
            board: id,
            ..default()
        };
        g.launch(Room::Practice);
        let mut layout = Layout::default();
        layout.minimap(&g);
        assert_eq!(
            layout
                .0
                .iter()
                .filter(|item| item.minimap == Some(id))
                .count(),
            1
        );
        assert!(
            layout.0.len() < 40,
            "static map geometry took {} UI nodes",
            layout.0.len()
        );
    }
}

#[test]
fn order_hints_follow_the_selection() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Starter);
    g.perform(Action::Vote);
    for has_selection in [true, false] {
        let mut layout = Layout::default();
        layout.board(&g);
        for title in ["Attack   A", "Stop   S", "Dig in   D", "Plan wave   [W]"] {
            assert_eq!(
                layout.0.iter().any(|item| item.content == title),
                has_selection
            );
        }
        assert_ne!(
            layout.0.iter().any(|item| item.content.contains("WASD")),
            has_selection
        );
        g.perform(Action::Clear);
    }
}

#[test]
fn settlement_names_and_roles_are_visible_on_wide_and_tall_screens() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Clear);
    for size in [vec2(1280., 720.), vec2(1280., 1563.)] {
        g.size = size;
        g.zoom = g.zoom_for_width(3200.);
        g.focus_point([-25000., -20000.]);
        let centre = mini(&g).center();
        let at = |id: usize| {
            centre + Vec2::from(g.map().buildings[id].pos) * mini(&g).width() / g.map().size
        };
        let village = at(1);
        let hub = at(17);
        let city_edge = at(23) + vec2(0., 2.8);
        for (cursor, expected) in [
            (
                Some(g.field_rect().center()),
                ["Barley Cross", "Grain village"],
            ),
            (Some(village), ["Barley Cross", "Grain village"]),
            (Some(hub), ["Weirbridge", "Market town"]),
            (Some(city_edge), ["Kingsreach", "Financial city"]),
            (None, ["Barley Cross", "Grain village"]),
        ] {
            g.cursor = cursor;
            let mut hud = Layout::default();
            hud.board(&g);
            for label in expected {
                assert!(
                    hud.0.iter().any(|i| i.content == label),
                    "missing {label} on {size}"
                );
            }
        }
    }
}

#[test]
fn atlas_inspector_identifies_supply_fields_parks_and_freight() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Clear);
    let map = g.map();
    for (point, label) in [
        ([-25000., -20000.], "fields"),
        ([-29000., 4000.], map.supply(22).name),
        ([-27480., 4872.], "Kingsreach"),
        (map.parks[0].centre(1000.), map.parks[0].name),
        (map.reservoirs[0].centre(1000.), map.reservoirs[0].name),
        ([400., -1700.], "Steel"),
        ([-16600., -47000.], "North line"),
    ] {
        g.zoom = g.zoom_for_width(2000.);
        g.focus_point(point);
        g.cursor = Some(g.field_rect().center());
        let mut hud = Layout::default();
        hud.board(&g);
        assert!(!hud.0.iter().any(|i| i.content.contains("1 other places")));
        assert!(
            hud.0.iter().any(|i| i.content.contains(label)),
            "missing {label} at {point:?}"
        );
    }
}

#[test]
fn inspect_the_main_between_a_pump_and_its_town() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Clear);
    g.zoom = g.zoom_for_width(2000.);
    let line = &crate::terrain::water_mains(0)[22];
    let p = line.path[0].lerp(line.path[1], 0.2);
    let tip = inspect_ground(&g, p, false).unwrap();
    assert_eq!(tip.title, "Water main");
    assert_eq!(tip.detail, g.map().supply(22).name);
    assert!(tip.note.contains(g.map().buildings[22].name));
}
