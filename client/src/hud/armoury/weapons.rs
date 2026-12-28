//! Same eight cells for every mount, from infantry to aircraft.
use super::*;
use art::WeaponArt;
use icons::Icon;
use inspect::Hover;
use isle_rules::{
    Battery, Unit,
    catalog::{AirDefence, UnitType, Weapon},
};

static TURN_HINT: LazyLock<String> = LazyLock::new(|| {
    format!(
        "A turn over {}° requires packing and setting up before aiming. Hitching starts when the truck arrives.",
        Battery::ARC_DEGREES
    )
});
static PLANE_HINT: LazyLock<String> = LazyLock::new(|| {
    format!(
        "Planes fire within {}° either side of the nose.",
        Unit::PLANE_FIRE_HALF_ANGLE_DEG
    )
});
static LAUNCH_HINT: LazyLock<String> = LazyLock::new(|| {
    format!(
        "Launching reveals the team to nearby helicopters for {} s.",
        tick_seconds(Unit::EXPOSURE_TICKS)
    )
});
static MORALE_HINT: LazyLock<String> = LazyLock::new(|| {
    format!(
        "Base morale loss per hit. Units at {} morale or less cannot fire.",
        Unit::SUPPRESSED_MORALE
    )
});

pub(super) fn draw(l: &mut Layout, a: &Armoury, hover: &mut Hover) {
    let unit = &catalog().units[a.focus()];
    let rank = a.choice.veterancy;
    let subject = if a.carrier && a.choice.transport.is_some() {
        "Transport"
    } else {
        &unit.category
    };
    l.text(
        [550., 126., 192., 30.],
        format!("{subject}    /    {}", RANKS[rank as usize]),
        13.,
        if rank > 0 { GREEN } else { MUTED },
        CLEAR,
    );
    if let Some(t) = unit.deployment {
        l.label([310., 161., 204., 30.], &unit.name, 15., IVORY);
        let mut times = format!(
            "Set {}s · Pack {}s",
            crew_seconds(t.setup, rank),
            crew_seconds(t.pack, rank)
        );
        if t.hitch > 0. {
            times.push_str(&format!(" · Hitch {}s", crew_seconds(t.hitch, rank)));
        }
        let rect = [514., 161., 226., 30.];
        l.text(
            rect,
            times,
            12.,
            if rank > 0 { GREEN } else { MUTED },
            CLEAR,
        );
        hover.stat(rect, "Crew timings", TURN_HINT.as_str());
    } else {
        l.label([310., 161., 430., 30.], &unit.name, 17., IVORY);
    }
    loadout(l, hover, unit, rank);
}

fn loadout(l: &mut Layout, hover: &mut Hover, unit: &UnitType, rank: u32) {
    if unit.weapons.is_empty() {
        let rect = [308., 198., 434., 56.];
        l.text(rect, "Unarmed", 16., GOLD, NAVY);
        hover.stat(
            rect,
            "Unarmed",
            if unit.capacity > 0 {
                "Unload the passengers before they can fire."
            } else {
                "This unit has no weapons of its own."
            },
        );
        return;
    }
    let (step, header, row) = match unit.weapons.len() {
        1 => (232., 78., 72.),
        2 => (211., 67., 66.),
        3 => (141., 46., 44.),
        4 => (106., 40., 31.),
        _ => (85., 31., 26.),
    };
    for (i, weapon) in unit.weapons.iter().enumerate() {
        let y = 193. + step * i as f32;
        let indirect =
            i == 0 && (unit.category == "ART" || unit.tags.iter().any(|s| s == "indirect_fire"));
        let profile = Profile {
            unit,
            weapon,
            rank,
            indirect,
        };
        profile.header(l, hover, y, header);
        profile.grid(l, hover, y + header, row);
    }
}

struct Profile<'a> {
    unit: &'a UnitType,
    weapon: &'a Weapon,
    rank: u32,
    indirect: bool,
}

