use super::*;

fn empty() -> Armoury {
    Armoury::with_library(Library::load(None))
}

#[test]
fn aircraft_show_cruise_speed_even_in_mixed_comparisons() {
    let units = &catalog().units;
    let id = |name: &str| units.iter().position(|u| u.id == name).unwrap();
    let plane = id("vanguard_talon_interceptor");
    let helicopter = id("sdf_command_lift");
    let truck = id("sdf_transport_truck");
    let mut editor = empty();
    for (selected, pinned, label) in [
        (plane, None, "Cruise km/h"),
        (helicopter, Some(plane), "Cruise km/h"),
        (truck, Some(helicopter), "Speed km/h"),
        (plane, Some(truck), "Speed km/h"),
    ] {
        editor.choice.unit = selected;
        editor.pinned = pinned;
        let mut layout = Layout::default();
        inspect::draw(&mut layout, &editor);
        let cells = layout
            .0
            .iter()
            .map(|i| i.content.as_str())
            .collect::<Vec<_>>();
        let mut expected = vec![label.to_string()];
        for kind in pinned.into_iter().chain([selected]) {
            expected.push(if kind == truck {
                "120 / 50".to_string()
            } else {
                units[kind].road.to_string()
            });
        }
        assert!(
            cells.windows(expected.len()).any(|row| row == expected),
            "{expected:?}"
        );
    }
}

#[test]
fn carrier_speed_and_trial_length_match_the_battlefield() {
    let mut g = Game {
        armoury: empty(),
        ..default()
    };
    let truck = catalog()
        .units
        .iter()
        .position(|u| u.id == "sdf_transport_truck")
        .unwrap();
    let (deck, index) = catalog()
        .starters
        .iter()
        .enumerate()
        .find_map(|(i, d)| {
            d.cards
                .iter()
                .position(|c| c.transport == Some(truck))
                .map(|n| (i, n))
        })
        .unwrap();
    g.armoury.load(deck);
    g.armoury.change(Edit::Card(index)).unwrap();
    let contents = |g: &Game| {
        let mut layout = Layout::default();
        draw(&mut layout, g);
        layout.0.into_iter().map(|i| i.content).collect::<Vec<_>>()
    };
    let stats = contents(&g);
    let width = format!("{} KM", maps::PLAYABLE_SIZE / 1000);
    assert!(stats.iter().any(|s| s.contains(&width)));
    assert!(stats.iter().any(|s| s.contains("Carrier 120 km/h")));
    g.armoury.change(Edit::Inspect).unwrap();
    g.armoury.change(Edit::Carrier).unwrap();
    let stats = contents(&g);
    assert!(stats.iter().any(|s| s.contains("Road/field km/h")));
    assert!(stats.iter().any(|s| s == "120 / 50"));
    g.launch(Room::Practice);
    g.buying = Some(index);
    assert!(
        super::super::layout(&g)
            .iter()
            .any(|i| i.content.contains("Carrier 120 km/h"))
    );
}

#[test]
fn editing_variants_and_removing_cards_keeps_groups_and_starters_consistent() {
    let mut a = empty();
    a.change(Edit::Clone).unwrap();
    let original = a.draft.cards[0];
    a.change(Edit::Rank(1)).unwrap();
    assert_eq!(a.choice.veterancy, 1);
    a.change(Edit::Replace).unwrap();
    assert_ne!(a.draft.cards[0], original);
    assert_eq!(a.decks()[0].cards[0], original);
    assert_eq!(a.draft.groups[0].cards[1], 1);
    a.change(Edit::Remove).unwrap();
    assert_eq!(a.draft.groups[0].cards[0], 0);
    assert_eq!(
        a.draft.groups[0].cards.len(),
        a.decks()[0].groups[0].cards.len() - 1
    );
    assert!(a.draft.validate().is_ok());
}

#[test]
fn share_round_trip_preserves_transport_card_and_group_indices() {
    let a = empty();
    let mut shared = storage::import(&storage::share(&a.draft).unwrap()).unwrap();
    assert_ne!(a.draft.id, shared.id);
    shared.id = a.draft.id.clone();
    assert_eq!(a.draft, shared);
    assert!(storage::import("BI2.fake").is_err());
}

#[test]
fn saves_and_records_reopen_without_changing_the_builtin_deck() {
    let folder = std::env::temp_dir().join(storage::unique_id());
    let path = Some(folder.join("armoury.json"));
    let mut a = Armoury::with_library(Library::load(path.clone()));
    a.change(Edit::Clone).unwrap();
    let copy = a.draft.clone();
    a.change(Edit::Save).unwrap();
    a.record(&copy, Some(true));
    let reloaded = Library::load(path);
    assert_eq!(reloaded.decks.last(), Some(&copy));
    assert_eq!(reloaded.results[&copy.id].wins, 1);
    assert_eq!(&reloaded.decks[0], &catalog().starters[0]);
    std::fs::remove_file(folder.join("armoury.json")).unwrap();
    std::fs::remove_dir(folder).unwrap();
}

