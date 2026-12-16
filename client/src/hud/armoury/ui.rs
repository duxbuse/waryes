use super::*;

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
    let (ink, fill) = if active { (INK, GOLD) } else { (IVORY, RAISED) };
    l.text(rect, label, 14., ink, fill).action = Some(Action::Armoury(edit));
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
    l.block([0., 0., 1248., 62.], INK);
    l.block([17., 16., 5., 30.], GOLD);
    l.label([36., 0., 140., 62.], "ARMOURY", 24., IVORY);
    button(
        l,
        [178., 12., 120., 38.],
        if a.inspecting { "Decks" } else { "Inspect" },
        Edit::Inspect,
        a.inspecting,
    );
    for (i, (name, edit)) in [
        ("New deck", Edit::New),
        ("Clone", Edit::Clone),
        ("Rename", Edit::Rename),
        ("Copy code", Edit::Share),
        ("Import", Edit::Import),
        ("Save deck", Edit::Save),
    ]
    .into_iter()
    .enumerate()
    {
        button(
            l,
            [306. + i as f32 * 134., 12., 126., 38.],
            name,
            edit,
            edit == Edit::Save,
        );
    }
    l.button([1110., 12., 124., 38.], "Back", Action::Back, false);
    l.block([0., 74., 294., 546.], INK);
    l.block([306., 74., 480., 546.], INK);
    l.block([798., 74., 450., 546.], INK);
    if a.inspecting {
        inspect::draw(l, a);
    } else {
        library(l, a);
    }
    army(l, a);
    if a.groups {
        groups(l, a);
    } else {
        roster(l, a);
    }
    l.block([0., 632., 1248., 54.], INK);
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
    l.label([18., 632., 850., 54.], short(message, 91), 15., colour);
    l.text(
        [884., 632., 345., 54.],
        short(&a.division().name, 38),
        14.,
        tint(&a.draft),
        CLEAR,
    );
    if let Some((target, buffer)) = &a.typing {
        for item in &mut l.0[start..] {
            item.action = None;
        }
        l.block([326., 230., 596., 218.], INK);
        l.block([346., 245., 556., 3.], GOLD);
        l.label(
            [349., 255., 500., 42.],
            if *target == Edit::Rename {
                "Deck name"
            } else {
                "Group name"
            },
            21.,
            IVORY,
        );
        l.text(
            [346., 301., 556., 46.],
            format!("{buffer}▏"),
            18.,
            GOLD,
            RAISED,
        );
        l.label(
            [349., 349., 480., 32.],
            "Ctrl+A clears the name. Enter applies it.",
            14.,
            MUTED,
        );
        button(l, [346., 389., 160., 40.], "Cancel", Edit::Cancel, false);
        button(l, [516., 389., 386., 40.], "Apply", Edit::Accept, true);
    }
    let offset = (g.size - vec2(1248., 688.)) * 0.5;
    for item in &mut l.0[start..] {
        item.rect.min += offset;
        item.rect.max += offset;
    }
}