impl Profile<'_> {
    fn header(&self, l: &mut Layout, hover: &mut Hover, y: f32, h: f32) {
        let w = self.weapon;
        let mode = if self.indirect {
            (
                Icon::Indirect,
                "Indirect",
                "Can fire at ground positions beyond the crew’s line of sight.",
            )
        } else if w.turret {
            (
                Icon::Turret,
                "Turret",
                "The turret must line up to shoot. Stopped vehicles also turn the hull for rear targets.",
            )
        } else {
            (
                Icon::Direct,
                "Direct",
                if self.unit.category == "AIR" {
                    PLANE_HINT.as_str()
                } else {
                    "The unit must face the target before firing this fixed weapon."
                },
            )
        };
        let target = match (w.ground, w.air) {
            (true, true) => (
                Icon::GroundAir,
                "Ground + air",
                "Can engage targets on the ground and in the air.",
            ),
            (_, true) => (Icon::Air, "Air", "Can engage helicopters and planes."),
            _ => (Icon::Ground, "Ground", "Can engage ground targets."),
        };
        let burst = w.burst_size() > 1;
        let supply = if burst {
            (
                Icon::Reload,
                "Burst reload",
                "Time from the last round of one burst to the first round of the next.",
            )
        } else if w.needs_supply(self.unit) {
            (
                Icon::Resupply,
                "Resupply",
                "Needs resupply after the last shot.",
            )
        } else {
            (
                Icon::Reload,
                "Auto reload",
                "Reloads automatically when the clip is empty.",
            )
        };
        l.block([308., y, 434., h], RAISED);
        l.block([308., y, 3., h], GOLD);
        let height = (h - 4.).min(50.);
        let width = height * 8. / 3.;
        let x = 325. + width;
        l.text(
            [317., y + (h - height) / 2., width, height],
            "",
            1.,
            IVORY,
            CLEAR,
        )
        .weapon = Some(WeaponArt::from_id(&w.id));
        let title = format!("{} × {}", w.count, w.name);
        let stats = w.artillery.map(|a| {
            format!(
                "Blast {} m   ·   Spread {}–{} m",
                a.blast_radius, a.min_spread, a.max_spread
            )
        });
        let extra_line = stats.is_some() && h >= 60.;
        let title_end = if stats.is_some() && !extra_line {
            558.
        } else {
            738.
        };
        let tight = h < 42.;
        let line = if tight { 15. } else { 21. };
        let size = if tight {
            12.
        } else if title.chars().count() > 32 {
            13.
        } else {
            15.
        };
        let mode_y = y + h / 2. - if extra_line { line * 0.5 } else { 0. };
        let mut name_end = title_end;
        if let Some(radius) = w.terrain_destruction {
            name_end -= 78.;
            let badge = [name_end, mode_y - line, 78., line];
            l.label(badge, format!("Crater {radius} m"), 12., IVORY);
            hover.stat(badge, "Terrain destruction", "Clears trees and digs infantry cover. The listed radius grows with repeated strikes. Smoke leaves the ground intact.");
        }
        l.label([x, mode_y - line, name_end - x, line], title, size, GOLD);
        if let Some(stats) = stats {
            let (area, font) = if extra_line {
                ([x, mode_y + line, 738. - x, line], 13.)
            } else {
                ([title_end, mode_y - line, 738. - title_end, line], 11.)
            };
            l.label(area, stats, font, IVORY);
            hover.stat(area, "Artillery", "Spread grows with range. Friendly recon covering the aim point keeps it at minimum. Blast is the damage radius.");
        }
        let side = if tight { 13. } else { 16. };
        for (dx, span, (icon, label, hint)) in
            [(0., 75., mode), (75., 104., target), (179., 99., supply)]
        {
            let top = mode_y;
            symbol(l, icon, x + dx, top + line / 2., side, MUTED);
            l.label(
                [x + dx + side + 4., top, span - side - 4., line],
                if burst && icon == Icon::Reload {
                    format!("{} s reload", w.reload_interval())
                } else {
                    label.into()
                },
                if tight { 11. } else { 12. },
                IVORY,
            );
            hover.stat([x + dx, top, span, line], label, hint);
        }
    }

    fn grid(&self, l: &mut Layout, hover: &mut Hover, y: f32, row: f32) {
        let w = self.weapon;
        let missile = self.unit.air_defence.is_some() && self.unit.limited_ammo();
        let fixed = self.unit.air_defence == Some(AirDefence::Manpads);
        let burst = w.burst_size() > 1;
        let ammo = if burst {
            format!("{} / burst", w.burst_size())
        } else if missile {
            format!("{} missiles", w.ammo)
        } else if w.needs_supply(self.unit) {
            format!("{} shots", w.ammo)
        } else {
            format!("{} / clip", w.ammo)
        };
        let rate = if w.rate > 0. {
            format!("{} / min", w.rate)
        } else {
            format!("{} s reload", w.reload)
        };
        let accuracy = w.accuracy_at(self.rank);
        let moving = w.moving_accuracy_at(self.rank).map_or_else(
            || "-".to_string(),
            |chance| format!("{:.0}%", chance * 100.),
        );
        let damage = w.damage_at(self.rank);
        let values = [
            (
                Icon::Range,
                "Range",
                weapon_range(w),
                false,
                if w.artillery.is_some() {
                    "Minimum and maximum distance to the aim point."
                } else {
                    "Maximum firing distance to a valid target."
                },
            ),
            (
                Icon::AimTime,
                "Aim time",
                format!("{} s", crew_seconds(w.aim, self.rank)),
                self.rank > 0,
                if w.plane_aim.is_some() {
                    "Time to the first shot differs for helicopters and planes."
                } else {
                    "Time spent aiming before the first shot at a new target."
                },
            ),
            (
                Icon::FireRate,
                "Fire rate",
                rate,
                false,
                if burst {
                    "Rounds per minute during a burst. Reload starts after the last round."
                } else {
                    "Rounds fired per minute, or reload time between shots."
                },
            ),
            (
                Icon::Ammo,
                "Ammo",
                ammo,
                false,
                if burst && w.needs_supply(self.unit) {
                    "Shots are the full reserve. The last burst stops when it runs out."
                } else if burst {
                    "Rounds per burst. The weapon reloads automatically after each burst."
                } else if fixed {
                    LAUNCH_HINT.as_str()
                } else if w.smoke.is_some() {
                    "Explosive and smoke shells share this ammunition. Both need resupply when empty."
                } else if self.unit.limited_ammo() {
                    "Total shots available before this unit needs resupply."
                } else {
                    "Shots per clip. This weapon reloads automatically."
                },
            ),
            (
                Icon::Accuracy,
                "Accuracy",
                format!("{:.0}% / {moving}", accuracy * 100.),
                accuracy > w.accuracy,
                if w.guided {
                    if w.moving_accuracy.is_none() {
                        "Guided missiles keep their accuracy at all ranges. Stop to aim and fire."
                    } else if self.unit.category == "AIR" {
                        "Guided missiles keep their accuracy at all ranges. Planes use moving accuracy."
                    } else {
                        "Stationary / moving. Guided missiles keep their accuracy at all ranges."
                    }
                } else if !w.uses_direct_falloff() {
                    "Stationary / moving. A dash means the unit must stop to aim and fire."
                } else if w.moving_accuracy.is_none() {
                    "Accuracy at half range. Closer shots are more accurate. Stop to aim and fire."
                } else if self.unit.category == "AIR" {
                    "Accuracy at half range. Planes always use moving accuracy, even while circling."
                } else {
                    "Stationary / moving at half range. Longer shots and cover reduce accuracy."
                },
            ),
            (
                Icon::Damage,
                "Damage",
                damage.to_string(),
                damage > w.damage,
                if fixed {
                    "Each hit deals fixed damage and ignores armour."
                } else if w.can_breach() {
                    "Base damage per hit. Close hits deal more. Can break building tiers."
                } else if w.ground {
                    "Base damage per hit. Close hits deal more. Cannot break building tiers."
                } else {
                    "Base damage per hit. Close hits can deal more damage."
                },
            ),
            (
                Icon::Penetration,
                "Penetration",
                w.penetration.to_string(),
                false,
                if fixed {
                    "A hit bypasses the armour check."
                } else {
                    "Guns hold fire or switch targets if they cannot pierce the facing armour."
                },
            ),
            (
                Icon::Suppression,
                "Morale loss",
                w.morale_loss.to_string(),
                false,
                MORALE_HINT.as_str(),
            ),
        ];
        let (label_size, size, line, side) = if row < 40. {
            (11., 12., 13., 13.)
        } else if row < 50. {
            (12., 14., 18., 16.)
        } else {
            (13., 16., 22., 18.)
        };
        let width = 108.5;
        l.block([308., y, 434., 2. * row], NAVY);
        l.block([314., y + row, 422., 1.], RULE);
        for (i, (icon, label, value, improved, note)) in values.into_iter().enumerate() {
            let x = 308. + width * (i % 4) as f32;
            let y = y + row * (i / 4) as f32;
            if i % 4 != 0 {
                l.block([x, y + 4., 1., row - 8.], RULE);
            }
            if icon == Icon::Ammo {
                hover.stat(
                    [x, y, width, row],
                    format!("Ammo  ·  {} supply per round", w.supply_cost),
                    note,
                );
            } else {
                hover.stat([x, y, width, row], label, note);
            }
            let col = if improved { GREEN } else { IVORY };
            let split = match i {
                0 => w
                    .helicopter_range
                    .map(|hel| (format!("HEL {hel} m"), format!("AIR {} m", w.range))),
                1 => w.plane_aim.map(|plane| {
                    (
                        format!("HEL {} s", crew_seconds(w.aim, self.rank)),
                        format!("AIR {} s", crew_seconds(plane, self.rank)),
                    )
                }),
                3 if burst && w.needs_supply(self.unit) => {
                    Some((value.clone(), format!("{} shots", w.ammo)))
                }
                4 if row >= 40. => Some((
                    format!("Still {:.0}%", accuracy * 100.),
                    format!("Moving {moving}"),
                )),
                _ => None,
            };
            let centre = y + row / 2.;
            let (top, height) = if split.is_some() {
                let third = (row / 3.).floor().min(19.);
                (centre - 1.5 * third, third)
            } else {
                (centre - line, line)
            };
            // Centre the caption and icon together, with the full width free
            // beneath them for values such as burst size and ammunition reserve.
            let side = f32::min(side, height);
            let group = side + 4. + label.len() as f32 * label_size * 0.5;
            let left = x + (width - group) * 0.5;
            symbol(
                l,
                icon,
                left,
                top + height / 2.,
                side,
                if improved { GREEN } else { GOLD },
            );
            let text = left + side + 4.;
            l.label(
                [text, top, x + width - text - 1., height],
                label,
                label_size,
                MUTED,
            );
            if let Some((first, second)) = split {
                let font = if height < 18. { 12. } else { 14. };
                l.text([x, top + height, width, height], first, font, col, CLEAR);
                l.text(
                    [x, top + 2. * height, width, height],
                    second,
                    font,
                    col,
                    CLEAR,
                );
            } else {
                l.text([x, centre, width, line], value, size, col, CLEAR);
            }
        }
    }
}

