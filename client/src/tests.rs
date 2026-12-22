use super::*;

#[test]
fn drawing_twice_does_not_rebuild_local_view_but_same_tick_orders_still_apply() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Starter);
    let first = g.view.state.units.as_ptr();
    g.sync_frame();
    assert_eq!(g.view.state.units.as_ptr(), first);
    g.perform(Action::Vote);
    assert_eq!(g.view.state.phase, Phase::Playing);
    g.sim.as_mut().unwrap().step();
    g.sync_frame();
    assert_eq!(g.view.state.tick, 1);
}
#[test]
fn deployment_starter_is_selected_and_private() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Starter);
    assert!(!g.selected.is_empty());
    assert!(g.state().units.iter().all(|u| u.team == 0));
    assert!(g.state().credits[0] >= 100 && g.state().credits[0] < 1500);
    g.target(g.map().zones[0].pos, false, None);
    assert!(
        g.state()
            .units
            .iter()
            .any(|u| !u.path.is_empty() || !u.orders.is_empty())
    );
    g.perform(Action::Vote);
    assert_eq!(g.state().phase, Phase::Playing);
    g.perform(Action::Forfeit);
    assert_eq!(g.state().phase, Phase::Finished);
    g.perform(Action::Vote);
    assert_eq!(g.state().phase, Phase::Lobby);
    assert!(g.selected.is_empty());
    assert!(g.state().units.is_empty());
    assert_eq!(g.team(), 1);
}

#[test]
fn every_board_projects_and_picks_objectives() {
    let mut g = Game {
        room: Room::Practice,
        ..Default::default()
    };
    for id in 0..maps::COUNT {
        g.view.state.map_id = id;
        for zone in &g.map().zones {
            let back = Vec2::from(g.ground(g.project(zone.pos)));
            assert!(back.distance(zone.pos.into()) < g.map().size * 0.005);
        }
    }
}

#[test]
fn first_wave_matches_the_original_heavy_armour_budget() {
    use isle_rules::INCOME_TICKS;
    let mut g = Game::default();
    g.armoury.selected = g
        .armoury
        .decks()
        .iter()
        .position(|d| d.id == "starter_sdf_212th_heavy_armor")
        .unwrap();
    g.launch(Room::Practice);
    let card = |id: &str| {
        g.deck()
            .cards
            .iter()
            .position(|c| catalog().units[c.unit].id == id)
            .unwrap()
    };
    let heavy = card("sdf_behemoth");
    let infantry = card("sdf_trooper");
    for (i, card) in [heavy, heavy, heavy, infantry, infantry, infantry]
        .into_iter()
        .enumerate()
    {
        let site = (0..80)
            .map(|v| [-0.44 + v as f32 * 0.0008, -0.3 + 0.09 * i as f32].map(|k| k * g.map().size))
            .find(|p| g.state().deployable(0, card, *p))
            .unwrap();
        g.perform(Action::Card(card));
        g.target(site, false, None);
    }
    assert_eq!(g.state().credits[0], 30);
    g.perform(Action::Vote);
    let pos = g.map().zones[0].pos;
    g.perform(Action::Card(infantry));
    assert!(!g.placing());
    let s = g.sim.as_mut().unwrap();
    s.tick = INCOME_TICKS - 1;
    s.step();
    g.sync();
    for _ in 0..2 {
        g.perform(Action::Card(infantry));
        g.target(pos, false, None);
    }
    assert_eq!(g.state().credits[0], 150);
    g.perform(Action::Card(infantry));
    g.target(pos, false, None);
    assert_eq!(g.available(infantry), 6);
    assert_eq!(g.state().credits[0], 110);
}

#[test]
fn rematch_clears_control_groups_and_replay() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Starter);
    g.groups[2] = g.selected.clone();
    g.perform(Action::Vote);
    g.history(0.);
    g.perform(Action::Menu);
    g.perform(Action::Settings);
    g.options = false;
    assert!(g.confirm && !g.selected.is_empty());
    g.perform(Action::Forfeit);
    g.history(0.);
    g.perform(Action::Replay);
    assert_eq!(g.state().phase, Phase::Playing);
    assert!(!g.state().units.is_empty());
    g.perform(Action::Seek(1));
    assert_eq!(g.state().phase, Phase::Finished);
    g.perform(Action::Vote);
    assert!(g.history.cursor.is_some(), "replay must ignore votes");
    g.perform(Action::EndReplay);
    g.perform(Action::Vote);
    assert!(g.history.frames.is_empty() && g.groups[2].is_empty());
}

