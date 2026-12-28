use isle_net::{Path, Session, View};
use isle_rules::{Order, Phase, PingKind, State, catalog::catalog, maps};
use std::{
    thread,
    time::{Duration, Instant},
};

fn wait(player: &Session, seconds: u64, condition: impl Fn(&View) -> bool) -> View {
    let start = Instant::now();
    loop {
        let view = player.view();
        assert!(view.error.is_none(), "{:?}", view.error);
        if condition(&view) {
            return view;
        }
        assert!(
            start.elapsed() < Duration::from_secs(seconds),
            "Timed out at {:?} tick {} {}",
            view.state.phase,
            view.state.tick,
            view.status
        );
        thread::sleep(Duration::from_millis(10));
    }
}
fn connect(lan: bool) -> (Session, Session) {
    let mut state = State::default();
    assert!(state.apply(
        0,
        Order::Setup {
            map: maps::COUNT - 1,
            difficulty: 2
        }
    ));
    let host = if lan {
        Session::host_match(true, state)
    } else {
        Session::host_auto(state)
    };
    let lobby = wait(&host, 35, |v| v.invite.is_some());
    assert_eq!(
        lobby.local_only, lan,
        "Automatic room missed the public relay"
    );
    let invite = lobby.invite.unwrap();
    let guest = Session::join(invite);
    wait(&host, 35, |v| v.can_deploy);
    assert!(host.open_deployment());
    for player in [&host, &guest] {
        let view = wait(player, 35, |v| {
            v.connected && (!lan || v.path == Path::Direct)
        });
        assert_eq!(view.state.map_id, maps::COUNT - 1);
        assert!(view.invite.is_none());
        eprintln!("Lobby route {:?}", view.path);
    }
    (host, guest)
}

fn play(lan: bool) {
    let (host, guest) = connect(lan);
    guest.order(Order::Deck(catalog().starters[6].clone()));
    guest.order(Order::Starter);
    host.order(Order::Starter);
    for (i, player) in [&host, &guest].into_iter().enumerate() {
        let view = wait(player, 6, |v| !v.state.units.is_empty());
        assert!(view.state.units.iter().all(|u| u.team == i));
        assert!(view.state.remaining[1 - i].is_empty());
        if i == 1 {
            assert_eq!(view.state.decks[1], catalog().starters[6]);
        }
        assert_eq!(view.state.tick, 0);
        player.order(Order::Ready);
    }
    let view = wait(&guest, 8, |v| v.state.tick > 120);
    eprintln!(
        "Playing route {:?}, {} own units",
        view.path,
        view.state.units.len()
    );
    assert_eq!(view.state.phase, Phase::Playing);
    guest.order(Order::Forfeit);
    for p in [&host, &guest] {
        let result = wait(p, 5, |v| v.state.phase == Phase::Finished);
        assert_eq!(result.state.winner, Some(0));
        p.order(Order::Rematch);
    }
    let rematch = wait(&guest, 5, |v| v.state.round == 2);
    assert_eq!(rematch.state.phase, Phase::Lobby);
    assert_eq!(rematch.state.team(1), 0);
    assert_eq!(rematch.state.decks[0], catalog().starters[6]);
    assert!(rematch.state.units.is_empty());
}
#[test]
fn only_the_sending_seat_receives_the_order_result() {
    let (host, guest) = connect(true);
    let start = Instant::now();
    let first = guest.try_order(Order::Starter).unwrap();
    let rejected = guest
        .try_order(Order::Buy {
            card: 999,
            pos: [0.; 2],
        })
        .unwrap();
    let view = wait(&guest, 5, |v| v.receipts.result(rejected).is_some());
    assert_eq!(view.receipts.result(first), Some(true));
    assert_eq!(view.receipts.result(rejected), Some(false));
    assert_eq!(host.view().receipts.result(first), None);
    eprintln!("Two local guest orders confirmed in {:?}", start.elapsed());
    let own = host.try_order(Order::Starter).unwrap();
    wait(&host, 5, |v| v.receipts.result(own) == Some(true));
}

#[test]
fn full_deployments_are_private_and_rematch_changes_sides() {
    play(true);
}
#[test]
#[ignore = "contacts the public Iroh relay"]
fn internet_room() {
    play(false);
}