fn library(l: &mut Layout, a: &Armoury) {
    l.label([16., 85., 132., 28.], "DECKS", 16., IVORY);
    page(
        l,
        164.,
        85.,
        a.deck_page,
        a.decks().len().div_ceil(DECKS),
        Edit::DeckPage,
    );
    for (row, (id, deck)) in a
        .decks()
        .iter()
        .enumerate()
        .skip(a.deck_page * DECKS)
        .take(DECKS)
        .enumerate()
    {
        let y = 124. + row as f32 * 36.;
        let active = id == a.selected;
        let colour = tint(deck);
        l.text(
            [12., y, 270., 32.],
            "",
            1.,
            IVORY,
            if active { RAISED } else { NAVY },
        )
        .action = Some(Action::Armoury(Edit::Select(id)));
        l.block([12., y, 4., 32.], colour);
        l.label(
            [25., y, 250., 32.],
            short(&deck.name, 29),
            14.,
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
    l.label(
        [16., 414., 192., 31.],
        format!(
            "{} W     {} L     {} D",
            history.wins, history.losses, history.draws
        ),
        14.,
        MUTED,
    );
    if local {
        button(l, [208., 416., 72., 27.], "Delete", Edit::Delete, false);
    }
    l.block([15., 455., 264., 1.], RAISED);
    l.label(
        [16., 463., 265., 25.],
        "MIRRORED TRIAL     /     100 KM",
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
    l.text(
        [10., 570., 274., 42.],
        if score.is_empty() {
            "Your score appears first.".into()
        } else {
            score
        },
        13.,
        GREEN,
        CLEAR,
    );
}

fn army(l: &mut Layout, a: &Armoury) {
    let deck = &a.draft;
    l.label([321., 84., 318., 30.], short(&deck.name, 28), 19., IVORY);
    let points = deck.points().unwrap_or_default();
    l.text(
        [663., 85., 107., 28.],
        format!("{points} / 50 AP"),
        14.,
        GOLD,
        NAVY,
    );
    l.block([322., 120., 448., 4.], RAISED);
    if points > 0 {
        l.block([322., 120., 448. * points as f32 / 50., 4.], tint(deck));
    }
    button(
        l,
        [322., 133., 121., 30.],
        format!("Cards   {}", deck.cards.len()),
        Edit::Tab(false),
        !a.groups,
    );
    button(
        l,
        [452., 133., 155., 30.],
        format!("Groups   {} / 4", deck.groups.len()),
        Edit::Tab(true),
        a.groups,
    );
    page(
        l,
        656.,
        134.,
        a.page,
        deck.cards.len().div_ceil(CARDS),
        Edit::Page,
    );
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
        let y = 174. + n as f32 * 39.;
        let unit = &units[card.unit];
        l.text(
            [319., y, 454., 36.],
            "",
            1.,
            IVORY,
            if active { RAISED } else { NAVY },
        )
        .action = Some(Action::Armoury(Edit::Card(id)));
        l.text(
            [319., y, 40., 36.],
            if a.groups && active {
                "✓".into()
            } else {
                format!("{:02}", id + 1)
            },
            14.,
            if active { GOLD } else { MUTED },
            CLEAR,
        );
        l.label(
            [359., y, 224., 19.],
            short(&unit.name, 26),
            14.,
            if active { GOLD } else { IVORY },
        );
        let transport = card
            .transport
            .map_or(unit.category.as_str(), |t| units[t].name.as_str());
        l.label([359., y + 17., 224., 16.], short(transport, 30), 12., MUTED);
        l.text(
            [580., y, 79., 36.],
            RANKS[card.veterancy as usize],
            13.,
            MUTED,
            CLEAR,
        );
        l.text(
            [657., y, 48., 36.],
            format!("×{}", card.quantity),
            14.,
            IVORY,
            CLEAR,
        );
        l.text(
            [706., y, 58., 36.],
            card.cost().to_string(),
            15.,
            GOLD,
            CLEAR,
        );
    }
    if deck.cards.is_empty() {
        l.text(
            [325., 340., 440., 65.],
            "Choose your first unit from the roster.",
            17.,
            MUTED,
            CLEAR,
        );
    }
}

fn roster(l: &mut Layout, a: &Armoury) {
    let entries = a.entries();
    let data = &catalog().units;
    l.label([814., 85., 286., 29.], "DIVISION ROSTER", 16., IVORY);
    page(
        l,
        1117.,
        85.,
        a.roster_page,
        entries.len().div_ceil(ROSTER),
        Edit::Roster,
    );
    for (i, cat) in CATEGORIES.iter().enumerate() {
        button(
            l,
            [813. + 53. * i as f32, 121., 48., 30.],
            *cat,
            Edit::Category(i),
            a.category == i,
        );
    }
    if entries.is_empty() {
        l.text(
            [815., 174., 412., 62.],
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
        let y = 160. + i as f32 * 33.;
        let active = a.choice.unit == entry.unit;
        let copies = a
            .draft
            .cards
            .iter()
            .filter(|card| card.unit == entry.unit)
            .count();
        l.text(
            [813., y, 419., 30.],
            "",
            1.,
            IVORY,
            if active { RAISED } else { NAVY },
        )
        .action = Some(Action::Armoury(Edit::Choice(id)));
        l.label(
            [824., y, 292., 30.],
            short(&unit.name, 30),
            14.,
            if active { GOLD } else { IVORY },
        );
        l.text(
            [1117., y, 110., 30.],
            format!("{} / {} cards", copies, entry.max_cards),
            13.,
            MUTED,
            CLEAR,
        );
    }
    let selected = a.choice;
    let unit = &data[selected.unit];
    l.block([814., 366., 418., 1.], RAISED);
    l.label(
        [815., 373., 300., 28.],
        short(&unit.name, 28),
        16.,
        tint(&a.draft),
    );
    l.text(
        [1128., 373., 105., 28.],
        format!("{} cr", selected.cost()),
        17.,
        GOLD,
        CLEAR,
    );
    l.label(
        [815., 400., 416., 23.],
        format!(
            "{} HP   •   Speed {}   •   Sight {} m   •   +{} km",
            unit.hp,
            unit.speed,
            unit.sight,
            unit.forward / 1000.
        ),
        14.,
        MUTED,
    );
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
        button(l, [814., 433., 417., 34.], note, Edit::Transport, false);
    } else {
        l.text([814., 433., 417., 34.], note, 14., MUTED, NAVY);
    }
    for (i, rank) in RANKS.iter().enumerate() {
        let qty = a.entry().availability[i];
        let bounds = [814. + 141. * i as f32, 475., 134., 33.];
        if qty > 0 {
            button(
                l,
                bounds,
                format!("{rank} ×{qty}"),
                Edit::Rank(i as u32),
                selected.veterancy == i as u32,
            );
        } else {
            l.text(bounds, *rank, 14., MUTED, NAVY);
        }
    }
    let counts = a
        .division()
        .slots
        .get(&unit.category)
        .map(Vec::as_slice)
        .unwrap_or_default();
    let existing = a
        .draft
        .cards
        .iter()
        .filter(|c| data[c.unit].category == unit.category)
        .count();
    let next = counts
        .get(existing)
        .map_or("Full".into(), |cost| format!("Next card   +{cost} AP"));
    l.label(
        [814., 516., 414., 32.],
        format!(
            "{}     {} / {} slots      •      {next}",
            unit.category,
            existing,
            counts.len()
        ),
        14.,
        MUTED,
    );
    button(l, [814., 560., 130., 42.], "Add card", Edit::Add, true);
    if !a.draft.cards.is_empty() {
        button(
            l,
            [952., 560., 143., 42.],
            format!("Replace {:02}", a.card + 1),
            Edit::Replace,
            false,
        );
        button(l, [1103., 560., 128., 42.], "Remove", Edit::Remove, false);
    }
}

fn groups(l: &mut Layout, a: &Armoury) {
    l.label([813., 85., 260., 30.], "DEPLOYMENT GROUPS", 16., IVORY);
    button(l, [1110., 85., 121., 30.], "+ Group", Edit::NewGroup, false);
    for (i, group) in a.draft.groups.iter().enumerate() {
        let price = group
            .cards
            .iter()
            .map(|&id| a.draft.cards[id].cost())
            .sum::<u32>();
        let y = 128. + 40. * i as f32;
        l.text(
            [813., y, 419., 36.],
            "",
            1.,
            IVORY,
            if i == a.group { RAISED } else { NAVY },
        )
        .action = Some(Action::Armoury(Edit::Group(i)));
        l.label(
            [826., y, 260., 36.],
            short(&group.name, 27),
            15.,
            if i == a.group { GOLD } else { IVORY },
        );
        l.text(
            [1075., y, 150., 36.],
            format!("{} / 8    •    {price} cr", group.cards.len()),
            14.,
            if price <= 200 { GREEN } else { MUTED },
            CLEAR,
        );
    }
    if let Some(group) = a.draft.groups.get(a.group) {
        l.label(
            [813., 297., 422., 26.],
            "Click a card to add or remove it from this group.",
            14.,
            MUTED,
        );
        for (i, &id) in group.cards.iter().enumerate() {
            let card = a.draft.cards[id];
            let y = 329. + i as f32 * 27.;
            l.label(
                [818., y, 299., 26.],
                format!("{:02}    {}", id + 1, catalog().units[card.unit].name),
                14.,
                IVORY,
            );
            l.text(
                [1141., y, 80., 26.],
                format!("{} cr", card.cost()),
                14.,
                GOLD,
                CLEAR,
            );
        }
        button(
            l,
            [813., 560., 204., 42.],
            "Rename group",
            Edit::NameGroup,
            false,
        );
        button(
            l,
            [1026., 560., 205., 42.],
            "Remove group",
            Edit::RemoveGroup,
            false,
        );
    } else {
        l.text(
            [813., 273., 420., 120.],
            "Select + Group to start with the highlighted card.",
            16.,
            MUTED,
            CLEAR,
        );
    }
}