#[test]
fn full_teams_never_select_allied_computers() {
    let mut g = Game::default();
    g.perform(Action::Setup);
    for team in 0..2 {
        for n in 0..4 {
            g.perform(Action::ToggleCpu(team, n));
        }
    }
    g.perform(Action::CpuLevel(0, 2));
    g.perform(Action::Launch(Room::Practice));
    assert!(g.field_open(), "{}", g.notice);
    assert_eq!(g.state().cpu.len(), 8);
    let ally = g
        .state()
        .units
        .iter()
        .find(|u| u.owner >= 2 && u.team == g.team())
        .unwrap()
        .id;
    g.perform(Action::Select(ally));
    assert!(g.selected.is_empty());
    assert_eq!(g.state().cpu[2].difficulty, 2);
    assert_eq!(g.state().credits[0], 1500);
    g.perform(Action::Starter);
    g.perform(Action::All);
    assert!(!g.selected.is_empty());
    assert!(g.selected.iter().all(|&id| g.unit(id).unwrap().owner == 0));
    g.perform(Action::Reset);
    assert!(g.unit(ally).is_some());
    g.perform(Action::Vote);
    assert_eq!(g.state().phase, Phase::Playing);
    g.perform(Action::Forfeit);
    g.perform(Action::Vote);
    assert_eq!(g.state().cpu.len(), 8);
    assert_eq!(g.team(), 1);
}

#[test]
fn replay_samples_each_second_and_only_records_visible_contacts() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    let visible = g
        .state()
        .units
        .iter()
        .filter(|u| u.mounted.is_none())
        .count();
    g.history(0.);
    g.sim.as_mut().unwrap().tick = HZ;
    g.sim.as_mut().unwrap().kills = [1, 0];
    g.sync();
    g.history(0.);
    assert_eq!(g.history.frames.len(), 2);
    g.perform(Action::Forfeit);
    g.history(0.);
    g.perform(Action::Replay);
    assert_eq!(g.state().units.len(), visible);
    assert!(
        g.state()
            .units
            .iter()
            .all(|u| u.orders.is_empty() && u.path.is_empty())
    );
    assert_eq!(g.state().tick, 0);
    assert_eq!(g.state().kills, [0, 0]);
    assert_eq!(g.state().winner, None);
    g.history(0.26);
    assert_eq!(g.state().kills, [1, 0]);
    assert_eq!(g.state().tick, HZ);
}

#[test]
fn all_objectives_fit_the_setup_preview_clear_of_buttons() {
    let mut g = Game {
        room: Room::Setup,
        ..Game::default()
    };
    for i in 0..maps::COUNT {
        g.perform(Action::Board(i));
        for zone in &g.map().zones {
            let p = g.project(zone.pos);
            assert!(
                p.y > 76. && p.y < g.size.y - 130. && p.x > 455. && p.x < g.size.x - 30.,
                "{:?} {p:?}",
                zone.name
            );
        }
    }
}

#[test]
fn team_invites_follow_real_human_slots_across_mixed_rosters() {
    let mut g = Game::default();
    g.perform(Action::Setup);
    g.perform(Action::ToggleCpu(0, 0));
    g.perform(Action::ToggleFriend(0, 3));
    g.perform(Action::ToggleFriend(1, 2));
    assert_eq!(g.invited_seats(), vec![(3, 0, 5), (4, 1, 4)]);
    g.perform(Action::ToggleFriend(1, 2));
    assert_eq!(g.invited_seats(), vec![(3, 0, 5)]);
    g.perform(Action::Launch(Room::Practice));
    assert!(
        g.room == Room::Setup,
        "Hosting required when a human slot is open"
    );
}

