use isle_net::{Path, Session, View};
use isle_rules::{Order, Phase, State, catalog::catalog, maps};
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
    let host = Session::host_match(lan, state);
    let invite = wait(&host, 35, |v| v.invite.is_some()).invite.unwrap();
    let guest = Session::join(invite);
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
    let rejected = guest.try_order(Order::Group(99)).unwrap();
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
    let map = state.map();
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
                action: Action::AttackMove(center),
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
                } else if let Some(id) = u.target {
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
