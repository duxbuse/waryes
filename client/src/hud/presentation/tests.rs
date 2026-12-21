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
fn multiplayer_setup_and_lobby_keep_each_seat_on_a_single_row() {
    let mut g = Game::default();
    g.perform(Action::Setup);
    g.perform(Action::Teams);
    for team in 0..2 {
        g.perform(Action::ToggleCpu(team, 0));
        g.perform(Action::ToggleFriend(team, 1));
    }
    for size in [vec2(1280., 720.), vec2(1920., 1080.), vec2(1280., 1563.)] {
        g.size = size;
        g.room = Room::Setup;
        let items = layout(&g);
        check_controls(&g, &items);
        let deck = action(&items, Action::CpuDeck(0, 0, 1));
        assert!(deck.rect.width() >= 30. && deck.rect.height() <= 42.);
        // The longest starter needs at least 167 px at the roster type size.
        let name = &g.cpu_deck(g.extra[0][0].deck).name;
        let slot = items.iter().find(|i| i.content == *name).unwrap();
        assert!(slot.rect.width() >= 167.);
        // Exercise the real lobby layout without opening a network session.
        g.room = Room::Lan;
        g.view.invites = g
            .invited_seats()
            .into_iter()
            .map(|(seat, _, _)| (seat, String::new()))
            .collect();
        g.view.present = vec![0, 1];
        let roster = layout(&g);
        check_controls(&g, &roster);
        assert!(
            roster
                .iter()
                .any(|i| i.content == "Host · You" && i.rect.height() <= 42.)
        );
        assert!(!roster.iter().any(|i| i.action == Some(Action::Copy(1))));
        action(&roster, Action::Copy(3));
        action(&roster, Action::Copy(5));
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
        let toolbar = action(&items, Action::Teams).rect;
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
        check_controls(&g, &home);
        g.perform(Action::Setup);
        let setup = layout(&g);
        assert!(
            action(&setup, Action::Launch(Room::Practice))
                .content
                .contains("Enter")
        );
        check_controls(&g, &setup);
        g.launch(Room::Practice);
        let empty = layout(&g);
        assert!(action(&empty, Action::Vote).content.contains("starter"));
        g.perform(Action::Starter);
        let deployed = layout(&g);
        let start = action(&deployed, Action::Vote);
        assert!(start.content.contains("Enter") && !start.content.contains("starter"));
        assert!(hit(&g, start.rect.center()) == Some(Action::Vote));
        g.perform(Action::Leave);
    }
}

#[test]
fn setup_previews_match_every_flag_and_clear_for_team_editing() {
    let mut g = Game::default();
    g.perform(Action::Setup);
    for size in [vec2(1280., 720.), vec2(1720., 720.), vec2(1280., 1563.)] {
        g.size = size;
        for id in 0..maps::COUNT {
            g.perform(Action::Board(id));
            let items = layout(&g);
            let mut labels: Vec<Rect> = vec![];
            for zone in &g.map().zones {
                let flag = items
                    .iter()
                    .find(|i| {
                        i.content.contains(zone.name)
                            && i.content.contains(&format!("+{}", zone.points))
                    })
                    .unwrap_or_else(|| panic!("missing {}", zone.name));
                assert!(flag.rect.contains(g.project(zone.pos)));
                assert!(
                    labels.iter().all(|r| r.intersect(flag.rect).area() == 0.),
                    "{} overlaps",
                    zone.name
                );
                labels.push(flag.rect);
            }
            g.perform(Action::Teams);
            assert!(
                !layout(&g)
                    .iter()
                    .any(|i| i.content.contains(g.map().zones[0].name))
            );
            g.perform(Action::Teams);
        }
    }
    g.perform(Action::ToggleFriend(0, 0));
    let host = layout(&g);
    assert!(
        action(&host, Action::Launch(Room::Online))
            .content
            .contains("Enter")
    );
    assert!(
        host.iter()
            .all(|i| !matches!(i.action, Some(Action::Opponent(_) | Action::Difficulty)))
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