#[test]
fn infantry_defenses_remain_targetable_and_replays_never_show_future_buildings() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    g.history(0.);
    let p = g.map().zones[0].pos;
    let s = g.sim.as_mut().unwrap();
    let index = s.buildings.len();
    s.defenses.push(isle_rules::Defense {
        pos: p,
        heading: 0.,
        heavy: false,
    });
    s.buildings.push(85.);
    s.units
        .iter_mut()
        .find(|u| u.owner == 0 && u.present())
        .unwrap()
        .pos = p;
    s.tick = 2 * HZ;
    g.sync();
    assert_eq!(
        g.building_target(g.ground(g.project(p) + vec2(6., 1.))),
        Some(index)
    );
    g.history(0.);
    g.perform(Action::Forfeit);
    g.history(0.);
    g.perform(Action::Replay);
    assert!(g.state().defenses.is_empty());
    g.perform(Action::Seek(1));
    assert!(g.state().defenses.is_empty(), "the second sample is at 2 s");
    g.perform(Action::Seek(1));
    assert_eq!(g.state().defenses.len(), 1);
}

#[test]
fn tall_window_does_not_offer_scenery_as_commandable_ground() {
    let mut g = Game {
        board: 3,
        size: vec2(1280., 1280. * 1545. / 1265.),
        ..Default::default()
    };
    g.launch(Room::Practice);
    g.perform(Action::ResetView);
    let mut total = 0;
    let mut outside = 0;
    let mut water = 0;
    for y in (0..g.size.y as u32).step_by(3) {
        for x in (0..g.size.x as u32).step_by(3) {
            let p = vec2(x as f32, y as f32);
            if hud::panel_at(&g, p) {
                continue;
            }
            total += 1;
            let v = g.ground(p);
            if v.iter().any(|q| q.abs() > g.map().size * 0.5) {
                outside += 1;
            } else if !g.map().walkable(v) {
                water += 1;
            }
        }
    }
    println!(
        "Bleak Sound · tall window   sample {total}   outside {outside}   water {water}   ground {}",
        total - outside - water
    );
    assert!(outside * 10 < total);
}

#[test]
fn whole_map_is_visible_at_home_and_the_camera_cannot_drift_away() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    for board in 0..maps::COUNT {
        g.view.state.map_id = board;
        for size in [
            vec2(1280., 720.),
            vec2(1280., 1563.),
            vec2(1900., 720.),
            vec2(1280., 1060.),
        ] {
            g.size = size;
            g.perform(Action::ResetView);
            for i in -50..=50 {
                for (x, z) in [(i, -50), (i, 50), (-50, i), (50, i)] {
                    let cursor = g.project([x as f32 / g.scale(), z as f32 / g.scale()]);
                    assert!(!hud::panel_at(&g, cursor), "board {board}, {size} {cursor}");
                }
            }
            let start = g.center();
            g.perform(Action::Focus([0.49 * g.map().size, -0.49 * g.map().size]));
            g.perform(Action::Zoom(0.01));
            assert!(g.center().distance(start) < 0.1);
        }
    }
}

#[test]
fn tall_view_keeps_the_cards_and_commands_below_the_terrain() {
    let mut g = Game {
        size: vec2(1280., 1563.),
        ..Default::default()
    };
    g.launch(Room::Practice);
    for stage in 0..4 {
        match stage {
            1 => g.perform(Action::Starter),
            2 => g.perform(Action::Vote),
            3 => g.perform(Action::Roster),
            _ => {}
        }
        let items = hud::layout(&g);
        let buttons: Vec<_> = items
            .iter()
            .filter(|i| {
                i.action
                    .is_some_and(|a| !matches!(a, Action::Target(_) | Action::Select(_)))
            })
            .collect();
        assert!(
            buttons
                .iter()
                .any(|i| matches!(i.action, Some(Action::Card(_))))
        );
        for (n, button) in buttons.iter().enumerate() {
            assert!(
                button.rect.min.y >= g.map_viewport().max.y || button.rect.max.y <= 72.,
                "{:?}",
                button.rect
            );
            assert!(button.rect.max.cmple(g.size).all());
            for other in &buttons[n + 1..] {
                assert_eq!(
                    button.rect.intersect(other.rect).area(),
                    0.,
                    "{:?} {:?}",
                    button.rect,
                    other.rect
                );
            }
        }
    }
}

