//! Shared by the selected unit and the read-only contact inspector.
use super::*;
use icons::Icon;
use isle_rules::catalog::UnitType;

fn reach(d: &UnitType) -> [f32; 3] {
    let mut ground = 0_f32;
    let mut helicopter = 0_f32;
    let mut plane = 0_f32;
    for w in d.weapons.iter().filter(|w| w.damage > 0.) {
        if w.ground {
            ground = ground.max(w.range);
        }
        if w.air {
            helicopter = helicopter.max(w.helicopter_range.unwrap_or(w.range));
            plane = plane.max(w.range);
        }
    }
    [ground, helicopter, plane]
}

// Only format the expanded values when the pointer is over the cell.
fn hint(icon: Icon, u: &Unit, allied: bool) -> (&'static str, String) {
    let d = &catalog().units[u.kind];
    match icon {
        Icon::Health => ("Health", format!("{:.1} of {} hit points", u.hp, d.hp)),
        Icon::Morale => {
            let mut text = format!("Current morale  {:.0} / 100", u.morale.ceil());
            if !d.weapons.is_empty() {
                text.push_str(&format!(
                    "\nSuppressed at {} or less.\nCannot fire while suppressed.",
                    Unit::SUPPRESSED_MORALE
                ));
            }
            if !u.train() && !u.evacuating() {
                text.push_str("\nRetreats at 0 morale.");
            }
            ("Morale", text)
        }
        Icon::Rank => (
            "Veterancy",
            format!(
                "Rank {}\nTurn {:+.1}%\nMorale recovery {:+.0}%",
                u.veterancy + 1,
                (d.turn_factor(u.veterancy) - 1.) * 100.,
                (d.recovery_factor(u.veterancy) - 1.) * 100.
            ),
        ),
        Icon::Ammo if !allied => ("Ammunition", "Hidden for enemy units".into()),
        Icon::Ammo if d.weapons.is_empty() => ("Ammunition", "Unarmed".into()),
        Icon::Ammo => (
            "Ammunition",
            format!(
                "{} of {} rounds",
                u.ammo.iter().sum::<u32>(),
                d.weapons.iter().map(|w| w.ammo).sum::<u32>()
            ),
        ),
        Icon::Kills => (
            "Points destroyed",
            format!(
                "Enemy value   {} pts\nUnits destroyed   {}",
                u.points_destroyed, u.kills
            ),
        ),
        Icon::Speed if d.can_fly() => ("Cruise speed", format!("{} km/h in flight", d.road)),
        Icon::Speed => (
            "Road / field speed",
            format!(
                "Road {}  ·  Field {} km/h",
                kmh(d.road * d.speed_factor(u.veterancy)),
                kmh(d.speed * d.speed_factor(u.veterancy))
            ),
        ),
        Icon::Armour => {
            let [f, s, r, t] = d.armor;
            (
                "Armour",
                format!("Front {f}    Side {s}\nRear {r}    Top {t}"),
            )
        }
        Icon::Optics => {
            let mut text = match d.ground_sight() {
                Some(m) => format!("Ground {m} m  ·  {}", d.optics),
                None => "Air contacts only".into(),
            };
            if let Some((label, m)) = crate::sight::air_ring(d) {
                text.push_str(&format!("\n{label} {m} m"));
            }
            text.push_str("\nStealth and cover cut range\nHold {Sight} on the map to preview");
            ("Sight range", text)
        }
        Icon::Range => {
            let lines = ["Ground", "Helicopters", "Planes"]
                .into_iter()
                .zip(reach(d))
                .filter(|(_, m)| *m > 0.)
                .map(|(name, m)| format!("{name}   {m} m"))
                .collect::<Vec<_>>();
            (
                "Max weapon range",
                if lines.is_empty() {
                    "Unarmed".into()
                } else {
                    lines.join("\n")
                },
            )
        }
        _ => unreachable!("command icon in unit stats"),
    }
}

impl Layout {
    // Keep the symbol and value adjacent for both the live inspector and
    // the deployment card. Neither captures clicks meant for the map.
    pub(super) fn metric(
        &mut self,
        [x, y, width, height]: [f32; 4],
        icon: Icon,
        value: impl Into<String>,
        color: u32,
        ink: u32,
    ) {
        self.text(
            [x, y + (height - 18.) * 0.5, 18., 18.],
            "",
            1.,
            color,
            CLEAR,
        )
        .icon = Some(icon);
        self.label(
            [x + 19., y, width - 20., height],
            value,
            if height <= 22. { 12. } else { 13. },
            ink,
        );
    }

