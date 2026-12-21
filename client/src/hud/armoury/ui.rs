use super::*;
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
        Edit::Tab(_) | Edit::Analysis(_) | Edit::Category(_) | Edit::Rank(_)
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

fn tint(deck: &Deck) -> u32 {
    TEAM[usize::from(catalog().divisions[deck.division].faction != "sdf")]
}

pub(super) fn draw(l: &mut Layout, g: &Game) {
    let a = &g.armoury;
    let start = l.0.len();
    // Keep the comparison pane's coordinates and centre the entire window.
    let window = Rect::new(0., 20., 1200., 660.);
    l.block([0., 20., 1200., 640.], INK);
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
    for x in [294., 756.] {
        l.block([x, 74., 1., 546.], RULE);
    }
    if a.inspecting {
        inspect::draw(l, a);
    } else {
        library(l, a);
    }
    let points = a.draft.points().unwrap_or_default();
    army(l, a, points);
    if a.groups {
        groups(l, a);
    } else {
        roster(l, a, MAX_POINTS.saturating_sub(points));
    }
    l.block([0., 620., 1200., 1.], RULE);
    let (message, colour) = if !a.status.is_empty() {
        (a.status.as_str(), GOLD)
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
    l.label([16., 621., 820., 39.], short(message, 91), 13., colour);
    l.text(
        [850., 621., 334., 39.],
        short(&a.division().name, 38),
        13.,
        tint(&a.draft),
        CLEAR,
    );
    if let Some((target, buffer)) = &a.typing {
        for item in &mut l.0[start..] {
            item.action = None;
            item.disabled = false;
        }
        l.block([302., 231., 596., 218.], INK);
        l.block([302., 231., 596., 2.], GOLD);
        l.label(
            [322., 247., 500., 42.],
            if *target == Edit::Rename {
                "Deck name"
            } else {
                "Group name"
            },
            18.,
            IVORY,
        );
        l.text(
            [322., 297., 556., 44.],
            format!("{buffer}▏"),
            15.,
            GOLD,
            RAISED,
        );
        l.label(
            [322., 349., 480., 32.],
            "Ctrl+A clears the name. Enter applies it.",
            13.,
            MUTED,
        );
        button(l, [620., 393., 118., 36.], "Cancel", Edit::Cancel, false);
        button(l, [746., 393., 132., 36.], "Apply", Edit::Accept, true);
    }
    let offset = (g.size * 0.5 - window.center()).round();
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
        l.block([22., y + 14., 6., 6.], tint(deck));
        l.label(
            [38., y, 239., 34.],
            short(&deck.name, 29),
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

fn army(l: &mut Layout, a: &Armoury, points: u32) {
    let deck = &a.draft;
    l.label([309., 84., 325., 30.], short(&deck.name, 28), 17., IVORY);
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
        Edit::Tab(false),
        !a.groups,
    );
    button(
        l,
        [416., 126., 128., 30.],
        format!("Groups   {} / 4", deck.groups.len()),
        Edit::Tab(true),
        a.groups,
    );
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
    let in_group = |i| {
        deck.groups
            .get(a.group)
            .is_some_and(|group| group.cards.contains(&i))
    };
    let units = &catalog().units;
    for (n, (id, card)) in deck
        .cards
        .iter()
        .enumerate()
        .skip(a.page * CARDS)
        .take(CARDS)
        .enumerate()
    {
        let active = if a.groups { in_group(id) } else { id == a.card };
        let y = 187. + n as f32 * 38.;
        let unit = &units[card.unit];
        row(l, [306., y, 438., 37.], Edit::Card(id), active);
        l.text(
            [306., y, 38., 37.],
            if a.groups && active {
                "✓".into()
            } else {
                format!("{:02}", id + 1)
            },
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

fn roster(l: &mut Layout, a: &Armoury, remaining: u32) {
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
    l.text(
        [1081., 373., 105., 28.],
        format!("{} cr", selected.cost()),
        16.,
        GOLD,
        CLEAR,
    );
    let sight = match unit.ground_sight() {
        Some(range) => format!("Sight {range} m"),
        None => format!("Air {} m", unit.air_sight.max(unit.sight)),
    };
    let mut stats = format!(
        "{} HP    •    {}    •    {sight}",
        unit.hp,
        travel_speed(selected)
    );
    if unit.forward > 0. {
        stats.push_str(&format!("    •    +{} km", unit.forward / 1000.));
    }
    l.label([770., 400., 416., 23.], stats, 13., MUTED);
    let opts = &a.entry().transports;
    let note = selected.transport.map_or_else(
        || "Independent unit".into(),
        |id| {
            format!(
                "{}   /   {} cr   {}",
                data[id].name,
                data[id].cost,
                if opts.len() > 1 { "›" } else { "" }
            )
        },
    );
    if opts.len() > 1 {
        button(l, [770., 433., 416., 34.], note, Edit::Transport, false);
    } else {
        l.text([770., 433., 416., 34.], note, 13., MUTED, CLEAR);
    }
    for (i, rank) in RANKS.iter().enumerate() {
        let qty = a.entry().availability[i];
        let bounds = [770. + 140. * i as f32, 475., 136., 33.];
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

fn groups(l: &mut Layout, a: &Armoury) {
    l.label([770., 85., 260., 28.], "DEPLOYMENT GROUPS", 14., IVORY);
    button(l, [1065., 84., 121., 30.], "+ Group", Edit::NewGroup, false);
    l.block([770., 118., 416., 1.], RULE);
    for (i, group) in a.draft.groups.iter().enumerate() {
        let price = group
            .cards
            .iter()
            .map(|&id| a.draft.cards[id].cost())
            .sum::<u32>();
        let y = 128. + 40. * i as f32;
        row(l, [770., y, 416., 36.], Edit::Group(i), i == a.group);
        l.label(
            [782., y, 250., 36.],
            short(&group.name, 27),
            14.,
            if i == a.group { GOLD } else { IVORY },
        );
        l.text(
            [1036., y, 150., 36.],
            format!("{} / 8    •    {price} cr", group.cards.len()),
            13.,
            if price <= 200 { GREEN } else { MUTED },
            CLEAR,
        );
    }
    if let Some(group) = a.draft.groups.get(a.group) {
        l.block([770., 290., 416., 1.], RULE);
        l.label(
            [770., 297., 416., 26.],
            "Click a card to add or remove it from this group.",
            13.,
            MUTED,
        );
        for (i, &id) in group.cards.iter().enumerate() {
            let card = a.draft.cards[id];
            let y = 329. + i as f32 * 27.;
            l.label(
                [782., y, 312., 26.],
                format!("{:02}    {}", id + 1, catalog().units[card.unit].name),
                14.,
                IVORY,
            );
            l.text(
                [1106., y, 80., 26.],
                format!("{} cr", card.cost()),
                14.,
                GOLD,
                CLEAR,
            );
        }
        l.block([770., 552., 416., 1.], RULE);
        button(
            l,
            [770., 566., 204., 36.],
            "Rename group",
            Edit::NameGroup,
            false,
        );
        button(
            l,
            [982., 566., 204., 36.],
            "Remove group",
            Edit::RemoveGroup,
            false,
        );
    } else {
        l.text(
            [770., 273., 416., 120.],
            "Select + Group to start with the highlighted card.",
            16.,
            MUTED,
            CLEAR,
        );
    }
}
