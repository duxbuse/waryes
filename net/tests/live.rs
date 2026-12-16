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
