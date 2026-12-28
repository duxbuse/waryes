//! Expand only authored guide copy. Key names refer to the player's bindings,
//! while rule names read the current match or the compiled catalogue.
use super::{Game, Hotkey, compact_number};
use isle_rules::{
    self as rules, Battery, HZ, ShellKind, Unit,
    catalog::{AirDefence, Catalog, UnitType, Weapon, catalog, crew_time},
    maps,
};

pub(super) fn expand(game: &Game, mut text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    while let Some((prefix, rest)) = text.split_once('{') {
        let (name, tail) = rest
            .split_once('}')
            .expect("unterminated guide placeholder");
        out.push_str(prefix);
        out.push_str(&value(game, name));
        text = tail;
    }
    out.push_str(text);
    out
}

fn seconds(ticks: u32) -> String {
    compact_number(ticks as f32 / HZ as f32)
}

fn duration(ticks: u32) -> String {
    if ticks.is_multiple_of(60 * HZ) {
        format!("{} min", ticks / (60 * HZ))
    } else {
        format!("{} s", seconds(ticks))
    }
}

fn grouped(n: u32) -> String {
    if n < 1000 {
        n.to_string()
    } else {
        format!("{},{:03}", grouped(n / 1000), n % 1000)
    }
}

fn value(game: &Game, name: &str) -> String {
    let state = game.state();
    match name {
        "km" => compact_number(state.map().size / 1000.),
        "capture" => seconds(rules::CAPTURE_TICKS),
        "score" => seconds(rules::SCORE_TICKS),
        "relay_interval" => duration(rules::RELAY_INTERVAL_TICKS),
        "relay_size" => compact_number(rules::RELAY_SIZE),
        "warning" => duration(rules::RELAY_WARNING_TICKS),
        "reminder" => duration(rules::RELAY_REMINDER_TICKS),
        "relay_duration" => duration(rules::RELAY_OPEN_TICKS),
        "hold" => seconds(rules::RELAY_HOLD_TICKS),
        "shift" => rules::RELAY_SHIFT_METRES.to_string(),
        "slide" => seconds(rules::RELAY_SLIDE_TICKS),
        "goal" => grouped(state.goal()),
        "duration" => duration(state.duration()),
        "landing" => seconds(rules::LANDING_TICKS),
        "save_group" => Hotkey::Save1.title().into(),
        "dig" => seconds(rules::DIG_IN_TICKS),
        "wall" => compact_number(100. * (1. - Unit::GARRISON_DAMAGE_FRACTION)),
        "cover_morale" => compact_number(100. * (1. - Unit::COVER_MORALE_LOSS_FRACTION)),
        "suppressed" => Unit::SUPPRESSED_MORALE.to_string(),
        "route" => Unit::ROUT_MORALE.to_string(),
        "service" => seconds(rules::SUPPLY_SERVICE_TICKS),
        "mobile" => UnitType::MOBILE_SUPPLY_RADIUS.to_string(),
        "fob" => UnitType::FOB_SUPPLY_RADIUS.to_string(),
        "fuel" => UnitType::RESERVE_FUEL_PERCENT.to_string(),
        "health" => compact_number(UnitType::EVAC_HEALTH_FRACTION * 100.),
        "airwing" => rules::AIRWING_LIMIT.to_string(),
        "overhead" => maps::OVERHEAD_COVER_RANGE.to_string(),
        "credits" => grouped(rules::START_CREDITS),
        "income" => grouped(rules::INCOME),
        "interval" => duration(rules::INCOME_TICKS),
        "seek" => crate::replay::SEEK_SECONDS.to_string(),
        "train" => rules::TRAIN_CAPACITY.to_string(),
        "exposure" => seconds(Unit::EXPOSURE_TICKS),
        "woods" => maps::WOODLAND_TREE_LIMIT.to_string(),
        "open" => maps::OPEN_TREE_LIMIT.to_string(),
        "grenade" => rules::GRENADE_RANGE.to_string(),
        "canister" => seconds(rules::CANISTER_SMOKE_TICKS),
        "contact" => rules::SMOKE_CONTACT_RANGE.to_string(),
        "veteran" => compact_number(100. - crew_time(100., 1)),
        "elite" => compact_number(100. - crew_time(100., 2)),
        "arc" => Battery::ARC_DEGREES.to_string(),
        _ if name.starts_with(char::is_uppercase) => game.named_key_label(name),
        _ => catalogue_value(catalog(), name),
    }
}

