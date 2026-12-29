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
        inspect::draw(&mut layout, &editor, &mut inspect::Hover::default());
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
                .position(|c| c.transport == Some(truck) && c.veterancy == 1)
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
    assert!(g.armoury.inspecting);
    g.armoury.change(Edit::Inspect).unwrap();
    let stats = contents(&g);
    let width = format!("{} KM", maps::PLAYABLE_SIZE / 1000);
    assert!(stats.iter().any(|s| s.contains(&width)));
    assert!(stats.iter().any(|s| s.contains("Carrier 122.4 km/h")));
    let mut panel = Layout::default();
    draw(&mut panel, &g);
    for (label, expected) in [
        ("Carrier 122.4 km/h", "Acceleration 6.3 m/s²"),
        ("Carrier 122.4 km/h", "Braking 9.45 m/s²"),
        ("Veteran ×", "Acceleration & braking +5%"),
    ] {
        let item = panel
            .0
            .iter()
            .rfind(|i| i.content.starts_with(label))
            .unwrap();
        g.cursor = Some(item.rect.center());
        assert!(contents(&g).iter().any(|s| s.contains(expected)), "{label}");
    }
    g.cursor = None;
    g.armoury.change(Edit::Inspect).unwrap();
    g.armoury.change(Edit::Carrier).unwrap();
    let stats = contents(&g);
    assert!(stats.iter().any(|s| s.contains("Road/field km/h")));
    assert!(stats.iter().any(|s| s == "122.4 / 51"));
    g.launch(Room::Practice);
    g.buying = Some(index);
    let speed = super::super::layout(&g)
        .into_iter()
        .find(|i| i.content.contains("Carrier 122.4 km/h"))
        .unwrap();
    g.cursor = Some(speed.rect.center());
    let items = super::super::layout(&g);
    assert!(items.iter().any(|i| i.content == "Acceleration 6.3 m/s²"));
    assert!(items.iter().any(|i| i.content == "Braking 9.45 m/s²"));
    assert!(!items.iter().any(|i| i.content.contains("Current speed")));
}

#[test]
fn editing_variants_and_removing_cards_keeps_starters_consistent() {
    let mut a = empty();
    a.change(Edit::Clone).unwrap();
    let original = a.draft.cards[0];
    a.change(Edit::Rank(1)).unwrap();
    assert_eq!(a.choice.veterancy, 1);
    a.change(Edit::Replace).unwrap();
    assert_ne!(a.draft.cards[0], original);
    assert_eq!(a.decks()[0].cards[0], original);
    a.change(Edit::Remove).unwrap();
    assert_eq!(a.draft.cards, &a.decks()[0].cards[1..]);
    assert!(a.draft.validate().is_ok());
}