#[test]
fn ten_private_seats_wait_for_the_last_invite_and_finish_together() {
    let mut state = State::default();
    for i in 2..10 {
        assert!(state.add_guest(i % 2, catalog().starters[i % 8].clone()));
    }
    let host = Session::host_match(true, state);
    let room = wait(&host, 10, |v| v.invites.len() == 9);
    assert_eq!(room.present, [0]);
    assert!(!host.switch_team());
    let unique = room
        .invites
        .iter()
        .map(|(_, v)| v)
        .collect::<std::collections::HashSet<_>>();
    assert_eq!(unique.len(), 9);
    assert_eq!(room.invite.as_ref(), Some(&room.invites[0].1));
    let mut guests = Vec::new();
    for (i, code) in room.invites {
        let guest = Session::join(code);
        if i == 1 {
            let waiting = wait(&guest, 10, |v| v.status == "Waiting 2/10");
            assert!(!waiting.connected);
            assert!(!host.view().connected);
            assert_eq!(waiting.present, [0, 1]);
            let duplicate = Session::join(room.invite.clone().unwrap());
            let stop = Instant::now() + Duration::from_secs(8);
            while duplicate.view().error.is_none() {
                assert!(!duplicate.view().connected && Instant::now() < stop);
                thread::sleep(Duration::from_millis(10));
            }
        }
        guests.push(guest);
    }
    wait(&host, 15, |v| v.can_deploy);
    assert!(host.open_deployment());
    for (i, player) in std::iter::once(&host).chain(&guests).enumerate() {
        let v = wait(player, 15, |v| v.connected);
        assert!(v.invite.is_none() && v.invites.is_empty());
        assert_eq!(v.present.len(), 10);
        let seat = usize::from(i > 0);
        let team = v.state.team(seat);
        assert_eq!(team, i % 2);
        assert!(v.state.remaining[1 - team].is_empty());
        player.order(Order::Deck(catalog().starters[i % 8].clone()));
        player.order(Order::Starter);
        let view = wait(player, 10, |v| {
            v.state.units.iter().any(|u| u.owner == team)
        });
        assert_eq!(view.state.decks[team], catalog().starters[i % 8]);
        assert!(view.state.units.iter().all(|u| u.team == team));
        assert_eq!(view.state.tick, 0);
        player.order(Order::Ready);
    }
    for player in std::iter::once(&host).chain(&guests) {
        wait(player, 10, |v| v.state.tick >= 30);
    }
    guests[8].order(Order::Forfeit);
    for player in std::iter::once(&host).chain(&guests) {
        let result = wait(player, 10, |v| v.state.phase == Phase::Finished);
        assert_eq!(result.state.winner, Some(0));
        player.order(Order::Rematch);
    }
    for player in std::iter::once(&host).chain(&guests) {
        let rematch = wait(player, 10, |v| v.state.round == 2);
        assert_eq!(rematch.state.phase, Phase::Lobby);
    }
}

