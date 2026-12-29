//! Comparisons and deck totals for the editable draft.
use super::*;
use crate::field::deployed;
use icons::Icon;
use isle_rules::catalog::UnitType;
use std::collections::BTreeMap;
use ui::button;

#[derive(Default)]
pub(super) struct Strength {
    pub squads: u32,
    pub personnel: u32,
    pub armed: u32,
    commanders: u32,
    fast: u32,
    support: u32,
    forward: BTreeMap<u32, u32>,
}

impl Strength {
    pub fn new(cards: &[Card]) -> Self {
        let mut force = Self::default();
        let units = &catalog().units;
        for card in cards {
            let unit = &units[card.unit];
            let quantity = card.quantity;
            if unit.commander {
                force.commanders += quantity;
            }
            if let Some(carrier) = card.transport {
                force.squads += quantity;
                force.personnel += quantity * unit.model_count;
                if !units[carrier].weapons.is_empty() {
                    force.armed += quantity;
                }
            }
            let mover = &units[card.transport.unwrap_or(card.unit)];
            if mover.road * mover.speed_factor(card.veterancy) >= UnitType::FAST_ROAD_KMH {
                force.fast += quantity;
            }
            if matches!(unit.category.as_str(), "ART" | "AIR" | "HEL") {
                force.support += quantity;
            }
            if unit.forward > 0. {
                *force.forward.entry(unit.forward as u32).or_default() += quantity;
            }
        }
        force
    }
}

