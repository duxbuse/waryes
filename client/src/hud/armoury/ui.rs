use super::*;
use icons::Icon;
use isle_rules::catalog::MAX_POINTS;

pub(super) fn short(name: &str, limit: usize) -> String {
    if name.chars().count() <= limit {
        name.into()
    } else {
        name.chars().take(limit - 1).chain(['…']).collect()
    }
}

pub(super) fn button(
    l: &mut Layout,
    rect: [f32; 4],
    label: impl Into<String>,
    edit: Edit,
    active: bool,
) {
    let tab = matches!(
        edit,
        Edit::Cards | Edit::Weapons | Edit::Analysis(_) | Edit::Category(_) | Edit::Rank(_)
    );
    let (ink, fill) = match (tab, active) {
        (true, true) => (GOLD, SELECTED),
        (true, false) => (MUTED, CLEAR),
        (false, true) => (INK, GOLD),
        (false, false) => (IVORY, NAVY),
    };
    l.text(rect, label, 13., ink, fill).action = Some(Action::Armoury(edit));
    if tab && active {
        let [x, y, w, h] = rect;
        l.block([x, y + h - 2., w, 2.], GOLD);
    }
}

// The whole row takes input, including the numbers and the space between columns.
fn row(l: &mut Layout, rect: [f32; 4], edit: Edit, selected: bool) {
    let [x, y, _, h] = rect;
    let fill = if selected { SELECTED } else { CLEAR };
    l.text(rect, "", 1., IVORY, fill).action = Some(Action::Armoury(edit));
    if selected {
        l.block([x, y + 3., 2., h - 6.], GOLD);
    }
}

fn page(l: &mut Layout, x: f32, y: f32, current: usize, count: usize, action: fn(usize) -> Edit) {
    if count <= 1 {
        return;
    }
    button(
        l,
        [x, y, 30., 28.],
        "‹",
        action((current + count - 1) % count),
        false,
    );
    l.text(
        [x + 30., y, 54., 28.],
        format!("{} / {count}", current + 1),
        13.,
        MUTED,
        CLEAR,
    );
    button(
        l,
        [x + 84., y, 30., 28.],
        "›",
        action((current + 1) % count),
        false,
    );
}

// Keep the glyph and its value together, without intercepting row actions.
fn badge(
    l: &mut Layout,
    icon: Icon,
    [x, y, w, h]: [f32; 4],
    value: impl Into<String>,
    size: f32,
    ink: u32,
) {
    let side = (size + 3.).min(h);
    symbol(l, icon, x, y + h / 2., side, ink);
    l.label([x + side + 3., y, w - side - 3., h], value, size, ink);
}

fn tint(deck: &Deck) -> u32 {
    faction_style(deck.division).1
}

