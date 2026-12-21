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
        Icon::Rank => ("Veterancy", format!("Rank {}", u.veterancy + 1)),
        Icon::Suppression => (
            "Suppression",
            format!("{:.0}  ·  Suppressed at 80", u.suppression.floor()),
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
        Icon::Kills => ("Kills", format!("Units destroyed   {}", u.kills)),
        Icon::Speed if d.can_fly() => ("Cruise speed", format!("{} km/h in flight", d.road)),
        Icon::Speed => (
            "Road / field speed",
            format!("Road {}  ·  Field {} km/h", d.road, d.speed),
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
    pub(super) fn unit_stats(&mut self, g: &Game, x: f32, u: &Unit) {
        let d = &catalog().units[u.kind];
        let left = x + 11.;
        self.label([left, 241., 194., 21.], &d.name, 15., IVORY);
        let health = (u.hp / d.hp).clamp(0., 1.);
        for (offset, value, fraction, color) in [
            (
                0.,
                format!("{:.1} / {} HP", u.hp, d.hp),
                health,
                if health < 0.3 { TEAM[1] } else { GREEN },
            ),
            (
                102.,
                format!("Morale  {:.0}", u.morale),
                (u.morale / 100.).clamp(0., 1.),
                TEAM[u.team],
            ),
        ] {
            self.label([left + offset, 262., 92., 21.], value, 13., MUTED);
            self.block([left + offset, 283., 92., 2.], RULE);
            if fraction > 0. {
                self.block([left + offset, 283., 92. * fraction, 2.], color);
            }
        }

        let allied = u.team == g.team();
        let cursor = g
            .cursor
            .filter(|_| !g.airwing)
            .map(|p| p - details_shift(g));
        let mut hover = None;
        let mut stat = |icon, offset: f32, y: f32, width: f32, text: String, tint| {
            let start = left + offset;
            let hot = cursor
                .is_some_and(|p| Rect::new(start - 3., y, start + width - 3., y + 24.).contains(p));
            if hot {
                self.block([start - 3., y + 1., width - 1., 22.], SELECTED);
                hover = Some((icon, y));
            }
            self.text(
                [start, y + 3., 18., 18.],
                "",
                1.,
                if hot { GOLD } else { tint },
                CLEAR,
            )
            .icon = Some(icon);
            self.label([start + 19., y, width - 20., 24.], text, 13., IVORY);
        };
        stat(
            Icon::Rank,
            0.,
            288.,
            44.,
            (u.veterancy + 1).to_string(),
            GOLD,
        );
        stat(
            Icon::Suppression,
            44.,
            288.,
            54.,
            format!("{:.0}", u.suppression.floor()),
            if u.suppressed() { TEAM[1] } else { MUTED },
        );
        // A filtered hostile snapshot has no ammunition count.
        let ammo = if allied {
            u.ammo.iter().sum::<u32>().to_string()
        } else {
            "—".into()
        };
        stat(Icon::Ammo, 98., 288., 52., ammo, MUTED);
        stat(Icon::Kills, 150., 288., 47., u.kills.to_string(), MUTED);
        let speed = if d.can_fly() {
            format!("{} km/h", d.road)
        } else {
            format!("{}/{} km/h", d.road, d.speed)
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
    fn icons_and_values_share_passive_hover_targets_in_both_layouts() {
        let mut g = selected("sdf_grav_lander");
        for size in [vec2(1280., 720.), vec2(1265., 1545.)] {
            g.size = size;
            let plain = layout(&g);
            for (icon, label, value) in [
                (Icon::Rank, "Veterancy", "1"),
                (Icon::Suppression, "Suppression", "0"),
                (Icon::Ammo, "Ammunition", "10"),
                (Icon::Kills, "Kills", "0"),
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