#[test]
fn share_round_trip_preserves_transport_cards() {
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
fn only_affordable_available_cards_get_the_add_highlight() {
    let mut g = Game {
        armoury: empty(),
        ..default()
    };
    let mut affordable = 0;
    let mut blocked = 0;
    // Also try an empty draft. Starters can spend all their activation points.
    for i in 0..=catalog().starters.len() {
        if i == catalog().starters.len() {
            g.armoury.change(Edit::New).unwrap();
        } else {
            g.armoury.load(i);
        }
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
        for change in [Edit::Cards, Edit::Inspect, Edit::Cards] {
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
            Edit::Weapons,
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
    assert!(editor.pane == Pane::Weapons);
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
        weapons::draw(&mut inspect, &game.armoury, &mut inspect::Hover::default());
        let weapon = &catalog().units[game.armoury.focus()].weapons[0];
        for text in [
            format!("HEL {} s", weapon.aim),
            format!("AIR {} s", weapon.plane_aim.unwrap()),
            range.into(),
            stock.into(),
        ] {
            assert!(
                inspect.0.iter().any(|i| i.content == text),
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
        weapons::draw(&mut layout, &a, &mut inspect::Hover::default());
        for text in [
            "HEL 2100 m".into(),
            "AIR 750 m".into(),
            format!("Still {accuracy}%"),
            "Moving -".into(),
            format!("{damage}"),
        ] {
            assert!(
                layout.0.iter().any(|item| item.content.contains(&text)),
                "{text}"
            );
        }
    }
}

#[test]
fn dragging_a_roster_card_adds_it_and_every_transport_is_selectable() {
    let mut g = Game {
        room: Room::Editor,
        armoury: empty(),
        ..default()
    };
    g.armoury.change(Edit::New).unwrap();
    let index = g
        .armoury
        .division()
        .roster
        .iter()
        .position(|entry| entry.transports.len() > 1)
        .unwrap();
    let choice = Edit::Choice(index);
    g.armoury.change(choice).unwrap();
    g.armoury.change(Edit::Transport).unwrap();
    let opts = g.armoury.entry().transports.clone();
    let mut ui = Layout::default();
    draw(&mut ui, &g);
    for &id in &opts {
        let a = Action::Armoury(Edit::PickTransport(id));
        let item = ui.0.iter().find(|i| i.action == Some(a)).unwrap();
        assert!(crate::hud::hit(&g, item.rect.center()) == Some(a));
        g.cursor = Some(item.rect.center());
        preview_transport(&mut g);
        assert_eq!(g.armoury.preview().unwrap().0, id);
        assert!(g.armoury.muster.formations().is_empty());
        assert_eq!(g.armoury.muster_area().width(), 722.);
    }
    let carrier = *opts.last().unwrap();
    g.armoury.change(Edit::PickTransport(carrier)).unwrap();
    assert_eq!(g.armoury.choice.transport, Some(carrier));
    assert!(g.armoury.preview().is_none());
    assert_eq!(g.armoury.muster_area().width(), 722.);
    g.armoury.change(Edit::DropCard(index)).unwrap();
    assert_eq!(g.armoury.draft.cards[0].transport, Some(carrier));
}

#[test]
fn inspector_offers_weapons_instead_of_groups_and_names_the_faction() {
    let mut game = Game {
        armoury: empty(),
        ..default()
    };
    for (index, faction) in [(0, "SDF"), (4, "Vanguard")] {
        game.armoury.load(index);
        game.armoury.change(Edit::Card(0)).unwrap();
        let mut panel = Layout::default();
        draw(&mut panel, &game);
        assert!(
            panel
                .0
                .iter()
                .any(|item| item.content == "Weapons" && item.action.is_some())
        );
        assert!(!panel.0.iter().any(|item| item.content.contains("Group")));
        assert!(panel.0.iter().any(|item| item.content.contains(faction)
            && item.content.contains(&game.armoury.division().name)
            && !TEAM.contains(&item.ink)));
    }
}

#[test]
fn deck_heading_double_click_edits_the_name_without_saving_the_starter() {
    let mut game = Game {
        armoury: empty(),
        ..default()
    };
    let mut layout = Layout::default();
    draw(&mut layout, &game);
    let title = layout
        .0
        .iter()
        .find(|item| {
            item.content == game.armoury.draft.name
                && item.action == Some(Action::Armoury(Edit::DeckTitle))
        })
        .unwrap();
    assert!(interaction::pick(&layout.0, title.rect.center(), false).is_some());
    let a = &mut game.armoury;
    assert!(a.click(Edit::DeckTitle, 1.) == Edit::DeckTitle);
    assert!(a.click(Edit::DeckTitle, 1.8) == Edit::DeckTitle);
    let edit = a.click(Edit::DeckTitle, 2.);
    a.change(edit).unwrap();
    *a.typing.as_mut().unwrap() = "Front line".into();
    a.change(Edit::Accept).unwrap();
    assert_eq!(a.draft.name, "Front line");
    assert_ne!(a.decks()[0].name, "Front line");
    assert!(a.click(Edit::Choice(1), 3.) == Edit::Choice(1));
    assert!(a.click(Edit::Choice(1), 3.1) == Edit::DropCard(1));
}

#[test]
fn transport_selection_and_rank_show_the_current_unit_and_its_entire_loadout() {
    let mut g = Game {
        armoury: empty(),
        ..default()
    };
    g.armoury.change(Edit::Card(0)).unwrap();
    g.armoury.change(Edit::Transport).unwrap();
    let options = g.armoury.entry().transports.clone();
    assert_eq!(g.armoury.focus(), options[0]);
    for choice in options
        .into_iter()
        .map(Edit::PickTransport)
        .chain([Edit::Carrier])
    {
        g.armoury.change(choice).unwrap();
        let u = &catalog().units[g.armoury.focus()];
        for rank in [0, 1, 2] {
            g.armoury.change(Edit::Rank(rank)).unwrap();
            let mut layout = Layout::default();
            draw(&mut layout, &g);
            let has = |text: &str| layout.0.iter().any(|i| i.content.contains(text));
            assert!(layout.0.iter().any(|i| i.content == u.name));
            if u.capacity > 0 {
                assert!(layout.0.iter().any(|i| i.content == "TRP"));
            }
            for w in &u.weapons {
                assert!(has(&w.name));
                assert!(has(&format!("{} m", w.range)));
                assert!(
                    layout
                        .0
                        .iter()
                        .any(|i| i.content == w.damage_at(rank).to_string())
                );
                assert!(
                    layout
                        .0
                        .iter()
                        .any(|i| i.content == format!("{} s", crew_seconds(w.aim, rank)))
                );
            }
            let speed = format!(
                "{} / {}",
                compact_number(u.road * u.speed_factor(rank)),
                compact_number(u.speed * u.speed_factor(rank))
            );
            if rank > 0 {
                assert!(
                    layout
                        .0
                        .iter()
                        .any(|i| i.content == speed && i.ink == GREEN),
                    "{speed}"
                );
                assert!(
                    layout
                        .0
                        .iter()
                        .any(|i| i.content.contains(&format!("+{}%", 10 * rank)) && i.ink == GREEN)
                );
            }
        }
    }
}

#[test]
fn hovering_each_candidate_previews_the_carrier_without_changing_the_card() {
    let mut game = Game {
        room: Room::Editor,
        armoury: empty(),
        ..default()
    };
    game.armoury.change(Edit::Card(0)).unwrap();
    game.armoury.change(Edit::Transport).unwrap();
    let original = game.armoury.choice;
    let mut choices = Layout::default();
    draw(&mut choices, &game);
    for item in &choices.0 {
        if let Some(Action::Armoury(Edit::PickTransport(id))) = item.action {
            let icons = choices
                .0
                .iter()
                .filter(|cell| item.rect.contains(cell.rect.center()))
                .filter_map(|cell| cell.icon)
                .collect::<Vec<_>>();
            assert_eq!(
                icons,
                [
                    Icon::Cost,
                    Icon::Health,
                    Icon::Speed,
                    Icon::Capacity,
                    Icon::Weapon
                ]
            );
            game.cursor = Some(item.rect.center());
            preview_transport(&mut game);
            assert_eq!(game.armoury.preview().unwrap().0, id);
            let mut preview = Layout::default();
            draw(&mut preview, &game);
            let carrier = &catalog().units[id];
            for weapon in &carrier.weapons {
                assert!(preview.0.iter().any(|i| i.content.contains(&weapon.name)));
            }
            assert_eq!(game.armoury.choice, original);
        }
    }
    game.cursor = None;
    preview_transport(&mut game);
    assert_eq!(
        game.armoury.preview().unwrap().0,
        original.transport.unwrap()
    );
}

#[test]
fn all_weapon_profiles_fit_the_panel_and_highlight_trained_to_elite_gains() {
    let mut game = Game {
        size: vec2(1280., 720.),
        armoury: empty(),
        ..default()
    };
    for deck in 0..catalog().starters.len() {
        game.armoury.load(deck);
        for (id, entry) in game.armoury.division().roster.iter().enumerate() {
            game.armoury.change(Edit::Choice(id)).unwrap();
            game.armoury.change(Edit::Weapons).unwrap();
            if entry.availability[2] > 0 {
                game.armoury.change(Edit::Rank(2)).unwrap();
            }
            let mut panel = Layout::default();
            draw(&mut panel, &game);
            let unit = &catalog().units[entry.unit];
            for w in &unit.weapons {
                let heading = panel
                    .0
                    .iter()
                    .find(|item| {
                        item.content == format!("{} × {}", w.count, w.name)
                            && item.rect.min.x > 340.
                            && item.rect.max.x < 800.
                    })
                    .unwrap();
                assert!(heading.rect.min.y > 200. && heading.rect.max.y < 610.);
                if w.damage_per_rank > 0. && game.armoury.choice.veterancy == 2 {
                    assert!(
                        panel
                            .0
                            .iter()
                            .any(|item| item.ink == GREEN && item.content == "6")
                    );
                    assert!(
                        panel
                            .0
                            .iter()
                            .any(|item| item.ink == GREEN && item.content == "Still 80%")
                    );
                }
            }
        }
    }
}

#[test]
fn carrier_count_is_one_vehicle_and_the_squad_counts_people() {
    let mut game = Game {
        room: Room::Editor,
        armoury: empty(),
        ..default()
    };
    game.armoury.change(Edit::Card(0)).unwrap();
    for (change, label) in [(Edit::Carrier, "1 vehicle"), (Edit::Carrier, "8 troops")] {
        game.armoury.change(change).unwrap();
        let mut items = Layout::default();
        draw(&mut items, &game);
        assert!(items.0.iter().any(|i| i.content == label));
        assert!(
            items
                .0
                .iter()
                .all(|i| i.content != "Models" && i.content != "HP / model")
        );
    }
}

#[test]
fn enlarged_preview_keeps_the_roster_and_replaces_the_deck_until_escape() {
    let mut game = Game {
        room: Room::Editor,
        size: vec2(1280., 720.),
        armoury: empty(),
        ..default()
    };
    game.armoury.change(Edit::Card(0)).unwrap();
    let choice = game.armoury.choice;
    let offset = (game.size * 0.5 - vec2(600., 340.)).round();
    let mut keys = ButtonInput::default();
    for enlarged in [false, true] {
        let mut layout = Layout::default();
        draw(&mut layout, &game);
        let view = game.armoury.preview_area();
        let screen = Rect::from_corners(view.min + offset, view.max + offset);
        assert!(
            layout
                .0
                .iter()
                .all(|i| i.rect.intersect(screen).area() == 0.)
        );
        for action in [Edit::Enlarge, Edit::Carrier] {
            let button = Action::Armoury(action);
            let item = layout.0.iter().find(|i| i.action == Some(button)).unwrap();
            assert!(crate::hud::hit(&game, item.rect.center()) == Some(button));
        }
        assert_eq!(deck_drop(&game, offset + vec2(463., 301.)), !enlarged);
        if enlarged {
            assert!(view.width() > 700. && view.height() > 420.);
            game.armoury.change(Edit::Carrier).unwrap();
            assert_eq!(game.armoury.preview().unwrap().0, choice.transport.unwrap());
            assert!(game.armoury.enlarged);
            keys.press(KeyCode::Escape);
            assert!(game.armoury.input(&keys, &game.settings.keys));
            assert!(!game.armoury.enlarged);
        } else {
            assert!(view.width() > 250. && view.height() > 180.);
            game.armoury.change(Edit::Enlarge).unwrap();
        }
        assert_eq!(game.armoury.choice, choice);
    }
}

#[test]
fn towed_guns_and_walkers_display_one_piece_even_with_multiple_damage_steps() {
    let mut armoury = empty();
    for (id, expected) in [("sdf_skywatch", "1 gun"), ("sdf_scout_walker", "1 walker")] {
        armoury.choice.unit = catalog().units.iter().position(|u| u.id == id).unwrap();
        let mut layout = Layout::default();
        inspect::draw(&mut layout, &armoury, &mut inspect::Hover::default());
        assert!(layout.0.iter().any(|item| item.content == expected));
    }
}

#[test]
fn inspector_explains_only_the_stat_under_the_pointer() {
    let mut game = Game {
        room: Room::Editor,
        size: vec2(1280., 720.),
        armoury: empty(),
        ..default()
    };
    game.armoury.change(Edit::Card(0)).unwrap();
    game.armoury.change(Edit::Weapons).unwrap();
    let mut base = Layout::default();
    draw(&mut base, &game);
    for (title, text) in [
        ("Optics", "spot targets"),
        ("Base stealth", "harder to detect"),
        ("Morale recovery", "recover morale faster"),
        ("Aim time", "first shot"),
        ("Accuracy", "cover reduce"),
        ("Morale loss", "cannot fire"),
        ("Penetration", "armour"),
        ("Veteran ×8", "Green values"),
    ] {
        assert!(!base.0.iter().any(|i| i.content.contains(text)), "{title}");
        let field = base.0.iter().find(|i| i.content == title).unwrap();
        game.cursor = Some(field.rect.center());
        let mut hovered = Layout::default();
        draw(&mut hovered, &game);
        assert!(
            hovered.0.iter().any(|i| i.content.contains(text)),
            "{title}"
        );
        assert!(
            hovered
                .0
                .iter()
                .any(|i| i.edge == GOLD && i.rect.contains(game.cursor.unwrap()))
        );
        game.cursor = None;
        let mut off = Layout::default();
        draw(&mut off, &game);
        assert!(base.0 == off.0);
    }
}

#[test]
fn each_weapon_including_carriers_has_the_same_eight_fields() {
    let mut editor = empty();
    for (id, u) in catalog().units.iter().enumerate() {
        editor.choice.unit = id;
        let mut layout = Layout::default();
        weapons::draw(&mut layout, &editor, &mut inspect::Hover::default());
        let images = layout
            .0
            .iter()
            .filter_map(|item| item.weapon)
            .collect::<Vec<_>>();
        assert_eq!(images.len(), u.weapons.len());
        for (image, weapon) in images.iter().zip(&u.weapons) {
            assert_eq!(*image, art::WeaponArt::from_id(&weapon.id));
        }
        for label in [
            "Range",
            "Aim time",
            "Fire rate",
            "Ammo",
            "Accuracy",
            "Damage",
            "Penetration",
            "Morale loss",
        ] {
            let count = layout.0.iter().filter(|i| i.content == label).count();
            assert_eq!(count, u.weapons.len(), "{} {label}", u.id);
        }
    }
}

#[test]
fn every_weapon_stat_gets_a_distinct_icon_inside_the_hover_cell() {
    let mut editor = empty();
    for (id, unit) in catalog().units.iter().enumerate() {
        editor.choice.unit = id;
        let mut layout = Layout::default();
        weapons::draw(&mut layout, &editor, &mut inspect::Hover::default());
        for (label, icon) in [
            ("Range", Icon::Range),
            ("Aim time", Icon::AimTime),
            ("Fire rate", Icon::FireRate),
            ("Ammo", Icon::Ammo),
            ("Accuracy", Icon::Accuracy),
            ("Damage", Icon::Damage),
            ("Penetration", Icon::Penetration),
            ("Morale loss", Icon::Suppression),
            ("Turret", Icon::Turret),
            ("Direct", Icon::Direct),
            ("Indirect", Icon::Indirect),
            ("Ground", Icon::Ground),
            ("Ground + air", Icon::GroundAir),
            ("Air", Icon::Air),
            ("Auto reload", Icon::Reload),
            ("Resupply", Icon::Resupply),
        ] {
            for (index, item) in layout
                .0
                .iter()
                .enumerate()
                .filter(|(_, i)| i.content == label)
            {
                let symbol = &layout.0[index - 1];
                assert_eq!(symbol.icon, Some(icon), "{} {label}", unit.id);
                assert!(symbol.rect.width() >= 13.);
                assert!(symbol.rect.max.x <= item.rect.min.x);
                assert!((symbol.rect.center().y - item.rect.center().y).abs() < 1.);
                let mut hover = inspect::Hover::new(Some(symbol.rect.center()));
                let mut pointed = Layout::default();
                weapons::draw(&mut pointed, &editor, &mut hover);
                hover.paint(&mut pointed);
                if icon == Icon::Ammo {
                    assert!(
                        pointed
                            .0
                            .iter()
                            .any(|i| i.content.contains("supply per round"))
                    );
                }
                assert!(pointed.0.iter().any(|i| i.edge == GOLD
                    && i.rect.contains(symbol.rect.center())
                    && i.rect.contains(item.rect.center())));
            }
        }
    }
}

#[test]
fn every_unit_stat_has_a_symbol_and_full_row_hover_even_when_pinned() {
    let mut editor = empty();
    editor.change(Edit::Card(0)).unwrap();
    for pinned in [None, Some(editor.choice.unit)] {
        editor.pinned = pinned;
        for (id, u) in catalog().units.iter().enumerate() {
            editor.choice.unit = id;
            let mut layout = Layout::default();
            inspect::draw(&mut layout, &editor, &mut inspect::Hover::default());
            let mut seen = Vec::new();
            for i in 0..14 {
                let y = 373. + 16. * i as f32;
                let row = layout
                    .0
                    .iter()
                    .filter(|item| (item.rect.center().y - y).abs() < 0.1);
                let symbol = row
                    .clone()
                    .find(|item| item.icon.is_some())
                    .unwrap_or_else(|| panic!("missing symbol for {} row {i}", u.id));
                assert!(!seen.contains(&symbol.icon));
                seen.push(symbol.icon);
                let mut values = row.filter(|item| !item.content.is_empty());
                let label = values.next().unwrap();
                if i == 10 {
                    assert_eq!(label.content, "Turret °/s");
                    assert_eq!(symbol.icon, Some(Icon::Turret));
                    let expected = u
                        .turret_deg_per_sec
                        .map_or_else(|| "-".to_owned(), |v| v.to_string());
                    assert_eq!(values.clone().next_back().unwrap().content, expected);
                }
                assert!(symbol.rect.max.x <= label.rect.min.x);
                if label.content == "Morale recovery" {
                    assert!(label.rect.width() >= 93., "label wraps into adjacent stats");
                }
                let mut last = label.rect;
                let mut count = 0;
                for value in values {
                    assert!(value.rect.min.x >= last.max.x && value.rect.max.x <= 280.);
                    last = value.rect;
                    count += 1;
                }
                assert_eq!(count, 1 + usize::from(pinned.is_some()));
            }
        }
    }
}

#[test]
fn speed_tooltip_uses_the_hovered_vehicle_and_its_own_rank() {
    let units = &catalog().units;
    let kind = |id: &str| units.iter().position(|u| u.id == id).unwrap();
    let mut editor = empty();
    editor.pinned = Some(kind("vanguard_fortress_tank"));
    editor.pinned_rank = 1;
    editor.choice.veterancy = 2;
    for (id, rates) in [
        ("sdf_grav_lander", Some(("12.1", "16.5"))),
        ("sdf_transport_truck", Some(("6.6", "9.9"))),
        ("sdf_trooper", None),
        ("sdf_nova_aa", None),
    ] {
        editor.carrier = rates.is_some();
        editor.choice.unit = kind(if editor.carrier { "sdf_trooper" } else { id });
        editor.choice.transport = editor.carrier.then(|| kind(id));
        let mut panel = Layout::default();
        inspect::draw(&mut panel, &editor, &mut inspect::Hover::default());
        let row = panel
            .0
            .iter()
            .find(|i| i.icon == Some(Icon::Speed))
            .unwrap();
        for (x, expected) in [(165., Some(("3.9375", "6.3"))), (236., rates)] {
            let mut hover = inspect::Hover::new(Some(vec2(x, row.rect.center().y)));
            inspect::draw(&mut Layout::default(), &editor, &mut hover);
            let mut tooltip = Layout::default();
            hover.paint(&mut tooltip);
            let has = |s: &str| tooltip.0.iter().any(|i| i.content.contains(s));
            if let Some((acceleration, braking)) = expected {
                assert!(
                    has(&format!("Acceleration {acceleration} m/s²")),
                    "{id} at {x}"
                );
                assert!(has(&format!("Braking {braking} m/s²")));
            } else {
                assert!(!has("m/s²"), "{id}");
            }
            assert!(has("Road speed first") || has("Road and field speeds"));
        }
    }
}

#[test]
fn wheeled_turn_tooltips_show_the_radius_of_the_hovered_vehicle() {
    let mut a = empty();
    let units = &catalog().units;
    let kind = |id: &str| units.iter().position(|u| u.id == id).unwrap();
    a.pinned = Some(kind("support_truck_heavy"));
    for id in ["sdf_wheeled_apc_mk1", "sdf_behemoth"] {
        a.choice.unit = kind(id);
        let mut panel = Layout::default();
        inspect::draw(&mut panel, &a, &mut inspect::Hover::default());
        let row = panel.0.iter().find(|i| i.content == "Turn °/s").unwrap();
        for (x, unit) in [
            (23., a.focus()),
            (165., a.pinned.unwrap()),
            (236., a.focus()),
        ] {
            let mut hover = inspect::Hover::new(Some(vec2(x, row.rect.center().y)));
            inspect::draw(&mut Layout::default(), &a, &mut hover);
            let mut tooltip = Layout::default();
            hover.paint(&mut tooltip);
            let u = &units[unit];
            if u.wheeled() {
                let title = format!("Turn °/s · Minimum radius {} m", u.min_turn_radius_m());
                assert!(tooltip.0.iter().any(|i| i.content == title), "{title}");
                assert!(tooltip.0.iter().any(|i| i.content.contains("arc")));
            } else {
                assert!(tooltip.0.iter().any(|i| i.content == "Turn °/s"));
            }
        }
    }
}

#[test]
fn stat_icons_and_values_explain_the_same_unit_property() {
    let mut a = empty();
    a.change(Edit::Card(0)).unwrap();
    let mut panel = Layout::default();
    inspect::draw(&mut panel, &a, &mut inspect::Hover::default());
    let row = panel
        .0
        .iter()
        .find(|i| i.content == "Base stealth")
        .unwrap();
    for x in [23., 236.] {
        let mut hover = inspect::Hover::new(Some(vec2(x, row.rect.center().y)));
        inspect::draw(&mut Layout::default(), &a, &mut hover);
        let mut tooltip = Layout::default();
        hover.paint(&mut tooltip);
        assert!(tooltip.0.iter().any(|i| i.content == "Base stealth"));
    }
}

#[test]
fn deck_name_keys_can_change_without_changing_the_letters_typed() {
    use KeyCode::*;
    let mut g = Game::default();
    g.edit_keys(hotkeys::Edit::Page(hotkeys::Section::General));
    for (action, key) in [
        (Hotkey::Rename, KeyH),
        (Hotkey::ClearName, F6),
        (Hotkey::ApplyName, F7),
    ] {
        g.edit_keys(hotkeys::Edit::Listen(action));
        let mut keys = ButtonInput::default();
        keys.press(key);
        g.capture_key(&keys);
    }
    for k in [KeyH, F6, KeyH, KeyI, F7] {
        let mut keys = ButtonInput::default();
        keys.press(k);
        assert!(g.armoury.input(&keys, &g.settings.keys));
    }
    assert!(g.armoury.typing.is_none());
    assert_eq!(g.armoury.draft.name, "hi");
}

#[test]
fn light_gun_shows_ranked_crew_times_and_full_reserve() {
    let mut editor = empty();
    editor.choice.unit = catalog()
        .units
        .iter()
        .position(|u| u.id == "sdf_light_howitzer")
        .unwrap();
    editor.choice.veterancy = 1;
    let mut layout = Layout::default();
    weapons::draw(&mut layout, &editor, &mut inspect::Hover::default());
    for label in ["Set 2.25s · Pack 4.05s · Hitch 2.25s", "4.5 s", "18 shots"] {
        assert!(layout.0.iter().any(|i| i.content == label), "{label}");
    }
}

#[test]
fn opening_armoury_shows_the_muster_with_the_division_roster() {
    let mut game = Game {
        size: vec2(1280., 720.),
        armoury: empty(),
        ..default()
    };
    game.perform(Action::Editor);
    let items = crate::hud::layout(&game);
    for title in ["MUSTER", "DIVISION ROSTER", "Add card"] {
        assert!(
            items.iter().any(|item| item.content == title),
            "missing {title}"
        );
    }
}

#[test]
fn clicking_a_vacant_muster_bay_browses_its_units_then_fills_that_exact_bay() {
    let mut game = Game {
        room: Room::Editor,
        size: vec2(1440., 810.),
        armoury: empty(),
        ..default()
    };
    game.armoury.change(Edit::New).unwrap();
    for name in ["TNK", "CMD", "INF", "AIR"] {
        let a = &game.armoury;
        let bay = *a
            .muster
            .bays()
            .iter()
            .rev()
            .find(|b| muster::SLOT_NAMES[b.category] == name)
            .unwrap();
        let area = a.muster_area();
        let point = area.center()
            + bay.center * vec2(1., muster::ELEVATION.sin()) * (area.width() / muster::WIDTH)
            + vec2(120., 65.);
        let draft = a.draft.clone();
        let card = a.card;
        let Some(Action::Armoury(edit)) = crate::hud::hit(&game, point) else {
            panic!("Missing click target for empty {name} bay");
        };
        let a = &mut game.armoury;
        a.change(edit).unwrap();
        assert_eq!(a.draft, draft);
        assert_eq!(a.card, card);
        assert_eq!(a.category, name);
        assert_eq!(catalog().units[a.choice.unit].slot_category(), name);
        assert!(!a.entries().is_empty());
        assert!(
            a.entries()
                .iter()
                .all(|e| catalog().units[e.unit].slot_category() == name)
        );
        a.change(Edit::Add).unwrap();
        assert_eq!(a.muster.formations()[a.card].center, bay.center);
        a.muster.settle();
    }
}

#[test]
fn compact_muster_can_browse_a_blocked_bay_at_current_zoom_without_spending_ap() {
    let mut game = Game {
        room: Room::Editor,
        size: vec2(1200., 680.),
        armoury: empty(),
        ..default()
    };
    let a = &mut game.armoury;
    a.change(Edit::Cards).unwrap();
    let draft = a.draft.clone();
    assert_eq!(draft.points().unwrap(), isle_rules::catalog::MAX_POINTS);
    let area = a.muster_area();
    let label = crate::hud::layout(&game)
        .into_iter()
        .find(|item| item.content == "CMD" && area.contains(item.rect.center()))
        .unwrap()
        .rect;
    game.armoury.muster.view.zoom_at(area, label.center(), 2.);
    let width = game.armoury.muster.view.width;
    let mut items = crate::hud::layout(&game);
    let target = items
        .iter()
        .find(|item| {
            matches!(item.action, Some(Action::Armoury(Edit::Vacancy(_))))
                && item.rect.contains(label.center())
        })
        .unwrap()
        .rect;
    let point = target.min + Vec2::splat(3.);
    game.cursor = Some(point);
    interaction::highlight(&game, &mut items, &ButtonInput::default());
    let item = items.iter().find(|i| i.rect == target).unwrap();
    assert_eq!(item.fill, CLEAR);
    assert_ne!(item.edge, CLEAR);
    let Some(Action::Armoury(edit)) = crate::hud::hit(&game, point) else {
        panic!("the full bay should be clickable");
    };
    let a = &mut game.armoury;
    a.change(edit).unwrap();
    assert!(a.pane == Pane::Browse);
    assert_eq!(a.muster.view.width, width);
    assert_eq!(a.category, "CMD");
    assert!(
        a.entries()
            .iter()
            .all(|entry| catalog().units[entry.unit].commander)
    );
    assert!(a.change(Edit::Add).is_err());
    assert_eq!(a.draft, draft);
    assert!(a.muster.vacancy.is_some());
    a.change(Edit::Formation(0)).unwrap();
    assert!(a.muster.vacancy.is_none());
}

#[test]
fn muster_shows_coloured_vacancies_and_updates_the_counts_on_edits() {
    let mut game = Game {
        room: Room::Editor,
        size: vec2(1200., 680.),
        armoury: empty(),
        ..default()
    };
    let check = |game: &Game, inf: usize, affordable: bool| {
        let items = crate::hud::layout(game);
        let area = game.armoury.muster_area();
        let legend = items
            .iter()
            .find(|i| i.content == format!("INF  {inf}"))
            .expect("infantry vacancies in the key");
        let label = if affordable { "+ INF" } else { "INF" };
        let bays = items
            .iter()
            .filter(|i| area.contains(i.rect.center()) && i.content == label);
        assert_eq!(bays.clone().count(), inf);
        assert!(
            bays.into_iter()
                .all(|i| i.ink == legend.ink && i.action.is_none())
        );
        assert!(
            items
                .iter()
                .any(|i| i.content.starts_with("TNK  ") && i.ink != legend.ink)
        );
    };
    check(&game, 1, false);
    game.armoury.change(Edit::New).unwrap();
    check(&game, 10, true);
    game.armoury.change(Edit::Add).unwrap();
    check(&game, 9, true);
    game.armoury.muster.settle();
    game.armoury.change(Edit::Cards).unwrap();
    check(&game, 9, true);
    game.armoury.change(Edit::Build).unwrap();
    let tank = CATEGORIES.iter().position(|&name| name == "TNK").unwrap();
    game.armoury.change(Edit::Category(tank)).unwrap();
    game.armoury.change(Edit::Replace).unwrap();
    check(&game, 10, true);
    assert!(
        crate::hud::layout(&game)
            .iter()
            .any(|i| i.content == "TNK  3")
    );
    game.armoury.muster.settle();
    game.armoury.change(Edit::Remove).unwrap();
    game.armoury.muster.settle();
    check(&game, 10, true);
    assert!(
        crate::hud::layout(&game)
            .iter()
            .any(|i| i.content == "TNK  4")
    );
}

#[test]
fn muster_zoom_clips_targets_and_reverses_to_the_overview() {
    let mut g = Game {
        room: Room::Editor,
        armoury: empty(),
        ..default()
    };
    let area = g.armoury.muster_area();
    let offset = (g.size * 0.5 - vec2(600., 340.)).round();
    let pointer = g.armoury.muster.formations()[0].rect(area).center() + offset;
    for _ in 0..10 {
        g.armoury.zoom_muster(g.size, pointer, g.wheel_factor(1.));
    }
    let mut visible = 0;
    for item in crate::hud::layout(&g) {
        if matches!(item.action, Some(Action::Armoury(Edit::Formation(_)))) {
            assert!(area.contains(item.rect.min - offset));
            assert!(area.contains(item.rect.max - offset));
            visible += 1;
        }
    }
    assert!((1..g.armoury.draft.cards.len()).contains(&visible));
    for _ in 0..10 {
        g.armoury.zoom_muster(g.size, pointer, g.wheel_factor(-1.));
    }
    assert_eq!(g.armoury.muster.view.projected_yard(area), area);
    assert!(!g.armoury.muster.view.zoomed());
}

#[test]
fn double_clicking_an_existing_muster_unit_adds_the_configured_transport() {
    let mut a = empty();
    a.change(Edit::New).unwrap();
    a.change(Edit::Add).unwrap();
    let row = a
        .division()
        .roster
        .iter()
        .position(|e| e.unit == a.choice.unit)
        .unwrap();
    let carrier = a.entry().transports[1];
    a.change(Edit::PickTransport(carrier)).unwrap();
    for time in [1., 1.1] {
        let edit = a.click(Edit::Choice(row), time);
        a.change(edit).unwrap();
    }
    assert_ne!(a.draft.cards[0].transport, Some(carrier));
    assert_eq!(a.draft.cards[1].transport, Some(carrier));
}

#[test]
fn roster_click_selects_a_matching_muster_card_and_reveals_it_at_the_current_zoom() {
    let mut a = empty();
    let draft = a.draft.clone();
    let roster = |unit| {
        Edit::Choice(
            catalog().divisions[draft.division]
                .roster
                .iter()
                .position(|e| e.unit == unit)
                .unwrap(),
        )
    };
    let area = a.muster_area();
    a.muster.view.zoom_at(area, area.max, 20.);
    let width = a.muster.view.width;
    assert_eq!(width, muster::MIN_WIDTH);
    let id = draft
        .cards
        .iter()
        .position(|card| card.veterancy > 0)
        .unwrap();
    a.change(roster(draft.cards[id].unit)).unwrap();
    assert_eq!(a.card, id);
    assert_eq!(a.choice, draft.cards[id]);
    assert_eq!(a.page, id / CARDS);
    assert_eq!(a.muster.view.width, width);
    assert!(
        area.contains(
            a.muster.formations()[id]
                .rect(a.muster.view.projected_yard(area))
                .center()
        )
    );

    let duplicate = draft
        .cards
        .iter()
        .rposition(|card| card.unit == draft.cards[0].unit)
        .unwrap();
    assert_ne!(duplicate, 0);
    let row = roster(draft.cards[0].unit);
    let Edit::Choice(index) = row else {
        unreachable!()
    };
    a.change(Edit::Candidate(index)).unwrap();
    assert_eq!(a.card, id);
    assert_eq!(a.choice.unit, draft.cards[0].unit);
    a.change(row).unwrap();
    assert_eq!(a.card, 0);
    a.change(Edit::Formation(duplicate)).unwrap();
    a.change(row).unwrap();
    assert_eq!(a.card, duplicate);
    assert_eq!(a.choice, draft.cards[duplicate]);
    let other = a
        .division()
        .roster
        .iter()
        .find(|entry| {
            catalog().units[entry.unit].capacity == 0
                && !draft.cards.iter().any(|card| card.unit == entry.unit)
        })
        .unwrap();
    a.change(roster(other.unit)).unwrap();
    assert_eq!(a.choice.unit, other.unit);
    assert_eq!(a.card, duplicate);
    assert_eq!(a.draft, draft);
}

#[test]
fn the_yard_tracks_only_accepted_edits_and_keeps_existing_groups() {
    let folder = tempfile::tempdir().unwrap();
    let mut a = Armoury::with_library(Library::load(Some(folder.path().join("decks.json"))));
    a.change(Edit::New).unwrap();
    let index = a
        .division()
        .roster
        .iter()
        .position(|e| e.unit == a.choice.unit)
        .unwrap();
    a.change(Edit::Choice(index)).unwrap();
    let carrier = a.entry().transports[1];
    a.change(Edit::Transport).unwrap();
    a.change(Edit::PickTransport(carrier)).unwrap();
    assert_eq!(a.muster_area().width(), 722.);
    assert!(a.muster.formations().is_empty());
    a.change(Edit::DropCard(index)).unwrap();
    let first = a.muster.formations()[0].clone();
    assert_eq!(first.card.transport, Some(carrier));
    assert!(first.arrival.is_some());
    a.change(Edit::Rank(1)).unwrap();
    assert_eq!(a.muster.formations(), std::slice::from_ref(&first));
    a.change(Edit::Replace).unwrap();
    assert_eq!(a.muster.formations()[0].center, first.center);
    assert_eq!(a.muster.formations()[0].card, a.choice);
    assert_eq!(a.muster.formations()[0].arrival, first.arrival);
    let limit = a.entry().max_cards;
    for _ in 1..limit {
        a.change(Edit::Add).unwrap();
    }
    let before = a.muster.formations().to_vec();
    assert!(a.change(Edit::Add).is_err());
    assert_eq!(a.muster.formations(), before);
    a.change(Edit::Formation(0)).unwrap();
    a.change(Edit::Remove).unwrap();
    assert_eq!(a.muster.formations(), &before[1..]);
    let end = a
        .muster
        .formations()
        .iter()
        .map(|bay| bay.duration() - bay.arrival.as_ref().unwrap().seconds)
        .fold(0., f32::max);
    a.muster.advance(end + 0.01);
    let parked = a.muster.formations().to_vec();
    assert!(parked.iter().all(|g| g.arrival.is_none()));
    a.change(Edit::Clone).unwrap();
    a.change(Edit::Save).unwrap();
    assert_eq!(a.muster.formations(), parked);
    while !a.draft.cards.is_empty() {
        a.change(Edit::Remove).unwrap();
    }
    assert!(a.muster.formations().is_empty());
    assert!(a.change(Edit::Save).is_err());
}

#[test]
fn every_armoury_tool_keeps_the_muster_visible_and_picks_the_exact_card() {
    let mut game = Game {
        room: Room::Editor,
        size: vec2(1280., 720.),
        armoury: empty(),
        ..default()
    };
    for size in [vec2(1265., 1545.), vec2(1920., 1080.), vec2(1280., 720.)] {
        game.size = size;
        let offset = (game.size * 0.5 - vec2(600., 340.)).round();
        for edit in [
            Edit::Build,
            Edit::Cards,
            Edit::Inspect,
            Edit::Analysis(true),
            Edit::Analysis(false),
            Edit::Weapons,
            Edit::Enlarge,
            Edit::Browse,
            Edit::Decks,
        ] {
            game.armoury.change(edit).unwrap();
            let layout = crate::hud::layout(&game);
            assert!(layout.iter().any(|i| i.content == "MUSTER"));
            let area = game.armoury.muster_area();
            assert!(area.width() >= 410.);
            let screen = Rect::from_corners(area.min + offset, area.max + offset);
            assert!(
                layout.iter().all(|i| i.fill == CLEAR
                    || i.rect.intersect(screen).area() == 0.
                    || i.rect.width() < 26.),
                "an opaque panel covers the yard"
            );
            for (index, formation) in game.armoury.muster.formations().iter().enumerate() {
                let center = formation.rect(area).center() + offset;
                assert!(
                    interaction::pick(&layout, center, false)
                        .is_some_and(|t| t.action == Action::Armoury(Edit::Formation(index)))
                );
            }
        }
    }
    let offset = (game.size * 0.5 - vec2(600., 340.)).round();
    game.armoury.change(Edit::Build).unwrap();
    let center = game.armoury.muster.formations()[19]
        .rect(game.armoury.muster_area())
        .center()
        + offset;
    assert!(deck_drop(&game, center));
    game.cursor = Some(center);
    let mut items = crate::hud::layout(&game);
    interaction::highlight(&game, &mut items, &ButtonInput::default());
    assert!(
        items
            .iter()
            .any(|i| i.action == Some(Action::Armoury(Edit::Formation(19)))
                && i.fill == CLEAR
                && i.edge != CLEAR)
    );
    game.armoury.change(Edit::Formation(19)).unwrap();
    assert_eq!(game.armoury.card, 19);
    assert_eq!(game.armoury.page, 1);
    assert_eq!(game.armoury.muster_area().width(), 722.);
    game.armoury.change(Edit::Focus).unwrap();
    assert_eq!(game.armoury.muster_focus(), Some(19));
    let mut keys = ButtonInput::default();
    keys.press(KeyCode::Escape);
    assert!(game.armoury.input(&keys, &game.settings.keys));
    assert!(game.armoury.muster_focus().is_none());
    game.armoury.change(Edit::Cards).unwrap();
    assert!(
        crate::hud::layout(&game)
            .iter()
            .any(|i| i.action == Some(Action::Armoury(Edit::Card(19))) && i.fill == SELECTED)
    );
}