/// A shorter run belongs to the local suite. Extend with ISLE_LAN_SECONDS
/// to check repeated receipts while all nine guest streams carry combat.
#[test]
#[ignore = "local UDP, ten simultaneous sessions"]
fn sustained_ten_seat_battle_returns_each_groups_actual_count() {
    use isle_rules::{Action, HZ};
    let mut state = State::default();
    let deck = &catalog().starters[0];
    for seat in 2..10 {
        assert!(state.add_guest(seat % 2, deck.clone()));
    }
    for seat in 0..10 {
        assert!(state.apply(seat, Order::Deck(deck.clone())));
        assert!(state.apply(seat, Order::Starter));
        assert!(state.apply(seat, Order::Ready));
    }
    let map = &state.map().clone();
    let water = [-0.10, -0.15].map(|x| x * map.size);
    assert!(map.nearby_ground(water).is_none());
    let center = map.zones[5].pos;
    let mut groups = Vec::new();
    for seat in 0..10 {
        // Leave a mixed command group at the gate, away from the fight.
        let own = || {
            state
                .units
                .iter()
                .filter(|u| u.owner == seat && u.present())
        };
        let mut reserved: Vec<_> = own()
            .filter(|u| !u.can_fly())
            .take(2)
            .map(|u| u.id)
            .collect();
        reserved.push(own().find(|u| u.can_fly() && !u.plane()).unwrap().id);
        assert_eq!(reserved.len(), 3);
        let mut orders = vec![];
        let sign = if seat % 2 == 0 { -1. } else { 1. };
        for (row, u) in state
            .units
            .iter_mut()
            .filter(|u| u.owner == seat && !reserved.contains(&u.id))
            .enumerate()
        {
            // Three approaches feed the same objective at different times.
            let x = [180., 1800., 3700.][row % 3] + (row % 7) as f32 * 20.;
            let y = (seat / 2) as f32 * 95. - 190. + (row as f32 - 10.) * 6.;
            let start = [center[0] + sign * x, center[1] + y];
            u.pos = map.nearby_ground(start).unwrap_or(center);
            u.mounted = None;
            orders.push(u.id);
        }
        assert!(state.apply(
            seat,
            Order::Command {
                ids: orders,
                action: Action::Move(center),
                queue: false
            }
        ));
        groups.push(reserved);
    }
    let host = Session::host_match(true, state);
    let invites = wait(&host, 10, |v| v.invites.len() == 9).invites;
    let mut sessions = vec![host];
    for (seat, invite) in invites {
        assert_eq!(seat, sessions.len());
        sessions.push(Session::join(invite));
    }
    for p in &sessions {
        wait(p, 15, |v| {
            v.connected && v.path == Path::Direct && v.state.tick > 0
        });
    }
    let seconds = std::env::var("ISLE_LAN_SECONDS")
        .ok()
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(3)
        .clamp(1, 300);
    let start = sessions[0].view().state.tick;
    let mut last_event = [0; 10];
    let mut active_seconds = [0; 10];
    let mut times = vec![];
    let mut last_ticks = [0; 10];
    for second in 0..=seconds {
        let tick = start + second * HZ;
        for (seat, p) in sessions.iter().enumerate() {
            let view = wait(p, 6, |v| {
                v.state.tick >= tick && v.state.tick > last_ticks[seat]
            });
            assert!(view.connected && view.path == Path::Direct && view.present.len() == 10);
            last_ticks[seat] = view.state.tick;
            let team = seat % 2;
            assert!(view.state.remaining[1 - team].is_empty());
            // Extra seats use the primary owner slot in their private view.
            // Reload timers and targeting stay private even between allies.
            for u in &view.state.units {
                if u.owner != team || u.team != team {
                    assert!(u.target.is_none() && u.timers.is_empty() && u.aim == 0);
                    assert!(u.weapons.is_empty());
                }
                for id in u
                    .target
                    .into_iter()
                    .chain(u.weapons.iter().filter_map(|w| w.target))
                {
                    assert!(
                        view.state
                            .units
                            .iter()
                            .any(|v| v.id == id && v.team != team)
                    );
                }
            }
            if let Some(event) = view.state.combat.last()
                && event.id > last_event[seat]
            {
                if second > 0 {
                    active_seconds[seat] += 1;
                }
                last_event[seat] = event.id;
            }
        }
        if second == seconds {
            break;
        }
        // Send two replies inside the same snapshot interval. The second
        // command erases the first plan, but not the first acceptance count.
        let issued = Instant::now();
        let tickets: Vec<_> = sessions
            .iter()
            .zip(&groups)
            .enumerate()
            .map(|(seat, (p, ids))| {
                let send = |action, ids: &[u32]| {
                    p.try_order(Order::Command {
                        ids: ids.to_vec(),
                        action,
                        queue: false,
                    })
                    .unwrap()
                };
                // Always stop the helicopter. Vary the group by seat and
                // second so a stale or crossed receipt changes the result.
                let count = 1 + (seat + second as usize) % ids.len();
                (
                    send(Action::Move(water), ids),
                    send(Action::Stop, &ids[ids.len() - count..]),
                    count,
                )
            })
            .collect();
        for (p, (partial, full, count)) in sessions.iter().zip(tickets) {
            let v = wait(p, 5, |v| v.receipts.result(full).is_some());
            assert_eq!(v.receipts.count(partial), Some(1));
            assert_eq!(v.receipts.count(full), Some(count));
        }
        times.push(issued.elapsed().as_secs_f64() * 1000.);
    }
    times.sort_by(f64::total_cmp);
    eprintln!(
        "10 direct seats, {seconds}s, {} orders verified, all-seat acknowledgement p95 {:.2}ms, max {:.2}ms, seconds with fresh combat {active_seconds:?}",
        20 * seconds,
        times[(times.len() * 95).div_ceil(100) - 1],
        times.last().unwrap()
    );
    assert!(last_event.into_iter().all(|id| id > 0));
    sessions[9].order(Order::Forfeit);
    for p in &sessions {
        assert_eq!(
            wait(p, 5, |v| v.state.phase == Phase::Finished)
                .state
                .winner,
            Some(0)
        );
    }
}