#[test]
fn setup_preview_clears_the_host_buttons_and_map_description() {
    let mut g = Game {
        room: Room::Setup,
        ..Default::default()
    };
    for id in 0..maps::COUNT {
        g.board = id;
        for i in -50..=50 {
            for z in [-50, 50] {
                let p = g.project([i as f32 / g.scale(), z as f32 / g.scale()]);
                assert!(
                    p.y >= 65. && p.y <= g.size.y - 120.,
                    "preview for {id} clipped at {p}"
                );
            }
        }
    }
}

#[test]
fn minimap_and_orders_distinguish_the_fjord_from_a_bridge() {
    let mut g = Game {
        board: 3,
        ..Default::default()
    };
    g.launch(Room::Practice);
    g.perform(Action::Starter);
    g.selected.retain(|&id| {
        g.view
            .state
            .units
            .iter()
            .any(|u| u.id == id && catalog().units[u.kind].category == "TNK")
    });
    assert!(!g.selected.is_empty());
    let fjord = g.atlas_position(0., 7.);
    let bridge = g.atlas_position(0., -4.);
    assert!(!g.map().walkable(fjord));
    assert!(g.map().walkable(bridge));
    g.target(fjord, false, None);
    assert!(g.notice.contains("Open water"));
    g.target(bridge, false, None);
    assert!(
        g.selected
            .iter()
            .all(|&id| !g.unit(id).unwrap().orders.is_empty())
    );
    g.target(g.atlas_position(51., 0.), false, None);
    assert!(g.notice.contains("Outside"));
}