pub(super) fn draw(l: &mut Layout, a: &Armoury, hover: &mut Hover) {
    button(
        l,
        [14., 85., 130., 32.],
        "Compare",
        Edit::Analysis(false),
        !a.analysis,
    );
    button(
        l,
        [150., 85., 130., 32.],
        "Deck analysis",
        Edit::Analysis(true),
        a.analysis,
    );
    if a.analysis {
        analysis(l, &a.draft);
        return;
    }
    let units = &catalog().units;
    let unit = &units[a.focus()];
    let pinned = a.pinned.map(|id| &units[id]);
    l.text([14., 313., 266., 23.], &unit.name, 14., IVORY, CLEAR);
    button(
        l,
        [14., 337., 69., 25.],
        if pinned.is_some() { "Unpin" } else { "Pin" },
        Edit::Pin,
        false,
    );
    if a.choice.transport.is_some() {
        button(
            l,
            [86., 337., 110., 25.],
            if a.carrier {
                "View squad"
            } else {
                "View carrier"
            },
            Edit::Carrier,
            false,
        );
    }
    button(l, [199., 337., 81., 25.], "Enlarge", Edit::Enlarge, false);
    let (speed_label, speed_hint) = if pinned.is_some_and(|other| other.can_fly() != unit.can_fly())
    {
        (
            "Speed km/h",
            "Road and field speeds for ground units, cruise speed for aircraft.",
        )
    } else if unit.can_fly() {
        (
            "Cruise km/h",
            "How fast this aircraft flies, in kilometres per hour.",
        )
    } else {
        (
            "Road/field km/h",
            "Road speed first, then speed across open ground.",
        )
    };
    let values = |u: &UnitType, rank| {
        let [front, side, back, top] = u.armor;
        [
            (
                Icon::Category,
                "Category",
                if u.capacity > 0 && u.category == "INF" {
                    "TRP".into()
                } else if u.helicopter && u.commander {
                    "LOG · HEL".into()
                } else if u.helicopter {
                    match u.hp {
                        4. => "Light HEL".into(),
                        6. => "Med HEL".into(),
                        8. => "Heavy HEL".into(),
                        _ => u.category.clone(),
                    }
                } else {
                    u.category.clone()
                },
                "The division roster groups units by their battlefield role.",
            ),
            (
                Icon::Cost,
                "Base cost",
                format!("{} cr", u.cost),
                "Credits for this unit alone. A transport costs extra.",
            ),
            (
                Icon::Health,
                "Health",
                u.hp.to_string(),
                "The unit is destroyed when its health reaches zero.",
            ),
            (
                Icon::Deploys,
                "Deploys",
                deployed(u),
                "How many troops or vehicles arrive in one purchase.",
            ),
            (
                Icon::Command,
                "Command",
                if u.commander { "Yes" } else { "No" }.to_string(),
                "Command units capture objectives and help allies rally.",
            ),
            (
                Icon::Optics,
                "Optics",
                u.optics.clone(),
                "Better optics help spot targets at greater distances.",
            ),
            (
                Icon::Sight,
                "Sight",
                match u.ground_sight() {
                    None => format!("Air {} m", u.air_sight.max(u.sight)),
                    Some(range) => format!("{range} m"),
                },
                "Maximum spotting distance before stealth and cover.",
            ),
            (
                Icon::Stealth,
                "Base stealth",
                u.stealth_rating.clone(),
                "Stealth makes this unit harder to detect. Firing reduces it.",
            ),
            (Icon::Speed, speed_label, speed(u, rank), speed_hint),
            (
                Icon::Turn,
                "Turn °/s",
                format!("{:.1}", u.turn_rate(rank).to_degrees()),
                "How many degrees the unit can turn in one second.",
            ),
            (
                Icon::Turret,
                "Turret °/s",
                u.turret_deg_per_sec
                    .map_or_else(|| "-".into(), |v| v.to_string()),
                "Degrees per second relative to the hull. A dash means this unit has no turret.",
            ),
            (
                Icon::Morale,
                "Morale recovery",
                if u.recovery_factor(rank) > 1. {
                    format!("+{:.0}%", (u.recovery_factor(rank) - 1.) * 100.)
                } else {
                    "Base".into()
                },
                "Higher ranks recover morale faster and rally sooner.",
            ),
            (
                Icon::Armour,
                "Front / side",
                format!("{front}/{side}"),
                "Armour against attacks from the front and flanks.",
            ),
            (
                Icon::RearArmour,
                "Rear / top",
                format!("{back}/{top}"),
                "Armour against attacks from behind and above.",
            ),
        ]
    };
    let rank = a.choice.veterancy;
    let pinned_stats = pinned.map(|u| values(u, a.pinned_rank));
    let (hovered_unit, hovered_rank) = pinned
        .filter(|_| hover.cursor.is_some_and(|p| (130.0..205.0).contains(&p.x)))
        .map_or((unit, rank), |other| (other, a.pinned_rank));
    let trained = values(unit, 0);
    for (i, (icon, label, value, hint)) in values(unit, rank).into_iter().enumerate() {
        let y = 365. + 16. * i as f32;
        if i % 2 == 0 {
            l.block([14., y, 266., 16.], NAVY);
        }
        let row = [14., y, 266., 16.];
        if icon == Icon::Speed
            && let Some([acceleration, braking]) = drive_rates(hovered_unit, hovered_rank)
        {
            hover.stat(row, label, format!("{hint}\n{acceleration}  ·  {braking}"));
        } else if icon == Icon::Turn && hovered_unit.wheeled() {
            hover.stat(
                row,
                format!("{label} · Minimum radius {} m", hovered_unit.min_turn_radius_m()),
                "Maximum turn rate in degrees per second. The vehicle follows an arc when driving or reversing.",
            );
        } else {
            hover.stat(row, label, hint);
        }
        symbol(l, icon, 17., y + 8., 15., MUTED);
        let size = if label.len() > 12 { 11. } else { 13. };
        l.label([35., y, 95., 16.], label, size, IVORY);
        let stat_size = |text: &str| if text.chars().count() > 11 { 11. } else { 12. };
        if let Some(ref stats) = pinned_stats {
            let pinned = &stats[i].2;
            l.text([130., y, 75., 16.], pinned, stat_size(pinned), MUTED, CLEAR);
        }
        let ink = if value != trained[i].2 { GREEN } else { GOLD };
        l.text([205., y, 75., 16.], &value, stat_size(&value), ink, CLEAR);
    }
    let count = unit.weapons.len();
    let details = if unit.capacity > 0 {
        Some((
            Icon::Capacity,
            format!(
                "Carries {} squad{}",
                unit.capacity,
                if unit.capacity == 1 { "" } else { "s" }
            ),
            "Capacity",
            "The maximum number of infantry squads aboard at once.",
        ))
    } else if unit.supply_radius() > 0. {
        Some((
            Icon::Resupply,
            format!(
                "{} supply · {} m",
                unit.supply_capacity,
                unit.supply_radius()
            ),
            "Supply points and radius",
            {
                static SERVICE: LazyLock<String> = LazyLock::new(|| {
                    format!(
                        "Stationary service takes {} s. Trucks and helicopters refill at friendly FOBs.",
                        tick_seconds(isle_rules::SUPPLY_SERVICE_TICKS)
                    )
                });
                SERVICE.as_str()
            },
        ))
    } else if unit.category == "AIR" {
        Some((
            Icon::Fuel,
            format!("Fuel   {} s", tick_seconds(unit.fuel_ticks())),
            "Fuel",
            "Flight time includes the reserve needed to return home.",
        ))
    } else {
        crate::sight::air_ring(unit).map(|(label, range)| {
            (
                Icon::Air,
                format!("{label}   {range} m"),
                "Air sight",
                "Detection range against airborne targets.",
            )
        })
    };
    let button_rect = if let Some((icon, details, title, hint)) = details {
        symbol(l, icon, 17., 603., 16., MUTED);
        l.label([36., 589., 136., 28.], details, 12., MUTED);
        hover.stat([14., 589., 157., 28.], title, hint);
        [173., 589., 107., 28.]
    } else {
        [14., 589., 266., 28.]
    };
    let label = match count {
        0 => "Unarmed".into(),
        1 => format!("{count} weapon ›"),
        n => format!("{n} weapons ›"),
    };
    button(l, button_rect, label, Edit::Weapons, false);
    if count > 0 {
        symbol(
            l,
            Icon::Weapon,
            button_rect[0] + (button_rect[2] - 104.) / 2.,
            603.,
            15.,
            MUTED,
        );
    }
}

