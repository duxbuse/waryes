use super::*;

fn action(items: &[Item], action: Action) -> &Item {
    items
        .iter()
        .find(|i| i.action == Some(action))
        .expect("missing action")
}

fn check_controls(g: &Game, items: &[Item]) {
    for item in items.iter().filter(|i| i.action.is_some()) {
        assert!(
            item.rect.min.cmpge(Vec2::ZERO).all() && item.rect.max.cmple(g.size).all(),
            "{} offscreen",
            item.content
        );
        assert!(
            hit(g, item.rect.center()) == item.action,
            "{} occluded",
            item.content
        );
    }
}

#[test]
fn menu_choices_keep_a_single_primary_action_and_clear_press_targets() {
    let mut g = Game::default();
    for size in [vec2(1280., 720.), vec2(1920., 1080.), vec2(1280., 1563.)] {
        g.size = size;
        for primary in [Action::Setup, Action::Launch(Room::Practice), Action::Vote] {
            let items = layout(&g);
            let controls: Vec<_> = items.iter().filter(|i| i.action.is_some()).collect();
            let gold: Vec<_> = controls.iter().filter(|i| i.fill == GOLD).collect();
            assert_eq!(gold.len(), 1);
            assert!(gold[0].action == Some(primary));
            for (n, control) in controls.iter().enumerate() {
                let rect = control.rect;
                assert!((30. ..=44.).contains(&rect.height()), "{}", control.content);
                assert!(rect.width() >= 30.);
                assert!(
                    controls[..n]
                        .iter()
                        .all(|earlier| earlier.rect.intersect(rect).area() == 0.)
                );
            }
            check_controls(&g, &items);
            match primary {
                Action::Setup => g.perform(Action::Setup),
                Action::Launch(_) => {
                    g.launch(Room::Practice);
                    g.view.state.phase = Phase::Finished;
                }
                _ => g.perform(Action::Leave),
            }
        }
    }
}

#[test]
fn update_menu_only_offers_actions_for_the_current_stage() {
    use crate::update::Status;
    let mut g = Game {
        size: vec2(1280., 720.),
        ..default()
    };
    for (state, label, next, dismiss) in [
        (Status::Idle, "Update", Some("Update"), None),
        (Status::Checking, "Checking", None, Some("Cancel")),
        (Status::Current, "Up to date", Some("Check again"), None),
        (
            Status::Available("0.5.2".into()),
            "v0.5.2",
            Some("Install"),
            Some("Later"),
        ),
        (Status::Downloading(47), "47%", None, Some("Cancel")),
        (
            Status::Ready("0.5.2".into()),
            "v0.5.2",
            Some("Restart & update"),
            Some("Discard"),
        ),
        (
            Status::Failed("GitHub unavailable"),
            "GitHub unavailable",
            Some("Retry"),
            None,
        ),
    ] {
        g.updater.show_for_test(state);
        let items = layout(&g);
        assert!(
            items.iter().any(|item| item.content.contains(label)),
            "{label}"
        );
        check_controls(&g, &items);
        for (action, expected) in [(Action::Update, next), (Action::CancelUpdate, dismiss)] {
            let button = items.iter().find(|item| item.action == Some(action));
            assert_eq!(button.is_some(), expected.is_some(), "{label}");
            if let Some(button) = button {
                assert!(button.content.contains(expected.unwrap()));
                assert!(button.rect.width() >= 30. && button.rect.height() >= 30.);
            }
        }
    }
    g.perform(Action::Setup);
    assert!(
        !layout(&g)
            .iter()
            .any(|item| matches!(item.action, Some(Action::Update | Action::CancelUpdate)))
    );
}