pub(super) fn draw(l: &mut Layout, g: &Game) {
    let a = &g.armoury;
    let start = l.0.len();
    // Keep the comparison pane's coordinates and centre the entire window.
    let window = Rect::new(0., 20., 1200., 660.);
    let offset = (g.size * 0.5 - window.center()).round();
    let mut hover = inspect::Hover::new(
        g.cursor
            .filter(|_| a.typing.is_none() && g.gestures.ui_press.is_none())
            .map(|p| p - offset),
    );
    if a.preview().is_some() {
        let pane = a.preview_area();
        for rect in [
            [0., 20., 1200., pane.min.y - 20.],
            [0., pane.min.y, pane.min.x, pane.height()],
            [pane.max.x, pane.min.y, 1200. - pane.max.x, pane.height()],
            [0., pane.max.y, 1200., 660. - pane.max.y],
        ] {
            l.block(rect, INK);
        }
    } else {
        l.block([0., 20., 1200., 640.], INK);
    }
    l.block([0., 20., 1200., 54.], NAVY);
    l.block([16., 37., 3., 20.], GOLD);
    l.label([30., 20., 135., 54.], "ARMOURY", 19., IVORY);
    button(
        l,
        [169., 30., 109., 34.],
        if a.inspecting { "Decks" } else { "Inspect" },
        Edit::Inspect,
        false,
    );
    for x in [294., 605.] {
        l.block([x, 36., 1., 22.], RULE);
    }
    for (x, name, edit) in [
        (304., "New deck", Edit::New),
        (402., "Clone", Edit::Clone),
        (500., "Rename", Edit::Rename),
        (615., "Copy code", Edit::Share),
        (713., "Import", Edit::Import),
    ] {
        l.text([x, 30., 96., 34.], name, 13., IVORY, CLEAR).action = Some(Action::Armoury(edit));
    }
    button(l, [951., 30., 124., 34.], "Save deck", Edit::Save, true);
    l.small([1083., 30., 101., 34.], "Back", Action::Back, false);
    l.block([0., 73., 1200., 1.], RULE);
    let points = a.draft.points().unwrap_or_default();
    l.block([756., 74., 1., 546.], RULE);
    if a.enlarged {
        inspect::enlarged(l, a);
    } else {
        l.block([294., 74., 1., 546.], RULE);
        if a.inspecting {
            inspect::draw(l, a, &mut hover);
        } else {
            library(l, a);
        }
        army(l, a, points, &mut hover);
    }
    roster(l, a, MAX_POINTS.saturating_sub(points), &mut hover);
    l.block([0., 620., 1200., 1.], RULE);
    let enlarged_hint;
    let (message, colour) = if a.enlarged {
        enlarged_hint =
            g.key_hint("Select a unit or transport to inspect its model. {Back} returns to stats.");
        (enlarged_hint.as_str(), MUTED)
    } else if g
        .gestures
        .ui_press
        .is_some_and(|p| matches!(p.action, Action::Armoury(Edit::Choice(_))))
    {
        (
            "Drop on the deck in the middle to add this card. Double-click also adds it.",
            GOLD,
        )
    } else if a.transports_open {
        ("Hover to inspect a transport. Click to select it.", MUTED)
    } else if !a.status.is_empty() {
        (a.status.as_str(), GOLD)
    } else if a.weapons {
        ("Select Cards to return to your deck.", MUTED)
    } else if a.modified() {
        (
            "Unsaved draft. Save to select this deck. Starter decks stay unchanged.",
            GOLD,
        )
    } else {
        (
            "Select a deck to use it in your next match. Clone it to make a separate copy.",
            MUTED,
        )
    };
    l.label([16., 621., 766., 39.], short(message, 91), 13., colour);
    l.text(
        [792., 621., 392., 39.],
        format!(
            "{}    /    {}",
            faction_style(a.draft.division).0,
            a.division().name
        ),
        13.,
        tint(&a.draft),
        CLEAR,
    );
    if let Some(buffer) = &a.typing {
        for item in &mut l.0[start..] {
            item.action = None;
            item.disabled = false;
        }
        l.block([302., 231., 596., 218.], INK);
        l.block([302., 231., 596., 2.], GOLD);
        l.label([322., 247., 500., 42.], "Deck name", 18., IVORY);
        l.text(
            [322., 297., 556., 44.],
            format!("{buffer}▏"),
            15.,
            GOLD,
            RAISED,
        );
        l.label(
            [322., 349., 480., 32.],
            g.key_hint("{ClearName} clears the name. {ApplyName} applies it."),
            13.,
            MUTED,
        );
        button(l, [620., 393., 118., 36.], "Cancel", Edit::Cancel, false);
        button(l, [746., 393., 132., 36.], "Apply", Edit::Accept, true);
    }
    if a.transports_open {
        let opts = &a.entry().transports;
        let y = 428. - opts.len() as f32 * 44.;
        for item in &mut l.0[start..] {
            if item
                .rect
                .intersect(Rect::new(766., y - 3., 1190., 428.))
                .area()
                > 0.
            {
                item.action = None;
                item.content.clear();
                item.icon = None;
            }
        }
        l.block([766., y - 3., 424., 431. - y], NAVY);
        for (i, &id) in opts.iter().enumerate() {
            let carrier = &catalog().units[id];
            let top = y + i as f32 * 44.;
            let selected = a.choice.transport == Some(id);
            row(l, [770., top, 416., 41.], Edit::PickTransport(id), selected);
            l.label(
                [778., top, 266., 20.],
                short(&carrier.name, 34),
                14.,
                if selected { GOLD } else { IVORY },
            );
            badge(
                l,
                Icon::Cost,
                [1081., top, 104., 20.],
                format!("{} credits", carrier.cost),
                13.,
                GOLD,
            );
            let factor = carrier.speed_factor(a.choice.veterancy);
            let movement = if carrier.can_fly() {
                format!("{} km/h", carrier.road)
            } else {
                format!(
                    "{} / {} km/h",
                    compact_number(carrier.road * factor),
                    compact_number(carrier.speed * factor)
                )
            };
            badge(
                l,
                Icon::Health,
                [778., top + 19., 61., 20.],
                format!("{} HP", carrier.hp),
                12.,
                MUTED,
            );
            badge(
                l,
                Icon::Speed,
                [839., top + 19., 144., 20.],
                movement,
                12.,
                if factor > 1. { GREEN } else { MUTED },
            );
            badge(
                l,
                Icon::Capacity,
                [983., top + 19., 98., 20.],
                format!(
                    "{} squad{}",
                    carrier.capacity,
                    if carrier.capacity == 1 { "" } else { "s" }
                ),
                12.,
                MUTED,
            );
            badge(
                l,
                Icon::Weapon,
                [1081., top + 19., 104., 20.],
                match carrier.weapons.len() {
                    0 => "Unarmed".into(),
                    1 => "1 weapon".into(),
                    n => format!("{n} weapons"),
                },
                12.,
                MUTED,
            );
        }
    }
    hover.paint(l);
    for item in &mut l.0[start..] {
        item.rect.min += offset;
        item.rect.max += offset;
    }
}