    pub(super) fn unit_stats(&mut self, g: &Game, x: f32, u: &Unit) {
        let d = &catalog().units[u.kind];
        let left = x + 11.;
        self.label([left, 241., 194., 21.], &d.name, 15., IVORY);
        let health = (u.hp / d.hp).clamp(0., 1.);
        let health_tint = if health < 0.3 { TEAM[1] } else { GREEN };
        let morale_tint = if suppressed(u) || u.routing {
            GOLD
        } else {
            TEAM[u.team]
        };
        for (offset, fraction, color) in [
            (0., health, health_tint),
            (102., (u.morale / 100.).clamp(0., 1.), morale_tint),
        ] {
            self.block([left + offset, 283., 92., 2.], RULE);
            if fraction > 0. {
                self.block([left + offset, 283., 92. * fraction, 2.], color);
            }
        }

        if !d.weapons.is_empty() {
            let cutoff = left + 102. + 92. * Unit::SUPPRESSED_MORALE / 100.;
            self.block([cutoff - 1., 281., 2., 6.], GOLD);
        }

        let allied = u.team == g.team();
        let cursor = g
            .cursor
            .filter(|_| !g.airwing)
            .map(|p| p - details_shift(g));
        let mut hover = None;
        let mut stat = |icon, offset: f32, y: f32, width: f32, text: String, tint| {
            let start = left + offset;
            let meter = matches!(icon, Icon::Health | Icon::Morale);
            let height = if meter { 21. } else { 24. };
            let hot = cursor.is_some_and(|p| {
                Rect::new(start - 3., y, start + width - 3., y + height).contains(p)
            });
            if hot {
                self.block([start - 3., y + 1., width - 1., height - 2.], SELECTED);
                hover = Some((icon, y));
            }
            let ink = if meter {
                MUTED
            } else if icon == Icon::Speed && d.speed_factor(u.veterancy) > 1. {
                GREEN
            } else {
                IVORY
            };
            self.metric(
                [start, y, width, height],
                icon,
                text,
                if hot { GOLD } else { tint },
                ink,
            );
        };
        stat(
            Icon::Health,
            0.,
            262.,
            98.,
            format!("{:.1} / {} HP", u.hp, d.hp),
            health_tint,
        );
        stat(
            Icon::Morale,
            102.,
            262.,
            95.,
            format!("Morale  {:.0}", u.morale.ceil()),
            morale_tint,
        );
        stat(
            Icon::Rank,
            0.,
            288.,
            48.,
            (u.veterancy + 1).to_string(),
            GOLD,
        );
        // A filtered hostile snapshot has no ammunition count.
        let ammo = if allied {
            u.ammo.iter().sum::<u32>().to_string()
        } else {
            "—".into()
        };
        stat(Icon::Ammo, 48., 288., 68., ammo, MUTED);
        stat(
            Icon::Kills,
            116.,
            288.,
            81.,
            format!("{} pts", u.points_destroyed),
            MUTED,
        );
        let speed = if d.can_fly() {
            format!("{} km/h", d.road)
        } else {
            let boost = d.speed_factor(u.veterancy);
            format!("{:.0}/{:.0} km/h", d.road * boost, d.speed * boost)
        };
        // Leave space for fractional speeds or three-digit armour facings.
        let split = if speed.len() > 11 { 109. } else { 98. };
        stat(Icon::Speed, 0., 312., split, speed, GREEN);
        let [front, side, rear, _] = d.armor;
        stat(
            Icon::Armour,
            split,
            312.,
            197. - split,
            format!("{front}/{side}/{rear}"),
            MUTED,
        );
        let sight = d.ground_sight().map_or_else(
            || format!("Air {} m", d.air_sight.max(d.sight)),
            |m| format!("{m} m"),
        );
        stat(Icon::Optics, 0., 336., 98., sight, TEAM[0]);
        let range = reach(d).into_iter().fold(0., f32::max);
        let range = if range > 0. {
            format!("{range} m")
        } else {
            "Unarmed".into()
        };
        stat(Icon::Range, 98., 336., 99., range, TEAM[0]);

        if let Some((icon, y)) = hover {
            let (title, description) = hint(icon, u, allied);
            let description = g.key_hint(&description);
            let height = 32. + 20. * description.lines().count() as f32;
            let top = y + 12. - height * 0.5;
            self.block([x - 228., top, 220., height], INK);
            self.block([x - 10., top, 2., height], GOLD);
            self.label([x - 216., top + 4., 196., 22.], title, 13., GOLD);
            for (i, line) in description.lines().enumerate() {
                self.label(
                    [x - 216., top + 25. + 20. * i as f32, 196., 20.],
                    line,
                    13.,
                    IVORY,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn selected(id: &str) -> Game {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.perform(Action::Vote);
        let kind = catalog().units.iter().position(|u| u.id == id).unwrap();
        let d = &catalog().units[kind];
        g.selected = vec![1];
        g.view.state.units = vec![Unit {
            id: 1,
            kind,
            pos: g.map().entries[0][1],
            hp: d.hp,
            morale: 100.,
            ammo: d.weapons.iter().map(|w| w.ammo).collect(),
            ..default()
        }];
        g
    }

    #[test]
    fn inspector_pairs_health_and_morale_with_icons_and_hover_targets() {
        let mut g = selected("sdf_grav_lander");
        let items = layout(&g);
        for (text, title) in [("4.0 / 4 HP", "Health"), ("Morale  100", "Morale")] {
            let [glyph, value] = items
                .array_windows()
                .find(|[_, i]| i.content == text)
                .unwrap();
            assert!(glyph.icon.is_some(), "{title} needs an icon");
            assert!(glyph.rect.max.x <= value.rect.min.x);
            for point in [glyph.rect.center(), value.rect.center()] {
                g.cursor = Some(point);
                assert!(hit(&g, point).is_none());
                assert!(layout(&g).iter().any(|item| item.content == title));
            }
        }
    }

    #[test]
    fn one_morale_meter_explains_both_thresholds_without_rounding_down_to_them() {
        let mut g = selected("sdf_bastion_mbt");
        for (morale, display) in [
            (100., "100"),
            (20.1, "21"),
            (20., "20"),
            (0.1, "1"),
            (0., "0"),
        ] {
            g.view.state.units[0].morale = morale;
            let items = layout(&g);
            assert!(!items.iter().any(|i| i.icon == Some(Icon::Suppression)));
            assert!(
                items
                    .iter()
                    .any(|i| i.content == format!("Morale  {display}"))
            );
            let text = hint(Icon::Morale, &g.view.state.units[0], true).1;
            assert!(text.starts_with(&format!("Current morale  {display} / 100")));
            assert!(text.contains("Suppressed at 20 or less"));
            assert!(text.contains("Retreats at 0 morale"));
        }
    }

    #[test]
    fn train_tooltips_omit_retreat_and_firing_warnings() {
        let g = selected("works_armoured_train");
        let train = &g.view.state.units[0];
        assert!(!hint(Icon::Morale, train, true).1.contains("Retreats"));
        assert!(!hint(Icon::Morale, train, true).1.contains("Suppressed"));
    }

    #[test]
    fn anti_air_stats_pair_live_and_buying_values_with_their_icons() {
        let g = selected("sdf_manpads");
        let live = layout(&g);
        assert_eq!(stat_value(&live, Icon::Accuracy), Some("30%"));
        assert_eq!(stat_value(&live, Icon::Damage), Some("4 dmg"));
        let mut g = Game::default();
        g.launch(Room::Practice);
        for (unit, icons) in [
            ("sdf_manpads", [Icon::Range, Icon::Accuracy, Icon::Damage]),
            ("sdf_cloudguard", [Icon::Optics, Icon::Range, Icon::Ammo]),
        ] {
            let index = g
                .deck()
                .cards
                .iter()
                .position(|c| catalog().units[c.unit].id == unit)
                .unwrap();
            g.buying = Some(index);
            let items = layout(&g);
            for icon in icons.into_iter().chain([Icon::AimTime]) {
                assert!(stat_value(&items, icon).is_some(), "{unit} needs {icon:?}");
            }
        }
    }

    #[test]
    fn tracker_shows_points_destroyed_with_the_count_on_hover() {
        let mut g = selected("sdf_bastion_mbt");
        let unit = &mut g.view.state.units[0];
        unit.kills = 2;
        unit.points_destroyed = 435;
        let (title, text) = hint(Icon::Kills, unit, true);
        assert_eq!(title, "Points destroyed");
        assert!(text.contains("Units destroyed   2"));
        assert_eq!(stat_value(&layout(&g), Icon::Kills), Some("435 pts"));
    }

    #[test]
    fn aircraft_fuel_and_reload_are_both_visible_in_one_row() {
        let mut g = selected("sdf_nova_aa");
        g.view.state.units[0].timers = vec![1.5];
        let items = layout(&g);
        let glyph = |icon| items.iter().find(|i| i.icon == Some(icon)).unwrap().rect;
        assert_eq!(stat_value(&items, Icon::Reload), Some("Reloading · 1.5s"));
        assert_eq!(glyph(Icon::Fuel).min.y, glyph(Icon::Reload).min.y);
    }

    #[test]
    fn movement_ratings_and_hover_names_follow_the_selected_chassis() {
        for (kind, value, label) in [
            ("sdf_grav_lander", "150 km/h", "Cruise speed"),
            ("sdf_transport_truck", "120/50 km/h", "Road / field speed"),
        ] {
            let mut g = selected(kind);
            let items = layout(&g);
            let speed = items
                .iter()
                .find(|i| i.content == value)
                .unwrap_or_else(|| panic!("missing {kind} speed {value}"));
            let p = speed.rect.center();
            assert!(panel_at(&g, p) && hit(&g, p).is_none());
            g.cursor = Some(p);
            assert!(layout(&g).iter().any(|i| i.content == label));
        }
    }

    #[test]
    fn veteran_crew_speed_is_highlighted_and_matches_the_tooltip() {
        let mut g = selected("sdf_transport_truck");
        g.view.state.units[0].veterancy = 1;
        let ui = layout(&g);
        let speed = ui.iter().find(|i| i.content == "122/51 km/h").unwrap();
        assert_eq!(speed.ink, GREEN);
        g.cursor = Some(speed.rect.center());
        assert!(layout(&g).iter().any(|i| i.content.contains("Road 122.4")));
    }

    #[test]
    fn icons_and_values_share_passive_hover_targets_in_both_layouts() {
        let mut g = selected("sdf_grav_lander");
        for size in [vec2(1280., 720.), vec2(1265., 1545.)] {
            g.size = size;
            let plain = layout(&g);
            for (icon, label, value) in [
                (Icon::Rank, "Veterancy", "1"),
                (Icon::Ammo, "Ammunition", "10"),
                (Icon::Kills, "Points destroyed", "0 pts"),
                (Icon::Speed, "Cruise speed", "150 km/h"),
                (Icon::Armour, "Armour", "3/3/2"),
                (Icon::Optics, "Sight range", "1500 m"),
                (Icon::Range, "Max weapon range", "800 m"),
            ] {
                let [glyph, number] = plain
                    .array_windows()
                    .find(|[i, _]| i.icon == Some(icon))
                    .unwrap();
                assert_eq!(number.content, value);
                for p in [glyph.rect.center(), number.rect.center()] {
                    g.cursor = Some(p);
                    assert!(panel_at(&g, p) && hit(&g, p).is_none(), "{icon:?} at {p}");
                    let expanded = layout(&g);
                    let title = expanded.iter().find(|i| i.content == label).unwrap();
                    assert!(title.rect.min.x >= 0. && title.rect.max.x < glyph.rect.min.x);
                    assert!(title.rect.min.y >= 0. && title.rect.max.y < size.y);
                    assert!(expanded.iter().any(|i| i.action == Some(Action::All)));
                    g.cursor = None;
                    assert!(!layout(&g).iter().any(|i| i.content == label));
                }
            }
        }
    }

    #[test]
    fn tooltips_distinguish_air_targets_and_keep_enemy_ammo_private() {
        let mut g = selected("sdf_manpads");
        let u = &g.view.state.units[0];
        let range = hint(Icon::Range, u, true).1;
        assert!(range.contains("Helicopters   2100 m") && range.contains("Planes   750 m"));
        assert!(!range.contains("Ground"));
        assert!(hint(Icon::Optics, u, true).1.contains("Helis 2100 m"));
        g.selected.clear();
        g.inspected = Some(1);
        let unit = &mut g.view.state.units[0];
        unit.owner = 1;
        unit.team = 1;
        unit.ammo = vec![1234];
        let items = layout(&g);
        let ammo = items.iter().find(|i| i.icon == Some(Icon::Ammo)).unwrap();
        g.cursor = Some(ammo.rect.center());
        let hidden = layout(&g);
        assert!(hidden.iter().any(|i| i.content == "Hidden for enemy units"));
        assert!(hidden.iter().all(|i| !i.content.contains("1234")));
    }
}