#[test]
fn multiplayer_setup_and_lobby_keep_each_seat_on_a_single_row() {
    let mut g = Game::default();
    g.perform(Action::Setup);
    for team in 0..2 {
        g.perform(Action::ToggleCpu(team, 0));
        g.perform(Action::ToggleFriend(team, 1));
    }
    for size in [vec2(1280., 720.), vec2(1920., 1080.), vec2(1280., 1563.)] {
        g.size = size;
        g.room = Room::Setup;
        g.view = isle_net::View::default();
        let items = layout(&g);
        check_controls(&g, &items);
        let deck = action(&items, Action::CpuDeck(0, 0, 1));
        assert!(deck.rect.width() >= 30. && deck.rect.height() <= 42.);
        // The two-line CPU cell includes a faction label and trimmed deck name.
        let name = &g.cpu_deck(g.extra[0][0].deck).name;
        let slot = items.iter().find(|i| i.content == short(name, 24)).unwrap();
        assert!(slot.rect.width() >= 167.);
        // Exercise the real lobby layout without opening a network session.
        g.room = Room::Lan;
        g.view.can_deploy = false;
        g.view.host_lobby = true;
        g.view.invites = g
            .invited_seats()
            .into_iter()
            .map(|(seat, _, _)| (seat, String::new()))
            .collect();
        g.view.present = vec![0];
        g.view.lobby = Some(isle_net::Lobby {
            map: 0,
            me: 0,
            seats: (0..6)
                .map(|id| isle_net::LobbySeat {
                    team: usize::from(matches!(id, 1 | 4 | 5)),
                    cpu: matches!(id, 1 | 2 | 4),
                    present: id == 0,
                })
                .collect(),
        });
        let roster = layout(&g);
        check_controls(&g, &roster);
        assert!(
            roster
                .iter()
                .any(|i| i.content.starts_with("You  /") && i.rect.height() <= 42.)
        );
        assert!(!roster.iter().any(|i| i.action == Some(Action::Copy(1))));
        action(&roster, Action::Copy(3));
        action(&roster, Action::Copy(5));
        g.view.present = vec![0, 3, 5];
        g.view.invites.clear();
        for (id, seat) in g.view.lobby.as_mut().unwrap().seats.iter_mut().enumerate() {
            seat.present = g.view.present.contains(&id);
        }
        g.view.host_lobby = true;
        g.view.can_deploy = true;
        let ready = layout(&g);
        check_controls(&g, &ready);
        action(&ready, Action::OpenDeployment);
        action(&ready, Action::AddBot(1));
        action(&ready, Action::SwitchTeam);
        let original = g.project(g.map().zones[0].pos);
        g.view.lobby.as_mut().unwrap().me = 3;
        g.view.host_lobby = false;
        g.view.can_deploy = false;
        g.room = Room::Guest;
        let guest = layout(&g);
        check_controls(&g, &guest);
        assert_eq!(g.project(g.map().zones[0].pos), original);
        assert!(guest.iter().any(|i| i.content == "Team roster"));
        assert!(guest.iter().all(|i| !matches!(
            i.action,
            Some(Action::AddBot(_) | Action::Board(_) | Action::OpenDeployment)
        )));
        action(&guest, Action::DeckMenu(0));
        for rows in [&ready, &guest] {
            let button = action(rows, Action::SwitchTeam);
            assert_eq!(
                rows.iter()
                    .filter(|i| i.action == Some(Action::SwitchTeam))
                    .count(),
                1
            );
            let me = rows
                .iter()
                .find(|i| i.content.starts_with("You  /"))
                .unwrap();
            assert_eq!(button.rect.min.y, me.rect.min.y);
        }
        assert!(
            ready
                .iter()
                .all(|i| !matches!(i.action, Some(Action::Copy(_))))
        );
    }
}

#[test]
fn tall_setup_keeps_the_controls_and_briefing_next_to_the_map() {
    let mut g = Game {
        room: Room::Setup,
        size: vec2(1280., 1563.),
        ..Game::default()
    };
    for id in 0..maps::COUNT {
        g.perform(Action::Board(id));
        let items = layout(&g);
        let toolbar = action(&items, Action::Join).rect;
        let description = items
            .iter()
            .find(|i| i.content == g.map().description)
            .unwrap()
            .rect;
        let half = g.map().size * 0.5;
        let north = g.project([0., -half]).y;
        let south = g.project([0., half]).y;
        assert!((0. ..120.).contains(&(north - toolbar.max.y)));
        assert!((0. ..160.).contains(&(description.min.y - south)));
    }
}