fn library(l: &mut Layout, a: &Armoury) {
    l.label([16., 85., 132., 28.], "DECKS", 14., IVORY);
    page(
        l,
        164.,
        85.,
        a.deck_page,
        a.decks().len().div_ceil(DECKS),
        Edit::DeckPage,
    );
    l.block([14., 118., 266., 1.], RULE);
    for (n, (id, deck)) in a
        .decks()
        .iter()
        .enumerate()
        .skip(a.deck_page * DECKS)
        .take(DECKS)
        .enumerate()
    {
        let y = 124. + n as f32 * 36.;
        let active = id == a.selected;
        row(l, [12., y, 270., 34.], Edit::Select(id), active);
        l.label(
            [22., y, 67., 34.],
            faction_style(deck.division).0,
            12.,
            tint(deck),
        );
        l.label(
            [91., y, 188., 34.],
            short(deck.name.trim_end_matches(" Starter"), 25),
            13.,
            if active { GOLD } else { IVORY },
        );
    }
    let history = a
        .library
        .results
        .get(&a.decks()[a.selected].id)
        .cloned()
        .unwrap_or_default();
    let local = a.selected >= catalog().starters.len();
    l.block([14., 414., 266., 1.], RULE);
    l.label(
        [16., 419., 192., 31.],
        format!(
            "{} W     {} L     {} D",
            history.wins, history.losses, history.draws
        ),
        13.,
        MUTED,
    );
    if local {
        button(l, [208., 420., 72., 28.], "Delete", Edit::Delete, false);
    }
    l.block([14., 455., 266., 1.], RULE);
    l.label(
        [16., 463., 265., 25.],
        format!(
            "MIRRORED TRIAL     /     {} KM",
            maps::get(0).size as u32 / 1000
        ),
        13.,
        GOLD,
    );
    let vs = &catalog().starters[a.opponent];
    button(
        l,
        [14., 493., 266., 33.],
        format!(
            "vs   {}   ›",
            short(vs.name.trim_end_matches(" Starter"), 24)
        ),
        Edit::Opponent,
        false,
    );
    button(
        l,
        [14., 533., 266., 34.],
        if a.trial.running() {
            "Cancel trial"
        } else {
            "Simulate both sides"
        },
        Edit::Trial,
        false,
    );
    let score = a.trial.status();
    let empty = score.is_empty();
    l.text(
        [10., 570., 274., 42.],
        if empty {
            "Your score appears first.".into()
        } else {
            score
        },
        13.,
        if empty { MUTED } else { GREEN },
        CLEAR,
    );
}