#[test]
fn a_bad_local_file_is_never_overwritten_by_an_automatic_record() {
    let path = std::env::temp_dir().join(storage::unique_id());
    std::fs::write(&path, b"unreadable").unwrap();
    let mut a = Armoury::with_library(Library::load(Some(path.clone())));
    a.record(&catalog().starters[0], None);
    assert_eq!(std::fs::read(&path).unwrap(), b"unreadable");
    std::fs::remove_file(path).unwrap();
}

#[test]
fn selecting_the_active_tab_is_idempotent() {
    let mut a = empty();
    a.change(Edit::Tab(true)).unwrap();
    a.change(Edit::Tab(true)).unwrap();
    assert!(a.groups);
}

#[test]
fn only_affordable_available_cards_get_the_add_highlight() {
    let mut g = Game {
        armoury: empty(),
        ..default()
    };
    let mut affordable = 0;
    let mut blocked = 0;
    for i in 0..catalog().starters.len() {
        g.armoury.load(i);
        for category in 0..CATEGORIES.len() {
            g.armoury.change(Edit::Category(category)).unwrap();
            if g.armoury.entries().is_empty() {
                continue;
            }
            let mut layout = Layout::default();
            draw(&mut layout, &g);
            let add = layout
                .0
                .iter()
                .find(|item| item.action == Some(Action::Armoury(Edit::Add)))
                .unwrap();
            let mut draft = g.armoury.draft.clone();
            draft.cards.push(g.armoury.choice);
            let valid = draft.validate().is_ok();
            assert_eq!(
                add.fill == GOLD,
                valid,
                "{} category {category}",
                draft.name
            );
            if valid {
                affordable += 1;
            } else {
                blocked += 1;
            }
        }
    }
    assert!(affordable > 0 && blocked > 0);
}

#[test]
fn compact_editor_keeps_a_clear_margin_and_full_clickable_rows() {
    for size in [vec2(1280., 720.), vec2(1265., 1545.)] {
        let mut g = Game {
            size,
            armoury: empty(),
            ..default()
        };
        for change in [Edit::Tab(false), Edit::Inspect, Edit::Tab(true)] {
            g.armoury.change(change).unwrap();
            let mut layout = Layout::default();
            draw(&mut layout, &g);
            let safe = Rect::from_corners(Vec2::splat(32.), size - Vec2::splat(32.));
            for item in &layout.0 {
                assert!(
                    safe.contains(item.rect.min) && safe.contains(item.rect.max),
                    "Outside compact editor at {size} {:?}",
                    item.rect
                );
            }
            for heading in ["RANK", "QTY", "COST"] {
                assert!(layout.0.iter().any(|item| item.content == heading));
            }
            let rows = layout
                .0
                .iter()
                .filter(|item| matches!(item.action, Some(Action::Armoury(Edit::Card(_)))));
            assert_eq!(rows.clone().count(), CARDS);
            for row in rows {
                assert!(row.rect.height() >= 32. && row.rect.width() >= 400.);
                for edge in [-1., 1.] {
                    let point = row.rect.center() + vec2(edge * (row.rect.width() * 0.5 - 1.), 0.);
                    assert!(
                        interaction::pick(&layout.0, point, false).map(|hit| hit.action)
                            == row.action
                    );
                }
            }
        }
    }
}

#[test]
fn every_starter_and_category_renders_non_overlapping_controls() {
    let mut game = Game {
        size: vec2(1280., 720.),
        ..Default::default()
    };
    game.armoury = empty();
    for i in 0..catalog().starters.len() {
        game.armoury.load(i);
        for change in (0..CATEGORIES.len()).map(Edit::Category).chain([
            Edit::Inspect,
            Edit::Pin,
            Edit::Carrier,
            Edit::Analysis(true),
            Edit::Analysis(false),
            Edit::Inspect,
            Edit::Tab(true),
            Edit::Rename,
        ]) {
            game.armoury.change(change).unwrap();
            let mut layout = Layout::default();
            draw(&mut layout, &game);
            let mut occupied = Vec::<Rect>::new();
            for item in &layout.0 {
                assert!(
                    item.rect.min.cmpge(Vec2::ZERO).all() && item.rect.max.cmple(game.size).all()
                );
                if item.action.is_some() {
                    assert!(
                        occupied
                            .iter()
                            .all(|other| item.rect.intersect(*other).area() == 0.),
                        "{}",
                        item.content
                    );
                    occupied.push(item.rect);
                }
            }
        }
        game.armoury.change(Edit::Cancel).unwrap();
    }
}