#[test]
fn home_setup_and_deployment_explain_enter() {
    let mut g = Game::default();
    for size in [vec2(1280., 720.), vec2(1280., 1563.)] {
        g.size = size;
        let home = layout(&g);
        assert!(action(&home, Action::Setup).content.contains("Enter"));
        assert!(action(&home, Action::Setup).content.contains("Play"));
        assert!(home.iter().all(|i| !i.content.contains(g.map().name)
            && !i.content.contains(&g.chosen().name)));
        assert!(
            !home
                .iter()
                .any(|i| matches!(i.action, Some(Action::Launch(_))))
        );
        check_controls(&g, &home);
        g.perform(Action::Setup);
        let setup = layout(&g);
        assert!(
            action(&setup, Action::Board(g.map_id()))
                .content
                .contains(g.map().name)
        );
        assert!(
            action(&setup, Action::DeckMenu(0))
                .content
                .contains(&g.chosen().name)
        );
        assert!(
            action(&setup, Action::Launch(Room::Practice))
                .content
                .contains("Enter")
        );
        assert!(setup.iter().all(|i| !i.content.contains("Seat 1")
            && !i.content.contains("Host on LAN")
            && !i.content.contains("Host online")));
        action(&setup, Action::SwitchTeam);
        check_controls(&g, &setup);
        g.launch(Room::Practice);
        let empty = layout(&g);
        assert!(action(&empty, Action::Vote).content.contains("Start empty"));
        assert!(
            action(&empty, Action::Starter)
                .content
                .contains("Deploy starter")
        );
        g.perform(Action::Starter);
        let deployed = layout(&g);
        let start = action(&deployed, Action::Vote);
        assert!(start.content.contains("Enter") && !start.content.contains("starter"));
        assert!(hit(&g, start.rect.center()) == Some(Action::Vote));
        g.perform(Action::Leave);
    }
}

#[test]
fn setup_previews_match_every_flag_alongside_the_permanent_roster() {
    let mut g = Game::default();
    g.perform(Action::Setup);
    assert!(layout(&g).iter().any(|i| i.content == "Team roster"));
    for size in [vec2(1280., 720.), vec2(1720., 720.), vec2(1280., 1563.)] {
        g.size = size;
        for id in 0..maps::COUNT {
            g.perform(Action::Board(id));
            let items = layout(&g);
            let toolbar = action(&items, Action::Join).rect;
            let briefing = items
                .iter()
                .find(|i| i.content == g.map().description)
                .unwrap()
                .rect;
            let mut labels: Vec<Rect> = vec![];
            for zone in &g.map().zones {
                let flag = items
                    .iter()
                    .find(|i| {
                        i.content.contains(zone.name)
                            && i.content.contains(&format!("+{}", zone.points))
                    })
                    .unwrap_or_else(|| panic!("missing {}", zone.name));
                let position = g.project(zone.pos);
                assert!(g.field_rect().contains(position) && flag.rect.contains(position));
                assert!(flag.rect.min.y >= toolbar.max.y && flag.rect.max.y <= briefing.min.y);
                assert!(
                    labels.iter().all(|r| r.intersect(flag.rect).area() == 0.),
                    "{} overlaps",
                    zone.name
                );
                labels.push(flag.rect);
            }
            let roster = action(&items, Action::ToggleCpu(1, 3)).rect;
            for label in labels {
                assert!(label.min.x > roster.max.x, "flag hidden by roster");
            }
            assert!(items.iter().any(|i| i.content == "SDF" && i.ink == GREEN));
        }
    }
    g.perform(Action::ToggleFriend(0, 0));
    let host = layout(&g);
    assert!(
        action(&host, Action::Launch(Room::Online))
            .content
            .contains("Enter")
    );
    // Inviting a team-mate keeps the opposing CPU configurable.
    action(&host, Action::Difficulty);
    g.perform(Action::PrimaryFriend);
    let host = layout(&g);
    assert!(
        host.iter()
            .all(|i| !matches!(i.action, Some(Action::DeckMenu(1) | Action::Difficulty)))
    );
}