pub(super) fn enlarged(l: &mut Layout, a: &Armoury) {
    let unit = &catalog().units[a.focus()];
    l.label([18., 80., 424., 44.], &unit.name, 19., IVORY);
    if a.choice.transport.is_some() {
        button(
            l,
            [449., 86., 128., 32.],
            if a.carrier {
                "View squad"
            } else {
                "View carrier"
            },
            Edit::Carrier,
            false,
        );
    }
    button(
        l,
        [583., 86., 153., 32.],
        "Back to stats",
        Edit::Enlarge,
        false,
    );
    for (x, icon, value) in [
        (18., Icon::Deploys, deployed(unit)),
        (168., Icon::Health, format!("{} HP", unit.hp)),
        (
            294.,
            Icon::Rank,
            RANKS[a.choice.veterancy as usize].to_string(),
        ),
    ] {
        symbol(l, icon, x, 594., 20., MUTED);
        l.label([x + 26., 574., 100., 40.], value, 15., GOLD);
    }
    button(l, [584., 576., 152., 32.], "Weapons", Edit::Weapons, false);
}

fn analysis(l: &mut Layout, deck: &Deck) {
    let strength = Strength::new(&deck.cards);
    l.label([16., 130., 262., 26.], "FULL DECK STRENGTH", 15., GOLD);
    let forward = strength.forward.values().sum();
    let fast = format!("Fast   /   {}+ km/h", UnitType::FAST_ROAD_KMH);
    for (i, (label, count)) in [
        ("Infantry squads", strength.squads),
        ("Personnel", strength.personnel),
        ("Armed carriers", strength.armed),
        (fast.as_str(), strength.fast),
        ("Air or artillery", strength.support),
        ("Forward deployment", forward),
    ]
    .into_iter()
    .enumerate()
    {
        let y = 165. + i as f32 * 33.;
        l.label([16., y, 190., 28.], label, 14., IVORY);
        l.text(
            [212., y, 67., 28.],
            count.to_string(),
            14.,
            if count == 0 { MUTED } else { GOLD },
            NAVY,
        );
    }
    for (i, (range, n)) in strength.forward.iter().enumerate() {
        l.label(
            [25., 366. + i as f32 * 22., 255., 22.],
            format!("{n} deploy at +{} km", *range as f32 / 1000.),
            13.,
            MUTED,
        );
    }
    l.block([15., 445., 264., 1.], RAISED);
    l.label([16., 459., 264., 25.], "COVERAGE", 14., IVORY);
    for (i, (label, count)) in [
        ("Flag commanders", strength.commanders),
        ("Infantry", strength.squads),
        ("Forward deployment", forward),
        ("Air or artillery support", strength.support),
    ]
    .into_iter()
    .enumerate()
    {
        let y = 488. + 30. * i as f32;
        l.label([16., y, 200., 27.], label, 13., MUTED);
        let missing = count == 0;
        l.text(
            [213., y, 67., 27.],
            if missing { "Missing" } else { "Ready" },
            13.,
            if missing { GOLD } else { GREEN },
            NAVY,
        );
    }
}