#[test]
fn one_friend_can_team_with_the_host_against_bots_added_while_waiting() {
    let mut s = State {
        cpu_opponent: true,
        ..State::default()
    };
    assert!(s.add_guest(0, catalog().starters[0].clone()));
    assert_eq!(s.human_seats(), [0, 2]);
    let host = Session::host_match(true, s);
    let lobby = wait(&host, 10, |v| !v.invites.is_empty());
    assert_eq!(lobby.invites.len(), 1);
    assert_eq!(lobby.invites[0].0, 2);
    host.try_order(Order::AddCpu {
        team: 1,
        deck: catalog().starters[5].clone(),
        difficulty: 1,
    })
    .unwrap();
    wait(&host, 5, |v| v.state.cpu.len() == 2);
    let guest = Session::join(lobby.invites[0].1.clone());
    let ready = wait(&host, 10, |v| v.present == [0, 2]);
    assert!(!ready.connected, "The host must open deployment first");
    assert!(ready.can_deploy && ready.invites.is_empty());
    assert!(!guest.open_deployment());
    let host_deck = ready.state.decks[0].clone();
    host.try_order(Order::Setup {
        map: maps::COUNT - 1,
        difficulty: 1,
    })
    .unwrap();
    assert!(host.switch_team());
    let swapped = wait(&host, 5, |v| v.state.team(0) == 1);
    assert_eq!(swapped.state.decks[1], host_deck);
    assert_eq!(swapped.state.human_seats(), [0, 2]);
    let waiting = wait(&guest, 5, |v| {
        v.lobby.as_ref().is_some_and(|l| l.seats[0].team == 1)
    });
    let roster = waiting.lobby.unwrap();
    assert!(!waiting.connected);
    assert_eq!(roster.me, 2);
    assert_eq!(roster.map, maps::COUNT - 1);
    assert_eq!(roster.seats[0].team, 1);
    assert_eq!(roster.seats[1].team, 1);
    assert_eq!(roster.seats[2].team, 0);
    assert!(roster.seats[1].cpu);
    assert_eq!(roster.seats[3].team, 1);
    assert!(guest.switch_team());
    let empty = wait(&host, 5, |v| {
        v.lobby
            .as_ref()
            .is_some_and(|l| l.seats.iter().all(|s| s.team == 1))
    });
    assert!(!empty.can_deploy && !host.open_deployment());
    assert!(host.switch_team());
    wait(&guest, 5, |v| {
        v.lobby.as_ref().is_some_and(|l| l.seats[0].team == 0)
    });
    assert!(guest.switch_team());
    wait(&host, 5, |v| {
        v.lobby.as_ref().is_some_and(|l| l.seats[2].team == 0)
    });
    wait(&host, 5, |v| v.state.team(0) == 0);
    assert!(host.try_order(Order::Starter).is_none());
    host.try_order(Order::AddCpu {
        team: 0,
        deck: catalog().starters[2].clone(),
        difficulty: 1,
    })
    .unwrap();
    wait(&host, 5, |v| v.state.cpu.len() == 3);
    assert!(host.open_deployment());
    for player in [&host, &guest] {
        let v = wait(player, 10, |v| {
            v.connected
                && v.receipts
                    .peers
                    .first()
                    .is_some_and(|p| p.3.is_some_and(|up| up <= 1000))
        });
        assert_eq!(v.receipts.peers[0].0, 2);
        assert!(v.receipts.peers[0].2 <= 1000);
        player.order(Order::Starter);
        player.order(Order::Ready);
    }
    for player in [&host, &guest] {
        let v = wait(player, 10, |v| v.state.tick > 0);
        assert_eq!(v.state.phase, Phase::Playing);
        assert_eq!(v.state.cpu.len(), 3);
        assert!(v.state.units.iter().any(|u| u.team == 0 && u.owner == 0));
    }
}

#[test]
fn primary_guest_can_join_host_fill_empty_team_with_cpu_and_rematch_as_allies() {
    let host = Session::host(true);
    let invite = wait(&host, 10, |v| v.invite.is_some()).invite.unwrap();
    let guest = Session::join(invite);
    wait(&guest, 5, |v| v.lobby.is_some());
    assert!(guest.switch_team());
    let empty = wait(&host, 5, |v| {
        v.lobby.as_ref().is_some_and(|l| l.seats[1].team == 0)
    });
    assert!(!empty.can_deploy && !host.open_deployment());
    assert_eq!(empty.present, [0, 1]);
    host.order(Order::AddCpu {
        team: 1,
        deck: catalog().starters[4].clone(),
        difficulty: 1,
    });
    wait(&host, 5, |v| v.can_deploy);
    assert!(host.open_deployment());
    for (seat, player) in [&host, &guest].into_iter().enumerate() {
        let deployed = wait(player, 5, |v| v.connected);
        assert_eq!(deployed.present, [0, 1]);
        assert_eq!(deployed.state.team(seat), 0);
        assert!(!player.switch_team());
        player.order(Order::Deck(catalog().starters[seat].clone()));
        player.order(Order::Starter);
        player.order(Order::Ready);
    }
    for (seat, player) in [&host, &guest].into_iter().enumerate() {
        let view = wait(player, 5, |v| v.state.tick > 0);
        assert_eq!(view.state.decks[0], catalog().starters[seat]);
        assert!(view.state.units.iter().any(|u| u.team == 0 && u.owner == 0));
        assert!(view.state.units.iter().any(|u| u.team == 0 && u.owner == 2));
    }
    guest.order(Order::Forfeit);
    for player in [&host, &guest] {
        wait(player, 5, |v| v.state.winner == Some(1));
        player.order(Order::Rematch);
    }
    for (seat, player) in [&host, &guest].into_iter().enumerate() {
        let next = wait(player, 5, |v| v.state.round == 2);
        assert_eq!(next.state.team(seat), 1);
        assert_eq!(next.state.decks[1], catalog().starters[seat]);
        assert_eq!(next.present, [0, 1]);
    }
}

