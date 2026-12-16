use super::*;
use serde_json::json;

#[test]
fn catalogue_is_complete_and_starter_costs_and_saved_decks_are_stable() {
    let c = catalog();
    assert_eq!(
        (c.starters.len(), c.units.len(), c.divisions.len()),
        (8, 99, 8)
    );
    let costs = [480, 810, 580, 410, 710, 420, 555, 350];
    for (i, d) in c.starters.iter().enumerate() {
        assert_eq!(d.points(), Ok([46, 47, 45, 45, 43, 43, 49, 46][i]));
        assert_eq!(d.groups.len(), 3);
        assert_eq!(
            d.groups[0]
                .cards
                .iter()
                .map(|&n| d.cards[n].cost())
                .sum::<u32>(),
            costs[i]
        );
        assert_eq!(&Deck::from_saved(d.to_saved()).unwrap(), d);
        assert_ne!(
            c.divisions[d.division].faction,
            c.divisions[c.starters[d.opponent()].division].faction
        );
    }
}

#[test]
fn validation_rejects_corrupt_cards_groups_and_unapproved_transports() {
    let source = &catalog().starters[0];
    for change in [
        |d: &mut Deck| d.division = usize::MAX,
        |d: &mut Deck| d.cards[0].unit = usize::MAX,
        |d: &mut Deck| d.cards[0].transport = Some(usize::MAX),
        |d: &mut Deck| d.cards[0].transport = None,
        |d: &mut Deck| d.cards[0].veterancy = u32::MAX,
        |d: &mut Deck| d.cards[0].quantity = u32::MAX,
        |d: &mut Deck| d.groups[0].cards.push(0),
        |d: &mut Deck| d.groups[0].cards[0] = usize::MAX,
        |d: &mut Deck| d.name.clear(),
        |d: &mut Deck| d.cards.clear(),
    ] {
        let mut deck = source.clone();
        change(&mut deck);
        assert!(deck.validate().is_err());
    }
}

#[test]
fn matched_legacy_rows_preserve_squad_identity() {
    let mut saved = json!({"id":"night","name":"Night watch","divisionId":"sdf_101st_airborne",
        "units":[{"unitId":"sdf_transport_truck","veterancy":0,"quantity":6},
                 {"unitId":"sdf_stormtrooper","transportId":"sdf_transport_truck","veterancy":1,"quantity":6}],
        "groups":[{"name":"Watch","cards":[1]}],"activationPoints":999});
    let deck = Deck::from_saved(saved.clone()).unwrap();
    assert_eq!(deck.cards.len(), 1);
    assert_eq!(deck.groups[0].cards, [0]);
    assert_eq!(deck.points(), Ok(1));
    saved["units"][0]["quantity"] = json!(7);
    assert!(Deck::from_saved(saved).is_err());
}

#[test]
fn rank_stock_and_category_limits_apply_per_division() {
    let card = json!({"unitId":"sdf_stormtrooper","transportId":"sdf_transport_truck","veterancy":1,"quantity":6});
    let extra = json!({"unitId":"sdf_hwt_heavy_bolter","transportId":"sdf_transport_truck","veterancy":0,"quantity":1});
    let mut cards = vec![card; 4];
    cards.extend(vec![extra.clone(); 3]);
    let save = |units: &Vec<serde_json::Value>| json!({"id":"test","name":"Test","divisionId":"sdf_101st_airborne", "units":units});
    assert_eq!(Deck::from_saved(save(&cards)).unwrap().points(), Ok(9));
    cards.push(extra);
    assert!(Deck::from_saved(save(&cards)).unwrap_err().contains("INF"));
}
