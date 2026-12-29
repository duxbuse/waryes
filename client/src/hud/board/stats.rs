//! Shared by selected units, contacts and deployment previews.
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
            helicopter = helicopter.max(w.helicopter_reach());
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
            let mut text = format!(
                "Current morale  {:.0} / {}",
                u.morale.ceil(),
                Unit::MAX_MORALE
            );
            if !d.weapons.is_empty() {
                text.push_str(&format!(
                    "\nSuppressed at {} or less.\nCannot fire while suppressed.",
                    Unit::SUPPRESSED_MORALE
                ));
            }
            if !u.train() && !u.evacuating() {
                text.push_str(&format!("\nRetreats at {} morale.", Unit::ROUT_MORALE));
            }
            ("Morale", text)
        }
        Icon::Rank => {
            let mut text = format!(
                "Rank {}   ·   Aim time −{:.0}%\nTurn {:+.1}%\nMorale recovery {:+.0}%",
                u.veterancy + 1,
                100. - isle_rules::catalog::crew_time(100., u.veterancy),
                (d.turn_factor(u.veterancy) - 1.) * 100.,
                (d.recovery_factor(u.veterancy) - 1.) * 100.
            );
            if let Some(bonus) = drive_bonus(d, u.veterancy) {
                text.push('\n');
                text.push_str(&bonus);
            }
            ("Veterancy", text)
        }
        Icon::Ammo if !allied => ("Ammunition", "Hidden for enemy units".into()),
        Icon::Ammo if d.supply_capacity > 0 => (
            "Supply points",
            format!(
                "{} of {} left\nService radius   {} m\n{}",
                u.supply_points,
                d.supply_capacity,
                d.supply_radius(),
                if d.mobile_supply() {
                    format!(
                        "FOB refill time   {}s",
                        tick_seconds(isle_rules::SUPPLY_SERVICE_TICKS)
                    )
                } else {
                    "Refills trucks and helicopters.".to_owned()
                }
            ),
        ),
        Icon::Ammo if d.weapons.is_empty() => ("Ammunition", "Unarmed".into()),
        Icon::Ammo => (
            "Ammunition",
            format!(
                "{} of {} rounds",
                u.ammo.iter().sum::<u32>(),
                d.weapons.iter().map(|w| w.ammo).sum::<u32>()
            ),
        ),
        Icon::Kills => {
            let progress = match u.promotion_cost() {
                Some(cost) => format!("Next rank   {} / {cost} pts", u.promotion_points),
                None => "Maximum rank".to_owned(),
            };
            (
                "Points destroyed",
                format!(
                    "Enemy value   {} pts\nUnits destroyed   {}\n{progress}",
                    u.points_destroyed, u.kills
                ),
            )
        }
        Icon::Speed => {
            let (title, mut text) = if d.can_fly() {
                ("Cruise speed", format!("{} km/h in flight", d.road))
            } else {
                let boost = d.speed_factor(u.veterancy);
                (
                    "Road / field speed",
                    format!(
                        "Road {}  ·  Field {} km/h",
                        compact_number(d.road * boost),
                        compact_number(d.speed * boost)
                    ),
                )
            };
            if let Some([acceleration, braking]) = drive_rates(d, u.veterancy) {
                // A roster preview has no deployed unit or current speed.
                if u.id != 0 {
                    text.push_str(&format!(
                        "\nCurrent speed {} km/h",
                        compact_number(u.drive_speed * 3.6)
                    ));
                }
                text.push_str(&format!("\n{acceleration}\n{braking}"));
            }
            (title, text)
        }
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
            text.push_str("\nStealth and cover cut range");
            ("Sight range", text)
        }
        Icon::Range => {
            let mut lines = ["Ground", "Helicopters", "Planes"]
                .into_iter()
                .zip(reach(d))
                .filter(|(_, m)| *m > 0.)
                .map(|(name, m)| format!("{name}   {m} m"))
                .collect::<Vec<_>>();
            for w in d.weapons.iter().filter(|w| w.artillery.is_some()) {
                lines.push(format!("Artillery   {}", weapon_range(w)));
            }
            (
                if d.weapons.iter().any(|w| w.artillery.is_some()) {
                    "Weapon range"
                } else {
                    "Max weapon range"
                },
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

    pub(super) fn stat_tooltip(
        &mut self,
        g: &Game,
        x: f32,
        center_y: f32,
        title: &str,
        description: &str,
    ) {
        let height = 32. + 20. * description.lines().count() as f32;
        let shift = details_shift(g).y;
        let top = (center_y + shift - height * 0.5).clamp(48., g.size.y - height - 8.) - shift;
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

    pub(super) fn highlight_stat(
        &mut self,
        cursor: Option<Vec2>,
        [x, y, width, height]: [f32; 4],
    ) -> bool {
        let hot =
            cursor.is_some_and(|p| p.x >= x && p.x < x + width && p.y >= y && p.y < y + height);
        if hot {
            self.block([x, y + 1., width - 1., height - 2.], SELECTED);
        }
        hot
    }

    pub(super) fn roster_preview(&mut self, g: &Game, x: f32, index: usize) {
        let card = g.deck().cards[index];
        let d = &catalog().units[card.unit];
        let unit = Unit {
            kind: card.unit,
            team: g.team(),
            owner: g.team(),
            veterancy: card.veterancy,
            hp: d.hp,
            morale: Unit::MAX_MORALE,
            supply_points: d.supply_capacity,
            ammo: d.weapons.iter().map(|w| w.ammo).collect(),
            ..default()
        };
        self.label(
            [x + 11., 218., 194., 26.],
            format!("PREVIEW   ·   {} cr", card.cost()),
            13.,
            GOLD,
        );
        self.unit_stats(g, x, &unit);
        let (icon, role) = if let Some(transport) = card.transport {
            (Icon::Capacity, format!("+ {}", card_title(transport)))
        } else if unit.plane() {
            (
                Icon::Fuel,
                format!("Fuel   {}s", tick_seconds(d.fuel_ticks())),
            )
        } else {
            (Icon::Category, d.slot_category().to_owned())
        };
        self.metric([x + 11., 361., 194., 22.], icon, role, MUTED, IVORY);
        self.metric(
            [x + 11., 389., 194., 22.],
            Icon::Deploys,
            format!("Stock   {}", g.available(index)),
            MUTED,
            IVORY,
        );
    }

    pub(super) fn unit_stats(&mut self, g: &Game, x: f32, u: &Unit) {
        let d = &catalog().units[u.kind];
        let left = x + 11.;
        self.unit_title([left, 241., 194., 21.], u.kind, &d.name, 15., IVORY);
        let health = (u.hp / d.hp).clamp(0., 1.);
        let health_tint = if health < 0.3 { TEAM[1] } else { GREEN };
        let morale_tint = if suppressed(u) || u.routing {
            GOLD
        } else {
            TEAM[u.team]
        };
        for (offset, fraction, color) in [
            (0., health, health_tint),
            (
                102.,
                (u.morale / Unit::MAX_MORALE).clamp(0., 1.),
                morale_tint,
            ),
        ] {
            self.block([left + offset, 283., 92., 2.], RULE);
            if fraction > 0. {
                self.block([left + offset, 283., 92. * fraction, 2.], color);
            }
        }

        if !d.weapons.is_empty() {
            let cutoff = left + 102. + 92. * Unit::SUPPRESSED_MORALE / Unit::MAX_MORALE;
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
            let hot = self.highlight_stat(cursor, [start - 3., y, width, height]);
            if hot {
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
        let ammo = if allied && d.supply_capacity > 0 {
            u.supply_points.to_string()
        } else if allied {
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
        // Each extra digit beyond “99/99 km/h” needs 8 px at the bold
        // veteran weight. Slower tanks keep that space for armour.
        let split = 98. + 8. * speed.len().saturating_sub(10) as f32;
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

        self.weapon_stats(g, u, cursor);

        if let Some((icon, y)) = hover {
            let (title, description) = hint(icon, u, allied);
            self.stat_tooltip(g, x, y + 12., title, &description);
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
            morale: Unit::MAX_MORALE,
            ammo: d.weapons.iter().map(|w| w.ammo).collect(),
            ..default()
        }];
        g
    }

    #[test]
    fn roster_hover_previews_the_squad_and_its_weapons_without_buying() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.roster_open = true;
        g.perform(Action::Category(2));
        let index = g
            .card_indices()
            .find(|&i| g.deck().cards[i].veterancy > 0)
            .unwrap();
        let card = g.deck().cards[index];
        let squad = &catalog().units[card.unit];
        let weapon = &squad.weapons[0];
        for size in [vec2(1280., 720.), vec2(1265., 1545.)] {
            g.size = size;
            let button = layout(&g)
                .into_iter()
                .find(|i| i.action == Some(Action::Card(index)))
                .unwrap();
            g.cursor = Some(button.rect.center());
            let items = layout(&g);
            assert_eq!(
                stat_value(&items, Icon::Health),
                Some(format!("{:.1} / {} HP", squad.hp, squad.hp).as_str())
            );
            assert_eq!(
                stat_value(&items, Icon::Rank),
                Some((card.veterancy + 1).to_string().as_str())
            );
            assert!(items.iter().any(|i| i.content.contains(&weapon.name)));
            assert!(
                items
                    .iter()
                    .any(|i| i.content == format!("{0}/{0}", weapon.ammo))
            );
            assert!(hit(&g, button.rect.center()) == button.action);
            assert!(g.buying.is_none() && g.selected.is_empty());
            g.cursor = None;
            assert_eq!(stat_value(&layout(&g), Icon::Health), None);
        }
    }

    #[test]
    fn roster_hover_yields_to_the_live_selection_and_entry_controls_on_exit() {
        let mut g = selected("sdf_tremor_cannon");
        g.roster_open = true;
        g.perform(Action::Page(1));
        let index = g.cards()[PAGE];
        let button = layout(&g)
            .into_iter()
            .find(|i| i.action == Some(Action::Card(index)))
            .unwrap();
        let name = &catalog().units[g.deck().cards[index].unit].name;
        let shows = |g: &Game, text: &str| layout(g).iter().any(|i| i.content.contains(text));
        g.cursor = Some(button.rect.center());
        assert!(shows(&g, name));
        assert!(!shows(&g, "Earthshaker Cannon"));
        g.cursor = Some(g.field_rect().center());
        assert!(shows(&g, "Earthshaker Cannon"));
        assert_eq!(g.selected, [1]);

        g.perform(Action::Card(index));
        g.cursor = Some(button.rect.center());
        assert!(!weapons::area(&g).is_empty());
        g.cursor = Some(g.field_rect().center());
        assert!(shows(&g, "ENTRY POINT"));
        assert_eq!(g.buying, Some(index));
    }

    #[test]
    fn tactical_symbols_appear_beside_names_and_inside_clickable_badges() {
        for (id, expected) in [
            ("support_truck", Icon::NatoSupply),
            ("support_fob", Icon::NatoSupplyBase),
            ("support_heli", Icon::NatoSupplyLift),
            ("vanguard_supply_transport", Icon::NatoTransport),
            ("sdf_bastion_mbt", Icon::NatoArmour),
            ("sdf_trooper", Icon::NatoInfantry),
        ] {
            let mut g = selected(id);
            g.view.state.units[0].pos = [-8020., 0.];
            g.zoom = g.zoom_for_width(300.);
            g.focus_point(g.view.state.units[0].pos);
            let items = layout(&g);
            let kind = g.view.state.units[0].kind;
            let [glyph, title] = items
                .array_windows()
                .find(|[i, title]| {
                    i.icon == Some(expected) && title.content == catalog().units[kind].name
                })
                .expect("symbol before the unit name");
            assert!((0.0..=5.0).contains(&(title.rect.min.x - glyph.rect.max.x)));
            let [badge, symbol] = items
                .array_windows()
                .find(|[i, _]| i.action == Some(Action::Select(1)))
                .unwrap();
            assert_eq!(symbol.icon, Some(expected));
            assert_eq!(badge.content, card_title(kind));
            assert!(hit(&g, symbol.rect.center()) == badge.action);

            g.zoom = g.zoom_for_width(7600.);
            let u = &g.view.state.units[0];
            let centre = crate::field::unit_anchor(&g, u, u.pos);
            let mut markers = Layout::default();
            markers.markers(&g);
            let mut symbols = markers.0.iter().filter(|i| i.icon == Some(expected));
            let counter = symbols.next().expect("map symbol");
            assert!(symbols.next().is_none(), "duplicate symbol for {id}");
            assert!(counter.rect.center().distance(centre) < 0.01, "{id}");
            assert_eq!(counter.edge, GOLD);
            assert_eq!(counter.ink, TEAM[u.team]);
            assert_eq!(g.waypoint(centre), Some(u.id));
        }
    }

    #[test]
    fn selected_tremor_lists_both_weapons_even_while_only_the_cannon_reloads() {
        let mut g = selected("sdf_tremor_cannon");
        let u = &mut g.view.state.units[0];
        u.weapons = vec![default(); 2];
        u.timers = vec![15., 0.];
        u.ammo[0] = 18;
        u.veterancy = 1;
        let items = layout(&g);
        assert_eq!(stat_value(&items, Icon::AimTime), Some("8.1s"));
        assert_eq!(stat_value(&items, Icon::FireRate), Some("30 rpm"));
        assert_eq!(stat_value(&items, Icon::Suppression), Some("400"));
        for text in [
            "Earthshaker Cannon",
            "80 dmg",
            "100 pen",
            "68%",
            "18/24",
            "15s",
            "Heavy Kinetic Rifle (Hull)",
            "2 dmg",
            "5 pen",
            "45%",
            "1000 m",
            "10/10",
            "4s",
            "0.45s",
            "400 rpm",
            "40",
        ] {
            assert!(items.iter().any(|i| i.content == text), "missing {text}");
        }
    }

    #[test]
    fn payloads_without_a_listed_rate_use_their_shot_interval() {
        let g = selected("vanguard_titan_bomber");
        assert_eq!(stat_value(&layout(&g), Icon::FireRate), Some("1.5 rpm"));
    }

    #[test]
    fn every_catalogue_mount_has_a_complete_row_in_both_layouts() {
        let mut g = selected("sdf_tremor_cannon");
        for (kind, unit) in catalog().units.iter().enumerate() {
            let u = &mut g.view.state.units[0];
            u.kind = kind;
            u.ammo = unit.weapons.iter().map(|w| w.ammo).collect();
            for size in [vec2(1280., 720.), vec2(1440., 810.), vec2(1265., 1545.)] {
                g.size = size;
                let panel = weapons::area(&g);
                let mut layout = Layout::default();
                layout.weapon_stats(&g, &g.view.state.units[0], None);
                assert_eq!(panel.is_empty(), unit.weapons.is_empty());
                assert!(panel.intersect(mini(&g)).is_empty());
                for item in &layout.0 {
                    let shift = details_shift(&g);
                    let bounds = Rect::from_corners(item.rect.min + shift, item.rect.max + shift);
                    assert!(
                        panel.contains(bounds.min) && panel.contains(bounds.max),
                        "{} {:?}",
                        unit.name,
                        bounds
                    );
                }
                for icon in [
                    Icon::Damage,
                    Icon::Penetration,
                    Icon::Accuracy,
                    Icon::Range,
                    Icon::Ammo,
                    Icon::Reload,
                    Icon::AimTime,
                    Icon::FireRate,
                    Icon::Suppression,
                ] {
                    let n = layout.0.iter().filter(|i| i.icon == Some(icon)).count();
                    assert_eq!(n, unit.weapons.len(), "{} {icon:?}", unit.name);
                }
            }
        }
    }

    #[test]
    fn folding_the_weapon_list_returns_the_covered_map_to_orders() {
        let mut g = selected("sdf_behemoth");
        let panel = weapons::area(&g);
        let header = panel.min + vec2(90., 12.);
        let toggle = hit(&g, header).expect("weapons heading");
        g.perform(toggle);
        assert!(!panel_at(&g, panel.center()));
        assert!(!layout(&g).iter().any(|i| i.content == "Behemoth Cannon"));
        assert!(hit(&g, header) == Some(toggle));
        g.perform(toggle);
        assert_eq!(weapons::area(&g), panel);
    }

    #[test]
    fn behemoth_card_follows_outer_to_inner_ring_order() {
        let mut g = selected("sdf_behemoth");
        for size in [vec2(1280., 720.), vec2(1265., 1545.)] {
            g.size = size;
            let items = layout(&g);
            let guns = &catalog().units[g.view.state.units[0].kind].weapons;
            let mut last = 0.;
            for slot in [0, 3, 1, 2, 4] {
                let r = items
                    .iter()
                    .find(|i| i.content.ends_with(&guns[slot].name))
                    .unwrap()
                    .rect;
                assert!(r.min.y > last && r.max.y < size.y);
                assert!(panel_at(&g, r.center()) && hit(&g, r.center()).is_none());
                last = r.max.y;
            }
        }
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
            // Suppression belongs to the weapons, not a second morale meter.
            assert!(
                items
                    .iter()
                    .filter(|i| i.icon == Some(Icon::Suppression))
                    .all(|i| weapons::area(&g).contains(i.rect.center()))
            );
            assert!(
                items
                    .iter()
                    .any(|i| i.content == format!("Morale  {display}"))
            );
            let text = hint(Icon::Morale, &g.view.state.units[0], true).1;
            assert!(text.starts_with(&format!("Current morale  {display} / {}", Unit::MAX_MORALE)));
            assert!(text.contains(&format!(
                "Suppressed at {} or less",
                Unit::SUPPRESSED_MORALE
            )));
            assert!(text.contains(&format!("Retreats at {} morale", Unit::ROUT_MORALE)));
        }
    }

    #[test]
    fn mobile_supply_tooltip_uses_the_service_clock() {
        let g = selected("support_truck");
        let tooltip = hint(Icon::Ammo, &g.view.state.units[0], true).1;
        let seconds = tick_seconds(isle_rules::SUPPLY_SERVICE_TICKS);
        assert!(tooltip.contains(&format!("FOB refill time   {seconds}s")));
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
        assert_eq!(
            stat_value(&live, Icon::AimTime),
            Some("Aim  HEL 1s · AIR 3.1s")
        );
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
        unit.veterancy = 1;
        unit.promotion_points = 5;
        let (title, text) = hint(Icon::Kills, unit, true);
        assert_eq!(title, "Points destroyed");
        assert!(text.contains("Units destroyed   2"));
        assert!(text.contains(&format!(
            "Next rank   5 / {} pts",
            catalog().units[unit.kind].cost
        )));
        assert_eq!(stat_value(&layout(&g), Icon::Kills), Some("435 pts"));
    }

    #[test]
    fn aircraft_selection_shows_the_remaining_flare_burst() {
        for aircraft in ["sdf_nova_aa", "vanguard_raven_hunter"] {
            let mut g = selected(aircraft);
            assert!(
                layout(&g)
                    .iter()
                    .any(|item| item.content.contains("Flares 1/1"))
            );
            g.view.state.units[0].flares_spent = true;
            assert!(
                layout(&g)
                    .iter()
                    .any(|item| item.content.contains("Flares 0/1"))
            );
        }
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
    fn a_braking_vehicle_is_moving_until_it_comes_to_rest() {
        let mut g = selected("sdf_bastion_mbt");
        for (speed, label) in [(3., "Moving"), (0., "Holding")] {
            g.view.state.units[0].drive_speed = speed;
            assert!(layout(&g).iter().any(|i| i.content == label), "{label}");
        }
    }

    #[test]
    fn speed_tooltip_distinguishes_actual_travel_from_vehicle_ratings() {
        for kind in [
            "sdf_behemoth",
            "sdf_grav_lander",
            "sdf_trooper",
            "sdf_nova_aa",
        ] {
            let mut g = selected(kind);
            let u = &mut g.view.state.units[0];
            let d = &catalog().units[u.kind];
            u.drive_speed = 2.5;
            let text = hint(Icon::Speed, u, true).1;
            if d.acceleration_mps2 > 0. {
                assert!(text.contains("Current speed 9 km/h"), "{kind} {text}");
                assert!(text.contains(&format!("Acceleration {} m/s²", d.acceleration_mps2)));
                assert!(text.contains(&format!("Braking {} m/s²", d.braking_mps2)));
                u.id = 0;
                assert!(!hint(Icon::Speed, u, true).1.contains("Current speed"));
            } else {
                assert!(!text.contains("Current speed") && !text.contains("m/s²"));
            }
        }
    }

    #[test]
    fn speed_tooltip_and_rank_show_the_same_acceleration_and_braking_bonus() {
        for (kind, rank, acceleration, braking, bonus) in [
            ("vanguard_fortress_tank", 1, "3.9375", "6.3", "+5%"),
            ("sdf_grav_lander", 2, "12.1", "16.5", "+10%"),
        ] {
            let mut g = selected(kind);
            let u = &mut g.view.state.units[0];
            u.veterancy = rank;
            let speed = hint(Icon::Speed, u, true).1;
            assert!(
                speed.contains(&format!("Acceleration {acceleration} m/s²")),
                "{speed}"
            );
            assert!(speed.contains(&format!("Braking {braking} m/s²")));
            assert!(
                hint(Icon::Rank, u, true)
                    .1
                    .contains(&format!("Acceleration & braking {bonus}"))
            );
        }
        for kind in ["sdf_trooper", "sdf_nova_aa"] {
            let mut g = selected(kind);
            let u = &mut g.view.state.units[0];
            u.veterancy = 2;
            let rank = hint(Icon::Rank, u, true).1;
            assert!(!rank.contains("Acceleration") && !rank.contains("braking"));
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

    // Shape with the same font assets as the HUD. A veteran speed is bold,
    // while the same number of digits in a regular label is narrower.
    fn label_width() -> impl FnMut(&Item, f32) -> f32 {
        use bevy::ecs::system::RunSystemOnce;
        use bevy::text::{
            ComputedTextBlock, FontCx, LayoutCx, TextBounds, TextElement, TextPipeline,
            load_font_assets_into_font_collection,
        };

        let mut world = World::new();
        world.init_resource::<Assets<Font>>();
        world.init_resource::<Assets<Image>>();
        world.init_resource::<FontCx>();
        world.run_system_once(crate::hud::setup).unwrap();
        world
            .run_system_once(load_font_assets_into_font_collection)
            .unwrap();
        let mut font_cx = world.remove_resource::<FontCx>().unwrap();
        let fonts = world.remove_resource::<Assets<Font>>().unwrap();
        let hud = world.remove_resource::<HudAssets>().unwrap();
        let mut layout_cx = LayoutCx::default();
        let mut pipeline = TextPipeline::default();
        let mut block = ComputedTextBlock::default();
        move |value, scale| {
            let handle = if value.regular() {
                &hud.regular
            } else {
                &hud.bold
            };
            let font = TextFont::from_font_size(value.size).with_font(handle.clone());
            let text = TextElement::Text {
                text: value.caption(),
                font: &font,
                color: default(),
                line_height: default(),
                letter_spacing: default(),
            };
            pipeline
                .update_buffer(
                    &fonts,
                    std::iter::once((Entity::PLACEHOLDER, 0, text)),
                    default(),
                    default(),
                    TextBounds::UNBOUNDED,
                    scale,
                    &mut block,
                    &mut font_cx,
                    &mut layout_cx,
                    Vec2::ZERO,
                    default(),
                )
                .unwrap();
            block.buffer().full_width() / scale
        }
    }

    #[test]
    fn selected_unit_values_fit_on_one_line_at_every_rank() {
        let mut measure = label_width();
        let mut g = selected("sdf_transport_truck");
        for window in [
            vec2(1920., 1080.),
            vec2(1280., 720.),
            vec2(1265., 1545.),
            vec2(800., 480.),
        ] {
            let scale = g.settings.interface.scale(window);
            g.size = window / scale;
            for (kind, d) in catalog().units.iter().enumerate() {
                for rank in 0..=isle_rules::catalog::MAX_VETERANCY {
                    let u = &mut g.view.state.units[0];
                    u.kind = kind;
                    u.hp = d.hp;
                    u.ammo = d.weapons.iter().map(|w| w.ammo).collect();
                    u.supply_points = d.supply_capacity;
                    u.veterancy = rank;
                    let mut panel = Layout::default();
                    panel.unit_stats(&g, 0., &g.view.state.units[0]);
                    for value in panel.0.iter().filter(|i| !i.content.is_empty()) {
                        let width = measure(value, scale);
                        assert!(
                            width > 0. && width <= value.rect.width(),
                            "{} needs {width:.1} px, has {} px",
                            value.caption(),
                            value.rect.width()
                        );
                    }
                }
            }
        }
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
                    assert!(!expanded.iter().any(|i| i.action == Some(Action::All)));
                    g.cursor = None;
                    assert!(!layout(&g).iter().any(|i| i.content == label));
                }
            }
        }
    }

    #[test]
    fn weapon_icons_and_values_show_passive_hints_in_each_panel_position() {
        let mut g = selected("sdf_tremor_cannon");
        for size in [vec2(1280., 720.), vec2(1440., 810.), vec2(1265., 1545.)] {
            g.size = size;
            let panel = weapons::area(&g);
            let plain = layout(&g);
            for (icon, title) in [
                (Icon::Damage, "Damage"),
                (Icon::Penetration, "Penetration"),
                (Icon::Accuracy, "Accuracy"),
                (Icon::Range, "Weapon range"),
                (Icon::Ammo, "Ammunition"),
                (Icon::Reload, "Reload time"),
                (Icon::FireRate, "Rate of fire"),
                (Icon::AimTime, "Aim time"),
                (Icon::Suppression, "Suppression"),
            ] {
                let [glyph, value] = plain
                    .array_windows()
                    .find(|[i, _]| i.icon == Some(icon) && panel.contains(i.rect.center()))
                    .unwrap();
                for p in [glyph.rect.center(), value.rect.center()] {
                    g.cursor = Some(p);
                    let ui = layout(&g);
                    let tip = ui.iter().find(|i| i.content == title).expect(title);
                    assert!(tip.rect.max.x < panel.min.x && tip.rect.min.y >= 42.);
                    assert!(ui.iter().any(|i| i.rect == glyph.rect && i.ink == GOLD));
                    assert!(hit(&g, p).is_none());
                }
                g.cursor = None;
                assert!(!layout(&g).iter().any(|i| i.content == title));
            }
        }
    }

    #[test]
    fn accuracy_hint_shows_the_range_curve_or_guided_accuracy() {
        for (id, rank, lines) in [
            (
                "sdf_bastion_mbt",
                0,
                ["Stationary   90% / 50% / 20%", "Moving   36% / 20% / 8%"],
            ),
            (
                "sdf_bastion_mbt",
                2,
                ["Stationary   100% / 60% / 30%", "Moving   46% / 30% / 18%"],
            ),
            (
                "vanguard_missile_tank",
                1,
                ["Guided · All ranges", "Stationary   65%"],
            ),
        ] {
            let mut g = selected(id);
            g.view.state.units[0].veterancy = rank;
            let panel = weapons::area(&g);
            let items = layout(&g);
            let icon = items
                .iter()
                .find(|i| i.icon == Some(Icon::Accuracy) && panel.contains(i.rect.center()))
                .unwrap();
            g.cursor = Some(icon.rect.center());
            let hovered = layout(&g);
            for line in lines {
                assert!(hovered.iter().any(|i| i.content == line), "{id} {line}");
            }
            if rank > 0 {
                let bonus = format!("Rank bonus included   +{} pts", 5 * rank);
                assert!(hovered.iter().any(|i| i.content == bonus));
            }
        }
    }

    #[test]
    fn weapon_hints_follow_the_hovered_mount_and_its_reload_state() {
        let mut g = selected("sdf_tremor_cannon");
        let u = &mut g.view.state.units[0];
        u.weapons = vec![default(); 2];
        u.timers = vec![15., 0.];
        u.ammo[0] = 18;
        let items = layout(&g);
        for (value, line) in [
            ("18/24", "18 of 24 rounds"),
            ("15s", "Full reload   30s"),
            ("10/10", "Reloads automatically."),
            ("400 rpm", "10 shots per burst."),
        ] {
            g.cursor = Some(
                items
                    .iter()
                    .find(|i| i.content == value)
                    .unwrap()
                    .rect
                    .center(),
            );
            assert!(layout(&g).iter().any(|i| i.content == line), "{value}");
        }
        g.weapons_folded = true;
        assert!(!layout(&g).iter().any(|i| i.content == "Rate of fire"));
    }

    #[test]
    fn tooltips_distinguish_air_targets_and_keep_enemy_ammo_private() {
        let mut g = selected("sdf_manpads");
        let u = &g.view.state.units[0];
        let range = hint(Icon::Range, u, true).1;
        assert!(range.contains("Helicopters   2100 m") && range.contains("Planes   750 m"));
        assert!(!range.contains("Ground"));
        assert!(hint(Icon::Optics, u, true).1.contains("Helis 2100 m"));
        let items = layout(&g);
        let aim = items
            .iter()
            .find(|i| i.icon == Some(Icon::AimTime))
            .unwrap();
        g.cursor = Some(aim.rect.center());
        let times = layout(&g);
        assert!(times.iter().any(|i| i.content == "Helicopters   1s"));
        assert!(times.iter().any(|i| i.content == "Planes   3.1s"));
        g.cursor = None;
        g.selected.clear();
        g.inspected = Some(1);
        let unit = &mut g.view.state.units[0];
        unit.owner = 1;
        unit.team = 1;
        unit.ammo = vec![1234];
        let items = layout(&g);
        let ammo = items.iter().filter(|i| i.icon == Some(Icon::Ammo));
        assert_eq!(ammo.clone().count(), 2);
        for glyph in ammo {
            g.cursor = Some(glyph.rect.center());
            let hidden = layout(&g);
            assert!(hidden.iter().any(|i| i.content == "Hidden for enemy units"));
            assert!(hidden.iter().all(|i| !i.content.contains("1234")));
        }
    }
}
