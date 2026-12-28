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
        Edit::Cards
            | Edit::Browse
            | Edit::Weapons
            | Edit::Analysis(_)
            | Edit::Category(_)
            | Edit::Rank(_)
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
    let building = a.pane == Pane::Build;
    let yard = Some(a.muster_area());
    let model = a.preview().map(|_| a.preview_area());
    background(l, 0., 756., if building { yard } else { model });
    background(l, 756., 1200., if building { model } else { yard });
    l.block([0., 20., 1200., 54.], NAVY);
    l.block([16., 37., 3., 20.], GOLD);
    l.label([30., 20., 135., 54.], "ARMOURY", 19., IVORY);
    if building {
        button(l, [169., 30., 109., 34.], "Decks", Edit::Decks, false);
        button(l, [820., 30., 112., 34.], "Inspect", Edit::Inspect, false);
    } else {
        button(
            l,
            [169., 30., 109., 34.],
            if a.inspecting { "Decks" } else { "Inspect" },
            Edit::Inspect,
            false,
        );
        button(l, [820., 30., 112., 34.], "Expand base", Edit::Build, false);
    }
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
    yard_view(l, a, points);
    if building {
        if a.transports_open {
            l.label([770., 74., 416., 32.], "TRANSPORT PREVIEW", 14., IVORY);
        } else {
            roster(l, a, false);
        }
    } else if a.enlarged {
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
    if a.typing.is_none() && !a.transports_open {
        candidate(l, a, MAX_POINTS.saturating_sub(points), &mut hover);
    }
    l.block([0., 620., 1200., 1.], RULE);
    if !a.status.is_empty() {
        l.label([16., 621., 766., 39.], short(&a.status, 91), 13., GOLD);
    } else if a.modified() {
        l.label([16., 621., 766., 39.], "Unsaved draft", 13., GOLD);
    }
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
        l.block([758., 366., 440., 250.], INK);
        l.block([770., 379., 416., 2.], GOLD);
        l.label([780., 389., 386., 42.], "Deck name", 18., IVORY);
        l.label([780., 435., 386., 44.], format!("{buffer}▏"), 14., GOLD);
        button(l, [910., 556., 132., 36.], "Cancel", Edit::Cancel, false);
        button(l, [1054., 556., 132., 36.], "Apply", Edit::Accept, true);
    }
    if a.transports_open {
        let opts = &a.entry().transports;
        l.label([770., 361., 416., 28.], "SELECT TRANSPORT", 14., IVORY);
        button(
            l,
            [1054., 570., 132., 35.],
            "Cancel",
            Edit::Transport,
            false,
        );
        for (i, &id) in opts.iter().enumerate() {
            let carrier = &catalog().units[id];
            let top = 390. + i as f32 * 44.;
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
                    1 => format!("{} weapon", carrier.weapons.len()),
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

// Each half contains at most one transparent opening into the 3D scene.
fn background(l: &mut Layout, left: f32, right: f32, pane: Option<Rect>) {
    let Some(pane) = pane else {
        l.block([left, 20., right - left, 640.], INK);
        return;
    };
    for rect in [
        [left, 20., right - left, pane.min.y - 20.],
        [left, pane.min.y, pane.min.x - left, pane.height()],
        [pane.max.x, pane.min.y, right - pane.max.x, pane.height()],
        [left, pane.max.y, right - left, 660. - pane.max.y],
    ] {
        l.block(rect, INK);
    }
}

fn yard_view(l: &mut Layout, a: &Armoury, points: u32) {
    let area = a.muster_area();
    let deck = &a.draft;
    let wide = a.pane == Pane::Build;
    if wide {
        l.label([17., 77., 82., 44.], "MUSTER", 15., tint(deck));
        l.block([103., 89., 1., 21.], RULE);
        let title = l.text(
            [117., 77., 287., 44.],
            short(&deck.name, 28),
            16.,
            IVORY,
            CLEAR,
        );
        title.left = true;
        title.action = Some(Action::Armoury(Edit::DeckTitle));
        button(
            l,
            [410., 83., 99., 32.],
            format!("Cards   {}", deck.cards.len()),
            Edit::Cards,
            false,
        );
        button(l, [514., 83., 101., 32.], "Weapons", Edit::Weapons, false);
        l.text(
            [620., 79., 119., 40.],
            format!("{points} / {MAX_POINTS} AP"),
            14.,
            GOLD,
            CLEAR,
        );
        l.block([17., 121., 722., 2.], RULE);
        if points > 0 {
            l.block(
                [17., 121., 722. * points as f32 / MAX_POINTS as f32, 2.],
                tint(deck),
            );
        }
        if let Some(card) = deck.cards.get(a.card) {
            let units = &catalog().units;
            let unit = &units[card.unit];
            l.text(
                [17., 573., 40., 38.],
                format!("{:02}", a.card + 1),
                16.,
                GOLD,
                RAISED,
            );
            l.label([69., 570., 376., 23.], short(&unit.name, 38), 15., IVORY);
            let detail = card
                .transport
                .map_or_else(|| crate::field::deployed(unit), |t| units[t].name.clone());
            l.label([69., 593., 376., 21.], short(&detail, 45), 13., MUTED);
            l.text(
                [447., 574., 148., 37.],
                format!("{} ×{}", RANKS[card.veterancy as usize], card.quantity),
                14.,
                GOLD,
                CLEAR,
            );
            button(
                l,
                [601., 575., 138., 35.],
                if a.close_up { "Overview" } else { "Close-up" },
                Edit::Focus,
                false,
            );
        } else {
            l.label(
                [17., 572., 722., 42.],
                "Double-click a unit or drag it here to add the first card.",
                14.,
                MUTED,
            );
        }
    } else {
        l.label([770., 75., 84., 30.], "MUSTER", 14., tint(deck));
        if let Some(card) = deck.cards.get(a.card) {
            let name = short(&catalog().units[card.unit].name, 23);
            l.label(
                [854., 75., 225., 30.],
                format!("{:02}   {name}", a.card + 1),
                12.,
                IVORY,
            );
            l.text(
                [1079., 75., 107., 30.],
                format!("{} ×{}", RANKS[card.veterancy as usize], card.quantity),
                12.,
                GOLD,
                CLEAR,
            );
        }
    }
    if a.close_up {
        return;
    }
    for (index, group) in a.muster.formations().iter().enumerate() {
        let bay = group.rect(area);
        let [x, y] = bay.min.to_array();
        let [w, h] = bay.size().to_array();
        l.text([x, y, w, h], "", 1., IVORY, CLEAR).action =
            Some(Action::Armoury(Edit::Formation(index)));
        if a.card == index {
            let length = if wide { 13. } else { 8. };
            for dx in [0., w - length] {
                for dy in [0., h - 2.] {
                    l.block([x + dx, y + dy, length, 2.], GOLD);
                }
            }
            for dx in [0., w - 2.] {
                for dy in [0., h - length] {
                    l.block([x + dx, y + dy, 2., length], GOLD);
                }
            }
            if wide {
                l.text(
                    [x - 3., y - 6., 23., 17.],
                    format!("{:02}", index + 1),
                    11.,
                    INK,
                    GOLD,
                );
            }
        }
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
        [308., 126., 87., 30.],
        format!("Cards  {}", deck.cards.len()),
        Edit::Cards,
        a.pane == Pane::Cards,
    );
    button(
        l,
        [396., 126., 68., 30.],
        "Roster",
        Edit::Browse,
        a.pane == Pane::Browse,
    );
    button(
        l,
        [465., 126., 84., 30.],
        "Weapons",
        Edit::Weapons,
        a.pane == Pane::Weapons,
    );
    if a.pane == Pane::Weapons {
        weapons::draw(l, a, hover);
        return;
    }
    if a.pane == Pane::Browse {
        roster(l, a, true);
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
            "No cards in this deck",
            17.,
            MUTED,
            CLEAR,
        );
    }
}

fn roster(l: &mut Layout, a: &Armoury, detailed: bool) {
    let x = if detailed { 316. } else { 770. };
    let y = if detailed { 166. } else { 85. };
    let step = if detailed { 62. } else { 33. };
    let entries = a.entries();
    let data = &catalog().units;
    l.label([x, y, 286., 28.], "DIVISION ROSTER", 14., IVORY);
    page(
        l,
        x + 302.,
        y,
        a.roster_page,
        entries.len().div_ceil(ROSTER),
        Edit::Roster,
    );
    l.block([x, y + 33., 416., 1.], RULE);
    for (i, cat) in CATEGORIES.iter().enumerate() {
        button(
            l,
            [x + 52. * i as f32, y + 41., 50., 30.],
            *cat,
            Edit::Category(i),
            a.category == i,
        );
    }
    if entries.is_empty() {
        l.text(
            [x, y + 89., 416., 62.],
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
        let top = y + 76. + i as f32 * step;
        let active = a.choice.unit == entry.unit;
        let copies = a
            .draft
            .cards
            .iter()
            .filter(|card| card.unit == entry.unit)
            .count();
        row(l, [x, top, 416., step - 1.], Edit::Choice(id), active);
        l.label(
            [x + 12., top, 290., 32.],
            short(&unit.name, 30),
            13.,
            if active { GOLD } else { IVORY },
        );
        l.text(
            [x + 306., top, 110., 32.],
            format!("{} / {} cards", copies, entry.max_cards),
            13.,
            MUTED,
            CLEAR,
        );
        if detailed {
            let rank = entry
                .availability
                .iter()
                .position(|&stock| stock > 0)
                .unwrap_or(0);
            let info = format!(
                "{} cr base   ·   {} HP   ·   {}   ·   {} ×{}",
                unit.cost,
                unit.hp,
                crate::field::deployed(unit),
                RANKS[rank],
                entry.availability[rank]
            );
            l.label([x + 12., top + 30., 395., 22.], info, 12., MUTED);
        }
    }
}

fn candidate(l: &mut Layout, a: &Armoury, remaining: u32, hover: &mut inspect::Hover) {
    let data = &catalog().units;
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