fn speed(unit: &UnitType, rank: u32) -> String {
    let factor = unit.speed_factor(rank);
    if unit.can_fly() {
        unit.road.to_string()
    } else {
        format!(
            "{} / {}",
            compact_number(unit.road * factor),
            compact_number(unit.speed * factor)
        )
    }
}

/// Record the hovered cell in editor coordinates. Paint the explanation
/// last so that neither the next card nor a comparison masks it.
#[derive(Default)]
pub(super) struct Hover {
    cursor: Option<Vec2>,
    active: Option<(Rect, String, String)>,
}

impl Hover {
    pub(super) fn new(cursor: Option<Vec2>) -> Self {
        Self {
            cursor,
            active: None,
        }
    }

    pub(super) fn speed(&mut self, bounds: [f32; 4], mover: &UnitType, rank: u32) {
        if let Some([acceleration, braking]) = drive_rates(mover, rank) {
            self.stat(bounds, &mover.name, format!("{acceleration}  ·  {braking}"));
        }
    }

    pub(super) fn stat(
        &mut self,
        [x, y, w, h]: [f32; 4],
        name: impl Into<String>,
        text: impl Into<String>,
    ) {
        let cell = Rect::new(x, y, x + w, y + h);
        if self.cursor.is_some_and(|p| cell.contains(p)) {
            self.active = Some((cell, name.into(), text.into()));
        }
    }

    pub(super) fn paint(&self, l: &mut Layout) {
        let Some((cell, name, text)) = &self.active else {
            return;
        };
        l.text(
            [cell.min.x, cell.min.y, cell.width(), cell.height()],
            "",
            1.,
            IVORY,
            CLEAR,
        )
        .edge = GOLD;
        let x = if cell.min.x < 300. {
            14.
        } else if cell.min.x < 750. {
            308.
        } else {
            752.
        };
        let y = if cell.max.y < 545. {
            cell.max.y + 5.
        } else {
            cell.min.y - 71.
        };
        l.block([x, y, 434., 66.], 0x0b1822);
        l.block([x, y, 3., 66.], GOLD);
        l.label([x + 14., y + 4., 410., 22.], name.as_str(), 14., GOLD);
        l.label([x + 14., y + 24., 410., 38.], text.as_str(), 13., IVORY);
    }
}