// A shared stat is printed once. Different profiles or divisions show a range
// instead of silently treating the first entry as universal.
fn span(mut values: impl Iterator<Item = f32>) -> String {
    let Some(first) = values.next() else {
        return "—".into();
    };
    let (low, high) = values.fold((first, first), |(lo, hi), n| (lo.min(n), hi.max(n)));
    if low == high {
        if low >= 1000. && low.fract() == 0. {
            return grouped(low as u32);
        }
        compact_number(low)
    } else {
        format!("{}–{}", compact_number(low), compact_number(high))
    }
}

fn catalogue_value(data: &Catalog, name: &str) -> String {
    let stock = |category: &str| {
        span(
            data.divisions
                .iter()
                .flat_map(|d| &d.roster)
                .filter(|entry| {
                    let unit = &data.units[entry.unit];
                    unit.commander && unit.category == category
                })
                .flat_map(|e| e.availability)
                .filter(|&n| n > 0)
                .map(|n| n as f32),
        )
    };
    let guided = || {
        data.units
            .iter()
            .filter(|u| u.air_defence == Some(AirDefence::Guided))
    };
    let aa = |class| {
        data.units
            .iter()
            .filter(move |u| u.air_defence == Some(class))
            .flat_map(|u| &u.weapons)
            .filter(|w| w.air)
    };
    let ranks = |stat: fn(&Weapon, u32) -> f32, suffix: &str| {
        [0, 1, 2]
            .map(|rank| {
                let range = span(aa(AirDefence::Manpads).map(|w| stat(w, rank)));
                format!("{range}{suffix}")
            })
            .join(" / ")
    };
    let weapons = || data.units.iter().flat_map(|u| &u.weapons);
    let rounds = |launcher| {
        span(
            data.units
                .iter()
                .filter(|u| u.deployment.is_some())
                .filter(|u| {
                    u.weapons.first().is_some_and(|w| {
                        matches!(
                            ShellKind::from_weapon(&w.id),
                            Some(ShellKind::Rocket | ShellKind::Missile)
                        ) == launcher
                    })
                })
                .map(|u| u.volley_size() as f32),
        )
    };
    match name {
        "inf_stock" => stock("INF"),
        "log_stock" => stock("LOG"),
        "tnk_stock" => stock("TNK"),
        "plane_aim" => span(aa(AirDefence::Guided).map(|w| w.plane_aim_at(0))),
        "heli_aim" => span(aa(AirDefence::Guided).map(|w| w.aim_at(0))),
        "air_optics" => span(guided().map(UnitType::air_optical_range)),
        "ground_optics" => span(guided().filter_map(UnitType::ground_sight)),
        "accuracy" => ranks(|w, rank| w.accuracy_at(rank).clamp(0., 1.) * 100., "%"),
        "damage" => ranks(|w, rank| w.damage_at(rank).round(), ""),
        "heli_range" => span(aa(AirDefence::Manpads).map(Weapon::helicopter_reach)),
        "stealth" => data.cover_stealth_tiers.to_string(),
        "shell_smoke" => span(weapons().filter_map(|w| w.smoke.map(|s| s.duration))),
        "minimum" => span(
            weapons()
                .filter(|w| w.artillery.is_some())
                .map(|w| w.minimum_range() / w.range * 100.),
        ),
        "guns" => rounds(false),
        "launchers" => rounds(true),
        _ => panic!("unknown guide rule {name}"),
    }
}