#[test]
fn edge_focus_keeps_the_clicked_land_inside_the_view_at_top_zoom() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    for size in [vec2(1280., 720.), vec2(1280., 1563.), vec2(1280., 1090.)] {
        g.size = size;
        for id in 0..maps::COUNT {
            g.view.state.map_id = id;
            for zoom in [1., 1.01, 2.2, 10., g.max_zoom()] {
                g.zoom = zoom;
                for i in -50..=50 {
                    for z in [-50, 50] {
                        let p = [i as f32 / g.scale(), z as f32 / g.scale()];
                        g.focus_point(p);
                        assert!(
                            g.field_rect().contains(g.project(p)),
                            "{id} {zoom}× {p:?} projects to {}",
                            g.project(p)
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn deployment_starts_locally_and_zoom_reaches_a_single_street() {
    for board in 0..maps::COUNT {
        for size in [vec2(1280., 720.), vec2(1280., 1563.)] {
            let mut g = Game {
                board,
                size,
                ..Default::default()
            };
            g.launch(Room::Practice);
            let width = |g: &Game| g.span() / g.size.x / g.scale() * g.field_rect().width();
            assert!((width(&g) - 7111.).abs() < 2., "{} m across", width(&g));
            let gate = g.project(g.map().entries[g.team()][1]);
            assert!(g.map_viewport().contains(gate) && !hud::panel_at(&g, gate));
            let grid = g.grid_metres() / g.metres_per_pixel();
            assert!((47.9..=120.1).contains(&grid));
            g.perform(Action::Zoom(1000.));
            assert!((width(&g) - 120.).abs() < 1.);
            g.perform(Action::ResetView);
            assert!(width(&g) > g.map().size);
        }
    }
}

#[test]
fn menu_frames_a_landmark_and_inspect_finds_the_selected_unit() {
    let mut g = Game::default();
    assert!((150.0..400.0).contains(&(g.span() / g.scale())));
    g.launch(Room::Practice);
    g.perform(Action::Starter);
    let id = g.selected[0];
    g.perform(Action::Select(id));
    g.perform(Action::ResetView);
    g.perform(Action::Inspect);
    let p = g.unit(id).unwrap().pos;
    assert!(g.project(p).distance(g.field_rect().center()) < 1.);
    assert!((g.metres_per_pixel() * g.field_rect().width() - 480.).abs() < 0.1);
}

#[test]
fn street_view_picks_the_rendered_surface_on_each_ridge() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    for board in 0..maps::COUNT {
        g.view.state.map_id = board;
        g.zoom = g.max_zoom();
        for site in &g.map().buildings {
            let target = Vec2::from(site.pos) + vec2(68., -41.);
            g.focus_point(target.to_array());
            let screen = g.project(target.into());
            let back = Vec2::from(g.ground(screen));
            assert!(
                target.distance(back) < 0.15,
                "{} {:?} -> {:?}",
                g.map().name,
                target,
                back
            );
        }
    }
}

#[test]
fn street_clicks_leave_district_occupancy_for_the_building_itself() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.zoom = g.zoom_for_width(550.);
    let id = g
        .map()
        .buildings
        .iter()
        .position(|b| b.pos == g.atlas_position(-4., -4.))
        .unwrap();
    let [x, z] = g.map().buildings[id].pos;
    let street = [x - 145., z];
    assert!(g.map().walkable(street));
    assert_eq!(g.building_target(street), None);
    assert_eq!(g.building_target(g.atlas_position(-4., -4.)), Some(id));
}

#[test]
fn exposed_map_margins_include_ground_units_and_destination_feedback() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    g.perform(Action::Clear);
    g.zoom = g.zoom_for_width(2000.);
    g.focus_point([0., 0.]);
    for p in [vec2(90., 395.), vec2(580., 701.), vec2(1210., 390.)] {
        assert!(!hud::panel_at(&g, p));
        let pos = Vec2::from(g.ground(p)) * g.scale();
        assert!(g.visible_world().inflate(0.01).contains(pos), "missing {p}");
    }
}

#[test]
fn host_setup_adding_one_friend_does_not_reserve_a_second_seat() {
    let mut g = Game::default();
    g.perform(Action::Setup);
    assert!(g.room == Room::Setup);
    g.perform(Action::ToggleFriend(0, 2));
    assert_eq!(g.invited_seats(), [(2, 0, 4)]);
    g.perform(Action::PrimaryFriend);
    assert_eq!(g.invited_seats(), [(1, 1, 1), (2, 0, 4)]);
}

#[test]
fn live_frame_arms_the_horn_during_deployment_and_rings_once_each_round() {
    let mut app = App::new();
    let mut g = Game::default();
    g.launch(Room::Practice);
    app.insert_resource(g)
        .init_resource::<Time<Real>>()
        .add_systems(Update, present_combat);
    for _ in 0..2 {
        app.update();
        app.world_mut().resource_mut::<Game>().perform(Action::Vote);
        app.update();
        let g = app.world().resource::<Game>();
        assert_eq!(g.state().phase, Phase::Playing);
        assert!(g.feedback.horn && g.feedback.start_banner > 0.);
        app.update();
        assert!(!app.world().resource::<Game>().feedback.horn);
        let mut g = app.world_mut().resource_mut::<Game>();
        g.perform(Action::Forfeit);
        g.perform(Action::Vote);
    }
}

#[test]
fn switching_team_keeps_the_azure_bot_and_original_ember_bot_in_place() {
    let mut g = Game::default();
    g.perform(Action::Setup);
    g.perform(Action::ToggleCpu(0, 0));
    let azure = g.cpu_deck(g.extra[0][0].deck).clone();
    let ember = g.cpu_deck(g.opponent).clone();
    g.perform(Action::SwitchTeam);
    let deck = g.chosen().clone();
    g.perform(Action::Launch(Room::Practice));
    assert_eq!(g.team(), 1);
    assert_eq!(g.view.state.cpu[0].team, 1);
    assert_eq!(g.sim.as_ref().unwrap().decks[1], deck);
    assert_eq!(g.sim.as_ref().unwrap().decks[0], azure);
    assert_eq!(g.sim.as_ref().unwrap().cpu[0].deck, ember);
    assert_eq!(g.view.state.round, 1);
    g.perform(Action::Starter);
    assert!(
        g.view
            .state
            .units
            .iter()
            .any(|u| u.owner == 1 && u.team == 1)
    );
}