#[test]
fn result_identifies_my_side_after_swaps_and_respects_server_winner() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    for (round, winner, title) in [
        (1, Some(1), "Defeat"),
        (2, Some(1), "Victory"),
        (2, None, "Draw"),
    ] {
        let state = &mut g.view.state;
        state.round = round;
        state.phase = Phase::Finished;
        state.winner = winner;
        state.scores = [101, 54];
        state.kills = [3, 7];
        state.tick = 2756 * HZ;
        g.history.first_contest = Some(557);
        let items = layout(&g);
        assert!(items.iter().any(|i| i.content == title));
        assert!(items.iter().any(|i| i.content.contains("45:56")));
        assert!(items.iter().any(|i| i.content.contains("09:17")));
        assert!(
            items
                .iter()
                .any(|i| i.content.contains("YOU") && i.content.contains(SIDE[g.team()]))
        );
        assert!(
            items
                .iter()
                .all(|i| i.minimap.is_none() && !i.content.contains("Plan wave"))
        );
        for (side, losses) in ["Units lost  7", "Units lost  3"].iter().enumerate() {
            let score = items
                .iter()
                .find(|i| i.content == g.state().scores[side].to_string())
                .unwrap();
            let loss = items.iter().find(|i| i.content.contains(losses)).unwrap();
            assert_eq!(score.rect.center().x, loss.rect.center().x);
        }
        check_controls(&g, &items);
        assert!(
            action(&items, Action::Vote)
                .content
                .contains(SIDE[1 - g.team()])
        );
    }
    g.view.state.ready[0] = true;
    assert!(layout(&g).iter().all(|i| i.action != Some(Action::Vote)));
}

#[test]
fn disconnected_without_frames_has_no_dead_replay_or_rematch_actions() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.view.state.phase = Phase::Playing;
    g.view.connected = false;
    let items = layout(&g);
    assert!(
        items
            .iter()
            .all(|i| !matches!(i.action, Some(Action::Replay | Action::Vote)))
    );
    action(&items, Action::Leave);
    g.history(0.);
    g.view.state.tick = 17 * HZ;
    g.history(0.);
    action(&layout(&g), Action::Replay);
}

#[test]
fn replay_shows_recorded_duration_and_the_speed_control_separately() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    g.history(0.);
    g.view.state.tick = 75 * HZ;
    g.history(0.);
    g.view.connected = false;
    g.perform(Action::Replay);
    let items = layout(&g);
    assert!(
        items.iter().any(|i| i.action.is_none()
            && i.content.contains("00:00")
            && i.content.contains("01:15"))
    );
    assert!(action(&items, Action::Speed).content.contains("4×"));
    let exit = action(&items, Action::EndReplay);
    let forward = action(&items, Action::Seek(10));
    assert!(exit.rect.min.x > forward.rect.max.x);
    assert!(
        exit.rect.width() > forward.rect.width(),
        "Allow for the Esc hint"
    );
    g.cursor = Some(action(&items, Action::Scrub).rect.max);
    g.perform(Action::Scrub);
    g.history(1.);
    assert!(
        action(&layout(&g), Action::Pause)
            .content
            .contains("Restart")
    );
    g.perform(Action::EndReplay);
    action(&layout(&g), Action::Leave);
}

#[test]
fn starting_with_only_aircraft_keeps_the_airwing_without_buying_ground_units() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    let card = g
        .deck()
        .cards
        .iter()
        .position(|c| catalog().units[c.unit].category == "AIR")
        .unwrap();
    g.perform(Action::Card(card));
    assert_eq!(g.state().hangar.len(), 1);
    g.perform(Action::Airwing);
    let items = layout(&g);
    assert!(
        action(&items, Action::Vote)
            .content
            .contains("Start battle")
    );
    let credits = g.state().credits[g.team()];
    g.perform(Action::Vote);
    assert_eq!(g.state().phase, Phase::Playing);
    assert_eq!(g.state().hangar.len(), 1);
    assert_eq!(g.state().credits[g.team()], credits);
    assert!(g.state().units.iter().all(|u| u.owner != g.team()));
}