#[test]
fn switching_host_keeps_both_guests_connected_to_their_own_commands() {
    let mut state = State::default();
    let decks = &catalog().starters;
    assert!(state.add_guest(0, decks[2].clone()));
    let host = Session::host_match(true, state);
    let room = wait(&host, 5, |v| v.invites.len() == 2);
    let first = Session::join(room.invites[0].1.clone());
    let second = Session::join(room.invites[1].1.clone());
    wait(&host, 5, |v| v.can_deploy);
    assert!(host.switch_team());
    for (id, player) in [&host, &first, &second].into_iter().enumerate() {
        let lobby = wait(player, 5, |v| {
            v.lobby.as_ref().is_some_and(|l| l.seats[0].team == 1)
        })
        .lobby
        .unwrap();
        assert_eq!(lobby.me, id);
        assert_eq!([0, 1, 2].map(|n| lobby.seats[n].team), [1, 1, 0]);
    }
    assert!(host.open_deployment());
    for (id, player) in [&host, &first, &second].into_iter().enumerate() {
        wait(player, 5, |v| v.connected);
        let ticket = player.try_order(Order::Deck(decks[id].clone())).unwrap();
        let view = wait(player, 5, |v| v.receipts.result(ticket) == Some(true));
        assert_eq!(view.state.decks[usize::from(id != 2)], decks[id]);
        player.order(Order::Starter);
    }
    let first_view = wait(&first, 5, |v| v.state.units.iter().any(|u| u.owner == 1));
    let teammate = first_view
        .state
        .units
        .iter()
        .find(|u| u.owner == 2)
        .unwrap()
        .id;
    let foreign = first
        .try_order(Order::Command {
            ids: vec![teammate],
            action: isle_rules::Action::Stop,
            queue: false,
        })
        .unwrap();
    wait(&first, 5, |v| v.receipts.result(foreign) == Some(false));

    // Wire seat 1 now controls the extra allied commander. The sender
    // sees their own marker in the primary slot, just like their units.
    let pos = [125., -250.];
    first.order(Order::Ping {
        kind: PingKind::ArtilleryHere,
        pos,
    });
    for (player, owner) in [(&host, 2), (&first, 1)] {
        let view = wait(player, 5, |v| !v.state.pings.is_empty());
        let ping = &view.state.pings[0];
        assert_eq!(ping.sender, 1, "keep the original lobby number");
        assert_eq!(
            (ping.kind, ping.owner, ping.pos),
            (PingKind::ArtilleryHere, owner, pos)
        );
    }
    // Request a fresh snapshot even though the deployment clock is frozen.
    let ticket = second.try_order(Order::Ready).unwrap();
    let enemy = wait(&second, 5, |v| v.receipts.result(ticket) == Some(true));
    assert!(enemy.state.pings.is_empty());

    first.order(Order::Ready);
    host.order(Order::Ready);
    wait(&host, 5, |v| v.state.tick > 0);
    host.order(Order::Ping {
        kind: PingKind::WatchOut,
        pos: [-400., 175.],
    });
    let ally = wait(&first, 5, |v| {
        v.state
            .pings
            .iter()
            .any(|p| p.kind == PingKind::WatchOut && p.owner == 2)
    });
    let enemy = wait(&second, 5, |v| v.state.tick >= ally.state.tick);
    assert_eq!(ally.state.pings.last().unwrap().sender, 0);
    assert!(enemy.state.pings.is_empty());
    second.order(Order::Forfeit);
    for player in [&host, &first, &second] {
        let finished = wait(player, 5, |v| v.state.winner == Some(1));
        assert!(finished.state.pings.is_empty());
    }
}