#[test]
fn burst_profiles_show_rate_reload_and_limited_reserve_separately() {
    for (id, labels) in [
        (
            "sdf_bastion_mbt",
            ["400 / min", "10 / burst", "4 s reload", "8 / min"],
        ),
        (
            "sdf_skyfortress_destroyer",
            ["240 / min", "6 / burst", "4 s reload", "10 shots"],
        ),
    ] {
        let unit = catalog().units.iter().find(|unit| unit.id == id).unwrap();
        let mut pane = Layout::default();
        loadout(&mut pane, &mut Hover::default(), unit, 0);
        for label in labels {
            assert!(
                pane.0.iter().any(|item| item.content == label),
                "{id} missing {label}"
            );
        }
    }
}

#[test]
fn all_mount_counts_fit_the_weapon_pane_without_overlapping_their_labels() {
    // The current catalogue goes directly from three to five mounts.
    let mut four = catalog()
        .units
        .iter()
        .find(|u| u.weapons.len() == 5)
        .unwrap()
        .clone();
    four.weapons.truncate(4);
    let area = Rect::new(308., 193., 742., 619.);
    for unit in catalog().units.iter().chain([&four]) {
        let mut pane = Layout::default();
        loadout(&mut pane, &mut Hover::default(), unit, 2);
        let symbols = pane.0.iter().filter(|item| item.icon.is_some()).count();
        assert_eq!(symbols, unit.weapons.len() * 11, "{}", unit.id);
        let content = pane.0.iter().filter(|item| {
            item.icon.is_some() || item.weapon.is_some() || !item.content.is_empty()
        });
        for (i, item) in content.clone().enumerate() {
            assert!(area.contains(item.rect.min) && area.contains(item.rect.max));
            for other in content.clone().skip(i + 1) {
                assert!(
                    item.rect.intersect(other.rect).area() < 0.005,
                    "{} {} {:?} overlaps {} {:?}",
                    unit.id,
                    item.content,
                    item.icon,
                    other.content,
                    other.icon
                );
            }
        }
    }
}

#[test]
fn artillery_lists_blast_radius_and_spread_including_secondary_mortars() {
    for id in ["sdf_tremor_cannon", "sdf_mortar_team", "sdf_behemoth"] {
        let unit = catalog().units.iter().find(|u| u.id == id).unwrap();
        let a = unit.weapons.iter().find_map(|w| w.artillery).unwrap();
        let mut pane = Layout::default();
        loadout(&mut pane, &mut Hover::default(), unit, 0);
        let range = if id == "sdf_tremor_cannon" {
            "2–20 km"
        } else {
            "0.5–5 km"
        };
        assert!(
            pane.0.iter().any(|item| item.content.contains(range)),
            "{id} missing {range}"
        );
        let stats = format!(
            "Blast {} m   ·   Spread {}–{} m",
            a.blast_radius, a.min_spread, a.max_spread
        );
        assert!(
            pane.0.iter().any(|item| item.content.contains(&stats)),
            "{id} missing {stats}"
        );
    }
}