fn army(l: &mut Layout, a: &Armoury, points: u32, hover: &mut inspect::Hover) {
    let deck = &a.draft;
    let title = l.text(
        [309., 84., 325., 30.],
        short(&deck.name, 28),
        17.,
        IVORY,
        CLEAR,
    );
    title.left = true;
    title.action = Some(Action::Armoury(Edit::DeckTitle));
    l.text(
        [637., 85., 105., 28.],
        format!("{points} / {MAX_POINTS} AP"),
        13.,
        GOLD,
        CLEAR,
    );
    l.block([309., 118., 433., 2.], RULE);
    if points > 0 {
        l.block(
            [309., 118., 433. * points as f32 / MAX_POINTS as f32, 2.],
            tint(deck),
        );
    }
    button(
        l,
        [308., 126., 104., 30.],
        format!("Cards   {}", deck.cards.len()),
        Edit::Cards,
        !a.weapons,
    );
    button(
        l,
        [416., 126., 128., 30.],
        "Weapons",
        Edit::Weapons,
        a.weapons,
    );
    if a.weapons {
        weapons::draw(l, a, hover);
        return;
    }
    page(
        l,
        628.,
        127.,
        a.page,
        deck.cards.len().div_ceil(CARDS),
        Edit::Page,
    );
    l.label([344., 160., 210., 24.], "UNIT  /  TRANSPORT", 11., MUTED);
    let columns = [(560., 70.), (631., 49.), (681., 60.)];
    for ((x, w), title) in columns.into_iter().zip(["RANK", "QTY", "COST"]) {
        l.text([x, 160., w, 24.], title, 11., MUTED, CLEAR);
    }
    l.block([308., 184., 434., 1.], RULE);
    let units = &catalog().units;
    for (n, (id, card)) in deck
        .cards
        .iter()
        .enumerate()
        .skip(a.page * CARDS)
        .take(CARDS)
        .enumerate()
    {
        let active = id == a.card;
        let y = 187. + n as f32 * 38.;
        let unit = &units[card.unit];
        row(l, [306., y, 438., 37.], Edit::Card(id), active);
        l.text(
            [306., y, 38., 37.],
            format!("{:02}", id + 1),
            12.,
            if active { GOLD } else { MUTED },
            CLEAR,
        );
        l.label(
            [344., y, 216., 19.],
            short(&unit.name, 26),
            13.,
            if active { GOLD } else { IVORY },
        );
        let transport = card
            .transport
            .map_or(unit.category.as_str(), |t| units[t].name.as_str());
        l.label([344., y + 17., 216., 17.], short(transport, 30), 12., MUTED);
        let values = [
            (RANKS[card.veterancy as usize].to_string(), MUTED),
            (format!("×{}", card.quantity), IVORY),
            (card.cost().to_string(), GOLD),
        ];
        for ((x, w), (value, ink)) in columns.into_iter().zip(values) {
            l.text([x, y, w, 37.], value, 13., ink, CLEAR);
        }
    }
    if deck.cards.is_empty() {
        l.text(
            [306., 340., 438., 65.],
            "Choose your first unit from the roster.",
            17.,
            MUTED,
            CLEAR,
        );
    }
}