#[test]
fn pending_deployment_can_reset_but_cannot_queue_a_second_starter() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    let empty = layout(&g);
    assert!(!empty.iter().any(|i| i.action == Some(Action::Reset)));
    g.selecting = Some(g.state().next_id);
    let pending = layout(&g);
    assert!(!pending.iter().any(|i| i.action == Some(Action::Starter)));
    action(&pending, Action::Reset);
}

#[test]
fn rematch_count_includes_guests_and_excludes_cpu_allies() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    let mut s = crate::State::default();
    assert!(s.add_cpu(0, catalog().starters[0].clone(), 1));
    assert!(s.add_guest(1, catalog().starters[4].clone()));
    s.phase = Phase::Finished;
    s.ready[0] = true;
    s.cpu[1].ready = true;
    g.view.state = s.for_seat(0);
    assert!(layout(&g).iter().any(|i| i.content.contains("2 / 3")));
}

#[test]
fn setup_dropdown_lists_the_player_and_opponent_decks_and_preserves_the_roster() {
    let mut g = Game::default();
    g.perform(Action::Setup);
    let setup = layout(&g);
    let row = action(&setup, Action::PrimaryFriend).rect;
    for control in [Action::DeckMenu(1), Action::Difficulty] {
        let rect = action(&setup, control).rect;
        assert_eq!(rect.center().y, row.center().y);
        assert!(rect.min.x >= action(&setup, Action::ToggleCpu(1, 0)).rect.min.x);
        assert!(hit(&g, rect.center()) == Some(control));
    }
    g.perform(Action::Difficulty);
    for side in 0..2 {
        g.perform(Action::DeckMenu(side));
        let items = layout(&g);
        check_controls(&g, &items);
        for id in 0..g.armoury.decks().len().min(10) {
            action(&items, Action::DeckPick(side, id));
        }
        g.perform(Action::DeckPick(side, 3));
        assert_eq!(
            if side == 0 {
                g.armoury.selected
            } else {
                g.opponent
            },
            3
        );
        assert!(g.deck_menu.is_none());
        assert!(layout(&g).iter().any(|i| i.content == "Team roster"));
    }
    // Cycling our deck back to the CPU's division must leave its selection alone.
    g.perform(Action::Deck(1));
    g.perform(Action::Deck(-1));
    g.perform(Action::Launch(Room::Practice));
    let state = g.sim.as_ref().unwrap();
    assert_eq!(state.decks[1], g.armoury.decks()[3]);
    assert_eq!(state.difficulty, 2);
}

#[test]
fn setup_switch_leaves_other_rows_in_place_and_disallows_empty_or_full_sides() {
    let mut g = Game::default();
    g.perform(Action::Setup);
    g.perform(Action::SwitchTeam);
    let empty = layout(&g);
    check_controls(&g, &empty);
    assert_eq!(g.lobby_team(), 1);
    assert_eq!(g.team_size(0), 0);
    assert_eq!(g.team_size(1), 2);
    assert!(
        empty
            .iter()
            .all(|i| i.action != Some(Action::Launch(Room::Practice)))
    );
    g.launch(Room::Practice);
    assert!(g.room == Room::Setup);
    for i in 0..5 {
        g.perform(Action::ToggleCpu(0, i));
    }
    let full = layout(&g);
    check_controls(&g, &full);
    assert_eq!(g.team_size(0), 5);
    assert!(full.iter().all(|i| i.action != Some(Action::SwitchTeam)));
    g.perform(Action::SwitchTeam);
    assert_eq!(g.lobby_team(), 1);
    g.perform(Action::ToggleCpu(0, 0));
    g.perform(Action::SwitchTeam);
    let restored = layout(&g);
    check_controls(&g, &restored);
    action(&restored, Action::ToggleCpu(0, 4));
    assert_eq!(g.team_size(0), 5);
    assert_eq!(g.team_size(1), 1);
}
