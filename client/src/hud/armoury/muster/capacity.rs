//! Stress decks for tests and in-game Armoury captures.
use isle_rules::catalog::{Card, Deck, MAX_POINTS, catalog};

pub(crate) fn maximum(division: usize, helicopters_first: bool) -> Deck {
    let data = catalog();
    let roster = &data.divisions[division];
    let mut choices = Vec::new();
    // Each category charges for successive slots, independent of rank,
    // stock, unit price and transport. Give its first slots to aircraft.
    for (category, costs) in &roster.slots {
        assert!(costs.is_sorted() && costs.iter().all(|&cost| cost > 0));
        let mut copies = Vec::new();
        for entry in &roster.roster {
            let unit = &data.units[entry.unit];
            if unit.capacity > 0 || unit.slot_category() != category {
                continue;
            }
            let (rank, &quantity) = entry
                .availability
                .iter()
                .enumerate()
                .find(|&(_, &stock)| stock > 0)
                .unwrap();
            let transport = entry
                .transports
                .iter()
                .copied()
                .max_by_key(|&id| data.units[id].helicopter);
            let card = Card {
                unit: entry.unit,
                transport,
                quantity,
                veterancy: rank as u32,
            };
            let helicopter = data.units[transport.unwrap_or(entry.unit)].helicopter;
            copies.extend(std::iter::repeat_n((helicopter, card), entry.max_cards));
        }
        copies.sort_by_key(|&(helicopter, _)| !helicopter);
        choices.extend(costs.iter().copied().zip(copies));
    }
    // Nondecreasing costs guarantee that the cheapest slots form valid
    // prefixes in each category. A helicopter-first pass gives the largest
    // possible airlift, then spends any remaining AP on other cards.
    choices.sort_by_key(|&(cost, (heli, _))| (helicopters_first && !heli, cost, !heli));
    let mut deck = Deck {
        id: format!("muster_{}", roster.id),
        name: if helicopters_first {
            "Air assault"
        } else {
            "Full mobilisation"
        }
        .into(),
        division,
        ..Deck::default()
    };
    let mut remaining = MAX_POINTS;
    for (cost, (_, card)) in choices {
        if cost <= remaining {
            deck.cards.push(card);
            remaining -= cost;
        }
    }
    deck.validate().expect("legal Muster stress deck");
    deck
}