fn roster(l: &mut Layout, a: &Armoury, remaining: u32, hover: &mut inspect::Hover) {
    let entries = a.entries();
    let data = &catalog().units;
    l.label([770., 85., 286., 28.], "DIVISION ROSTER", 14., IVORY);
    page(
        l,
        1072.,
        85.,
        a.roster_page,
        entries.len().div_ceil(ROSTER),
        Edit::Roster,
    );
    l.block([770., 118., 416., 1.], RULE);
    for (i, cat) in CATEGORIES.iter().enumerate() {
        button(
            l,
            [770. + 52. * i as f32, 126., 50., 30.],
            *cat,
            Edit::Category(i),
            a.category == i,
        );
    }
    if entries.is_empty() {
        l.text(
            [770., 174., 416., 62.],
            "This division has no cards in this category.",
            15.,
            MUTED,
            CLEAR,
        );
        return;
    }
    for (i, entry) in entries
        .iter()
        .skip(a.roster_page * ROSTER)
        .take(ROSTER)
        .enumerate()
    {
        let id = a
            .division()
            .roster
            .iter()
            .position(|r| r.unit == entry.unit)
            .unwrap();
        let unit = &data[entry.unit];
        let y = 161. + i as f32 * 33.;
        let active = a.choice.unit == entry.unit;
        let copies = a
            .draft
            .cards
            .iter()
            .filter(|card| card.unit == entry.unit)
            .count();
        row(l, [770., y, 416., 32.], Edit::Choice(id), active);
        l.label(
            [782., y, 290., 32.],
            short(&unit.name, 30),
            13.,
            if active { GOLD } else { IVORY },
        );
        l.text(
            [1076., y, 110., 32.],
            format!("{} / {} cards", copies, entry.max_cards),
            13.,
            MUTED,
            CLEAR,
        );
    }
    let selected = a.choice;
    let unit = &data[selected.unit];
    l.block([770., 366., 416., 1.], RULE);
    l.label(
        [770., 373., 300., 28.],
        short(&unit.name, 28),
        16.,
        tint(&a.draft),
    );
    badge(
        l,
        Icon::Cost,
        [1094., 373., 92., 28.],
        format!("{} cr", selected.cost()),
        16.,
        GOLD,
    );
    let sight = match unit.ground_sight() {
        Some(range) => format!("Sight {range} m"),
        None => format!("Air {} m", unit.air_sight.max(unit.sight)),
    };
    let mover = &data[selected.transport.unwrap_or(selected.unit)];
    badge(
        l,
        Icon::Health,
        [770., 400., 65., 23.],
        format!("{} HP", unit.hp),
        13.,
        MUTED,
    );
    badge(
        l,
        Icon::Speed,
        [835., 400., 159., 23.],
        travel_speed(selected),
        13.,
        if mover.speed_factor(selected.veterancy) > 1. {
            GREEN
        } else {
            MUTED
        },
    );
    badge(l, Icon::Sight, [994., 400., 110., 23.], sight, 13., MUTED);
    if unit.forward > 0. {
        badge(
            l,
            Icon::Forward,
            [1104., 400., 82., 23.],
            format!("+{} km", unit.forward / 1000.),
            13.,
            MUTED,
        );
    }
    let opts = &a.entry().transports;
    let note = selected.transport.map_or_else(
        || "Independent unit".into(),
        |id| format!("{}   /   {} cr   {}", data[id].name, data[id].cost, "▾"),
    );
    if !opts.is_empty() {
        button(l, [770., 433., 416., 34.], note, Edit::Transport, false);
    } else {
        l.text([770., 433., 416., 34.], note, 13., MUTED, CLEAR);
    }
    for (i, rank) in RANKS.iter().enumerate() {
        let qty = a.entry().availability[i];
        let bounds = [770. + 140. * i as f32, 475., 136., 33.];
        hover.stat(
            bounds,
            "Veterancy",
            if qty > 0 {
                "Green values show rank bonuses. The number is the available quantity."
            } else {
                "This unit cannot start at this rank."
            },
        );
        if qty > 0 {
            button(
                l,
                bounds,
                format!("{rank} ×{qty}"),
                Edit::Rank(i as u32),
                selected.veterancy == i as u32,
            );
        } else {
            l.disabled(bounds, format!("{rank}  —"));
        }
    }
    let counts = a
        .division()
        .slots
        .get(unit.slot_category())
        .map(Vec::as_slice)
        .unwrap_or_default();
    let existing = a
        .draft
        .cards
        .iter()
        .filter(|c| data[c.unit].slot_category() == unit.slot_category())
        .count();
    // Preserve the Add action so a click can still return full validation details.
    let copies = a
        .draft
        .cards
        .iter()
        .filter(|c| c.unit == selected.unit)
        .count();
    let (next, available) = match counts.get(existing) {
        None => ("Slots full".into(), false),
        Some(_) if copies >= a.entry().max_cards => ("Card limit reached".into(), false),
        Some(&cost) if cost > remaining => (
            format!("+{cost} AP    •    {} AP short", cost - remaining),
            false,
        ),
        Some(cost) => (format!("Next card   +{cost} AP"), true),
    };
    l.label(
        [770., 516., 416., 32.],
        format!(
            "{}     {} / {} slots      •      {next}",
            unit.slot_category(),
            existing,
            counts.len()
        ),
        13.,
        if available { MUTED } else { GOLD },
    );
    l.block([770., 552., 416., 1.], RULE);
    button(l, [770., 566., 132., 36.], "Add card", Edit::Add, available);
    if !a.draft.cards.is_empty() {
        button(
            l,
            [910., 566., 136., 36.],
            format!("Replace {:02}", a.card + 1),
            Edit::Replace,
            false,
        );
        button(l, [1054., 566., 132., 36.], "Remove", Edit::Remove, false);
    }
}
