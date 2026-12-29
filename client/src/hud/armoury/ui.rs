use super::*;
use icons::Icon;
use isle_rules::catalog::MAX_POINTS;
use muster::{Mark, SLOT_COLORS, SLOT_NAMES};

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
    let ink = match edit {
        Edit::Category(index) => SLOT_COLORS[muster::category(CATEGORIES[index])],
        _ => ink,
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
    yard_view(l, a, points, g.settings.reduced_flashes);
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
    slot_key(l, &a.muster, MAX_POINTS - points);
    if !a.status.is_empty() {
        l.label([16., 640., 766., 20.], short(&a.status, 91), 13., GOLD);
    } else if let Some(index) = a.muster.vacancy {
        let category = a.muster.bays()[index].category;
        let hint = if a
            .muster
            .bays()
            .iter()
            .any(|b| b.category == category && b.mark == Mark::Open)
        {
            "Choose a unit and click Add card, or double-click its row"
        } else {
            "Browse the roster now and free up AP before adding a card"
        };
        l.label(
            [16., 640., 766., 20.],
            format!("{} bay selected    ·    {hint}", SLOT_NAMES[category]),
            13.,
            GOLD,
        );
    } else if a.modified() {
        l.label([16., 640., 766., 20.], "Unsaved draft", 13., GOLD);
    } else {
        l.label(
            [16., 640., 766., 20.],
            "Scroll over Muster to zoom    ·    Shift-click a roster unit to keep the current card selected",
            13.,
            MUTED,
        );
    }
    l.text(
        [770., 640., 416., 20.],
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
            let speed_bounds = [839., top + 19., 144., 20.];
            hover.speed(speed_bounds, carrier, a.choice.veterancy);
            badge(
                l,
                Icon::Speed,
                speed_bounds,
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

fn slot_key(l: &mut Layout, yard: &muster::Muster, remaining: u32) {
    let mut empty = [0; SLOT_NAMES.len()];
    for bay in yard.bays() {
        if bay.mark != Mark::Parked {
            empty[bay.category] += 1;
        }
    }
    l.label([16., 621., 107., 20.], "EMPTY SLOTS", 12., IVORY);
    for (i, name) in CATEGORIES.into_iter().enumerate() {
        let category = muster::category(name);
        let color = SLOT_COLORS[category];
        let x = 123. + i as f32 * 69.;
        l.block([x, 626., 4., 10.], color);
        l.label(
            [x + 9., 621., 60., 20.],
            format!("{name}  {}", empty[category]),
            12.,
            color,
        );
    }
    let hint = if yard.bays().iter().any(|bay| bay.mark == Mark::Open) {
        format!("+  Within budget    ·    {remaining} AP shared across categories")
    } else {
        format!("{remaining} AP left    ·    Remove a card to free up AP")
    };
    l.text([770., 621., 416., 20.], hint, 12., IVORY, CLEAR);
}

fn yard_view(l: &mut Layout, a: &Armoury, points: u32, skip_motion: bool) {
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
                [17., 573., 40., 21.],
                format!("{:02}", a.card + 1),
                16.,
                GOLD,
                RAISED,
            );
            let name = unit.slot_category();
            l.text(
                [17., 594., 40., 17.],
                name,
                12.,
                SLOT_COLORS[muster::category(name)],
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
        } else {
            l.label(
                [17., 572., 580., 42.],
                "Double-click a unit or drag it here to add the first card.",
                14.,
                MUTED,
            );
        }
        let rect = [601., 575., 138., 35.];
        if a.close_up || a.muster.view.zoomed() {
            button(l, rect, "Overview", Edit::Build, false);
        } else if !deck.cards.is_empty() {
            button(l, rect, "Close-up", Edit::Focus, false);
        }
    } else {
        l.label([770., 75., 78., 30.], "MUSTER", 14., tint(deck));
        if let Some(card) = deck.cards.get(a.card) {
            let unit = &catalog().units[card.unit];
            let name = short(&unit.name, 21);
            let slot = unit.slot_category();
            l.label(
                [848., 75., 36., 30.],
                slot,
                12.,
                SLOT_COLORS[muster::category(slot)],
            );
            l.label(
                [884., 75., 195., 30.],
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
    let yard = a.muster.view.projected_yard(area);
    // Labels sit on the concrete. The unit pick targets are raised to
    // cover vehicle bodies, which would put text above the slab centre.
    let scale = yard.width() / muster::WIDTH;
    for (index, bay) in a.muster.bays().iter().enumerate() {
        if bay.mark == Mark::Parked
            || !skip_motion
                && a.muster
                    .departures()
                    .iter()
                    .any(|d| d.bay.center == bay.center)
        {
            continue;
        }
        let center = yard.center() + bay.center * vec2(1., muster::ELEVATION.sin()) * scale;
        let mut target = Rect::from_center_size(
            center,
            bay.size * vec2(1., muster::ELEVATION.sin()) * (0.96 * scale),
        );
        // A vehicle in the next row can project over the near edge of
        // this slab. Its original pick rectangle takes priority.
        for group in a.muster.formations() {
            let occupied = group.rect(yard);
            if !target.intersect(occupied).is_empty() {
                target.max.y = occupied.min.y;
            }
        }
        let target = target.intersect(area);
        if target.is_empty() {
            continue;
        }
        let [x, y] = target.min.to_array();
        let [w, h] = target.size().to_array();
        let hit = l.text([x, y, w, h], "", 1., IVORY, CLEAR);
        hit.action = Some(Action::Armoury(Edit::Vacancy(index)));
        let selected = a.muster.vacancy == Some(index);
        if selected {
            hit.edge = GOLD;
        }
        let size = (bay.size.x * scale * 0.22).clamp(9., 20.);
        let bounds = Rect::from_center_size(center, vec2(3.8, 1.4) * size);
        if area.contains(bounds.min) && area.contains(bounds.max) {
            let name = SLOT_NAMES[bay.category];
            let label = if bay.mark == Mark::Open {
                format!("+ {name}")
            } else {
                name.into()
            };
            l.text(
                [bounds.min.x, bounds.min.y, bounds.width(), bounds.height()],
                label,
                size,
                if selected {
                    INK
                } else {
                    SLOT_COLORS[bay.category]
                },
                if selected { GOLD } else { CLEAR },
            );
        }
    }
    for (index, group) in a.muster.formations().iter().enumerate() {
        let bay = group.rect(yard).intersect(area);
        if bay.is_empty() {
            continue;
        }
        let [x, y] = bay.min.to_array();
        let [w, h] = bay.size().to_array();
        l.text([x, y, w, h], "", 1., IVORY, CLEAR).action =
            Some(Action::Armoury(Edit::Formation(index)));
        if a.card == index && w.min(h) >= 8. {
            let length = (w.min(h) * 0.5).min(if wide { 13. } else { 8. });
            // Back the gold with dark corners so it stays distinct on
            // light concrete, including the yellow logistics bays.
            for (inset, color) in [(0., INK), (1., GOLD)] {
                let stroke = 4. - 2. * inset;
                let arm = length - 2. * inset;
                for dx in [inset, w - length + inset] {
                    for dy in [inset, h - 4. + inset] {
                        l.block([x + dx, y + dy, arm, stroke], color);
                    }
                }
                for dx in [inset, w - 4. + inset] {
                    for dy in [inset, h - length + inset] {
                        l.block([x + dx, y + dy, stroke, arm], color);
                    }
                }
            }
            if wide && w >= 23. && h >= 17. {
                l.text(
                    [(x - 3.).max(area.min.x), (y - 6.).max(area.min.y), 23., 17.],
                    format!("{:02}", index + 1),
                    11.,
                    INK,
                    GOLD,
                )
                .edge = INK;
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
    let tab = 416. / CATEGORIES.len() as f32;
    for (i, cat) in CATEGORIES.iter().enumerate() {
        button(
            l,
            [x + tab * i as f32, y + 41., tab - 2., 30.],
            *cat,
            Edit::Category(i),
            a.category == *cat,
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
        l.block(
            [x + 5., top + 10., 3., 12.],
            SLOT_COLORS[muster::category(unit.slot_category())],
        );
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
    let speed_bounds = [835., 400., 159., 23.];
    hover.speed(speed_bounds, mover, selected.veterancy);
    badge(
        l,
        Icon::Speed,
        speed_bounds,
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
        let hint = if qty == 0 {
            "This unit cannot start at this rank.".into()
        } else if let Some(bonus) = drive_bonus(mover, i as u32) {
            let carrier = if selected.transport.is_some() {
                "Carrier · "
            } else {
                ""
            };
            format!("Green values show rank bonuses. × shows quantity.\n{carrier}{bonus}")
        } else {
            "Green values show rank bonuses. The number is the available quantity.".into()
        };
        hover.stat(bounds, "Veterancy", hint);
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
    let counts = a.muster.costs(unit.slot_category());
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
