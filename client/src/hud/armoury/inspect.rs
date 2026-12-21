//! Comparisons and deck totals for the editable draft.
use super::*;
use isle_rules::catalog::UnitType;
use std::collections::BTreeMap;
use ui::{button, short};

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
            if units[card.transport.unwrap_or(card.unit)].road >= 75. {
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

pub(super) fn draw(l: &mut Layout, a: &Armoury) {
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
    l.label([16., 126., 266., 25.], short(&unit.name, 30), 15., GOLD);
    l.label(
        [16., 153., 266., 24.],
        pinned.map_or_else(
            || "Pin this unit to compare cards.".into(),
            |u| format!("Pin     {}", short(&u.name, 27)),
        ),
        13.,
        MUTED,
    );
    button(
        l,
        [14., 185., 130., 30.],
        if pinned.is_some() {
            "Unpin"
        } else {
            "Pin unit"
        },
        Edit::Pin,
        false,
    );
    if a.choice.transport.is_some() {
        button(
            l,
            [150., 185., 130., 30.],
            if a.carrier {
                "View squad"
            } else {
                "View carrier"
            },
            Edit::Carrier,
            false,
        );
    }
    let speed_label = if pinned.is_some_and(|other| other.can_fly() != unit.can_fly()) {
        "Speed km/h"
    } else if unit.can_fly() {
        "Cruise km/h"
    } else {
        "Road/field km/h"
    };
    let values = |u: &UnitType| {
        let [front, side, back, top] = u.armor;
        [
            (
                "Category",
                if u.helicopter && u.commander {
                    "LOG · Light HEL".into()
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
            ),
            ("Base cost", format!("{} cr", u.cost)),
            ("Health", u.hp.to_string()),
            ("Models", u.model_count.to_string()),
            (
                "HP / model",
                format!("{:.1}", u.hp / u.model_count.max(1) as f32),
            ),
            (
                "Command",
                if u.commander { "Yes" } else { "No" }.to_string(),
            ),
            ("Optics", u.optics.clone()),
            (
                "Sight",
                match u.ground_sight() {
                    None => format!("Air {} m", u.air_sight.max(u.sight)),
                    Some(range) => format!("{range} m"),
                },
            ),
            ("Base stealth", u.stealth_rating.clone()),
            (
                speed_label,
                if u.can_fly() {
                    u.road.to_string()
                } else {
                    format!("{} / {}", u.road, u.speed)
                },
            ),
            ("Front / side", format!("{front}/{side}")),
            ("Rear / top", format!("{back}/{top}")),
        ]
    };
    let baseline = pinned.map(values);
    for (i, (label, value)) in values(unit).into_iter().enumerate() {
        let y = 226. + 21. * i as f32;
        if i % 2 == 0 {
            l.block([14., y, 266., 21.], NAVY);
        }
        let size = if label.len() > 12 { 11. } else { 13. };
        l.label([20., y, 96., 21.], label, size, IVORY);
        if let Some(ref stats) = baseline {
            l.text([117., y, 81., 21.], stats[i].1.clone(), 12., MUTED, CLEAR);
        }
        l.text([199., y, 81., 21.], value, 12., GOLD, CLEAR);
    }
    l.label([16., 483., 262., 22.], "EQUIPMENT", 13., MUTED);
    for (i, item) in unit.weapons.iter().enumerate() {
        l.label(
            [16., 505. + 20. * i as f32, 264., 20.],
            format!("{} × {}", item.count, short(&item.name, 30)),
            13.,
            IVORY,
        );
    }
    if let Some(w) = unit.weapons.first().filter(|_| unit.air_defence.is_some()) {
        let stock = if unit.limited_ammo() {
            format!("{} missiles", w.ammo)
        } else {
            "Auto reload".into()
        };
        if let Some(radius) = w.helicopter_range {
            let rank = a.choice.veterancy;
            l.label(
                [16., 527., 264., 20.],
                format!("HEL {radius} m  •  AIR {} m", w.range),
                13.,
                GOLD,
            );
            l.label(
                [16., 548., 264., 20.],
                format!(
                    "{}  •  {:.0}% hit  •  {} damage",
                    RANKS[rank as usize],
                    100. * w.accuracy_at(rank),
                    w.damage_at(rank)
                ),
                13.,
                IVORY,
            );
            l.label(
                [16., 569., 264., 20.],
                format!("{}  •  {stock}", aa_aim(w)),
                13.,
                MUTED,
            );
            l.label(
                [16., 590., 264., 20.],
                "Firing reveals team to helis for 3s",
                13.,
                GOLD,
            );
            return;
        }
        let targets = if w.ground {
            "Air and ground"
        } else {
            "Air only"
        };
        let mut range = format!("{} m  •  {}", w.range, aa_aim(w));
        let mut damage = format!("{targets}  •  {} damage", w.damage);
        if w.plane_aim.is_some() {
            damage.push_str(&format!("  •  {stock}"));
        } else {
            range.push_str(&format!("  •  {stock}"));
        }
        l.label([16., 527., 264., 20.], range, 13., GOLD);
        l.label([16., 548., 264., 20.], damage, 13., IVORY);
        if let Some((label, radius)) = crate::sight::air_ring(unit) {
            l.label(
                [16., 569., 264., 20.],
                format!("{label}  •  Detection {radius} m"),
                13.,
                GOLD,
            );
        }
    }
    if unit.category == "AIR" {
        let seconds = unit.fuel_ticks() / isle_rules::HZ;
        l.label(
            [16., 590., 264., 20.],
            format!("Full fuel  •  {}m {:02}s", seconds / 60, seconds % 60),
            13.,
            IVORY,
        );
    }
    if unit.weapons.is_empty() {
        l.label([16., 505., 264., 20.], "Unarmed", 13., IVORY);
    }
}

fn analysis(l: &mut Layout, deck: &Deck) {
    let strength = Strength::new(&deck.cards);
    l.label([16., 130., 262., 26.], "FULL DECK STRENGTH", 15., GOLD);
    let forward = strength.forward.values().sum();
    for (i, (label, count)) in [
        ("Infantry squads", strength.squads),
        ("Personnel", strength.personnel),
        ("Armed carriers", strength.armed),
        ("Fast   /   75+ km/h", strength.fast),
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
            format!("{n} deploy at +{} km", range / 1000),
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