#[test]
fn mirrored_trial_reports_two_results_without_counting_played_matches() {
    let mut a = empty();
    a.change(Edit::Trial).unwrap();
    let start = std::time::Instant::now();
    while a.trial.running() {
        assert!(start.elapsed().as_secs() < 90, "{}", a.trial.status());
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let result = a.trial.status();
    assert!(
        result.contains("West") && result.contains("East"),
        "{result}"
    );
    assert!(a.library.results.is_empty());
}

#[test]
fn analysis_counts_dismounts_once_and_compare_can_pin_the_carrier() {
    let mut editor = empty();
    let card = editor.choice;
    let units = &catalog().units;
    let carrier = card.transport.unwrap();
    let force = inspect::Strength::new(&[card]);
    assert_eq!(force.squads, card.quantity);
    assert_eq!(
        force.personnel,
        card.quantity * units[card.unit].model_count
    );
    assert_eq!(force.armed, card.quantity);
    editor.change(Edit::Inspect).unwrap();
    editor.change(Edit::Carrier).unwrap();
    editor.change(Edit::Pin).unwrap();
    editor.change(Edit::Card(1)).unwrap();
    assert_eq!(editor.pinned, Some(carrier));
    assert_eq!(editor.focus(), editor.choice.unit);
    editor.change(Edit::Pin).unwrap();
    assert_eq!(editor.pinned, None);
}

#[test]
fn retired_tank_cards_stay_on_disk_without_disabling_other_custom_decks() {
    let path = std::env::temp_dir().join(storage::unique_id());
    let mut retired = catalog().starters[4].to_saved();
    retired["id"] = "old-fortress".into();
    retired["units"][2]["unitId"] = "vanguard_fortress_tank".into();
    let mut active = catalog().starters[0].to_saved();
    active["id"] = "active".into();
    let saved = serde_json::json!({"version":1,"decks":[retired,active],"results":{}});
    std::fs::write(&path, saved.to_string()).unwrap();
    let library = Library::load(Some(path.clone()));
    assert!(library.error.is_none());
    assert!(!library.decks.iter().any(|d| d.id == "old-fortress"));
    assert!(library.decks.iter().any(|d| d.id == "active"));
    library.flush().unwrap();
    let disk: serde_json::Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert!(disk["decks"].as_array().unwrap().contains(&retired));
    std::fs::remove_file(path).unwrap();
}

#[test]
fn aa_aim_times_match_in_the_armoury_and_deployment() {
    let mut game = Game {
        armoury: empty(),
        ..default()
    };
    game.launch(Room::Practice);
    for (name, aim, range, stock) in [
        (
            "sdf_manpads",
            "Aim  HEL 1s · AIR 3.1s",
            "AIR 750 m",
            "3 missiles",
        ),
        (
            "sdf_cloudguard",
            "Aim  HEL 4.2s · AIR 3.8s",
            "2050 m",
            "6 missiles",
        ),
    ] {
        let card = game
            .deck()
            .cards
            .iter()
            .position(|c| catalog().units[c.unit].id == name)
            .unwrap();
        game.armoury.change(Edit::Card(card)).unwrap();
        let mut inspect = Layout::default();
        inspect::draw(&mut inspect, &game.armoury);
        for text in [aim, range, stock] {
            assert!(
                inspect.0.iter().any(|i| i.content.contains(text)),
                "{name}: {text}"
            );
        }
        game.buying = Some(card);
        let deployment = super::super::layout(&game);
        for text in [aim, range] {
            assert!(
                deployment.iter().any(|i| i.content.contains(text)),
                "{name}: {text}"
            );
        }
    }
}

#[test]
fn manpads_inspection_tracks_rank_and_disables_unavailable_ranks() {
    let mut a = empty();
    let find = |name: &str| {
        catalog().divisions[a.draft.division]
            .roster
            .iter()
            .position(|e| catalog().units[e.unit].id == name)
            .unwrap()
    };
    let (reserve, regular, sf) = (
        find("sdf_manpads_reserve"),
        find("sdf_manpads"),
        find("sdf_manpads_sf"),
    );
    a.change(Edit::Choice(reserve)).unwrap();
    assert_eq!(a.choice.veterancy, 0);
    assert!(a.change(Edit::Rank(1)).is_err());
    a.change(Edit::Choice(sf)).unwrap();
    assert_eq!(a.choice.veterancy, 2);
    assert!(a.change(Edit::Rank(0)).is_err());
    a.change(Edit::Choice(regular)).unwrap();
    for (rank, accuracy, damage) in [(0, 30, 4), (1, 55, 5), (2, 80, 6)] {
        a.change(Edit::Rank(rank)).unwrap();
        let mut layout = Layout::default();
        inspect::draw(&mut layout, &a);
        for text in [
            "HEL 2100 m".into(),
            "AIR 750 m".into(),
            format!("{accuracy}%"),
            format!("{damage} damage"),
        ] {
            assert!(
                layout.0.iter().any(|item| item.content.contains(&text)),
                "{text}"
            );
        }
    }
}
