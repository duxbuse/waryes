//! One authoritative clock for every human and CPU. Per-peer IO tasks never
//! advance the match or block the host when an individual route is congested.
use super::{
    INVITE_LIFE, Input, Local, Output, Path, RESUME_WINDOW, Receipts, Result, View, codec,
    connected,
    invite::{Invite, random_token},
    route,
    wire::{Admission, Claim},
};
use iroh::{Endpoint, endpoint::Connection};
use isle_rules::{HZ, Order, PLAYER_LIMIT, State};
use std::time::Duration;
use tokio::{
    sync::{mpsc, watch},
    task::JoinSet,
    time::{Instant, interval, timeout},
};

// Roster header (tag, map, seat) or reconnect count, plus one byte per player.
pub(super) const MAX_ROSTER_BYTES: usize = 3 + PLAYER_LIMIT;
pub(super) const MAX_WAITING_BYTES: usize = 1 + PLAYER_LIMIT;

pub(super) enum Event {
    Order(usize, u32, u64, Order),
    Left(usize, Result<()>),
    UploadLoss(usize, u16),
    SwitchTeam(usize, usize),
}

struct Channel {
    conn: Connection,
    snapshots: watch::Sender<Vec<u8>>,
    upload_loss: Option<u16>,
}

struct Seat {
    local_only: bool,
    id: usize,
    commander: usize,
    admission: Admission,
    invite: Option<String>,
    deadline: Instant,
    channel: Option<Channel>,
}

impl Seat {
    fn new(ep: &Endpoint, lan: bool, id: usize) -> Result<Self> {
        let ticket = Invite {
            addr: ep.addr(),
            token: random_token(),
        };
        let invite = ticket.encode(lan).map_err(|_| {
            if lan {
                "No private IPv4 address"
            } else {
                "No available relay"
            }
        })?;
        Ok(Self {
            local_only: lan,
            id,
            commander: id,
            admission: Admission::new(ticket.token),
            invite: Some(invite),
            deadline: Instant::now() + INVITE_LIFE,
            channel: None,
        })
    }

    fn join(&mut self, claim: Claim, events: mpsc::Sender<Event>) {
        let id = self.id;
        let mut link = self.admission.bind(claim);
        let (snapshots, pending) = watch::channel(Vec::new());
        self.channel = Some(Channel {
            conn: link.conn.clone(),
            snapshots,
            upload_loss: None,
        });
        self.invite = None;
        tokio::spawn(async move {
            if let Err(cause) = link.serve(id, &events, pending).await {
                let result = link.check_exit(cause, "Guest left the room");
                let _ = events.send(Event::Left(id, result)).await;
            }
        });
    }
}

/// Public roster only. No invite or private deck information crosses this frame.
#[derive(Clone, Debug)]
pub struct Lobby {
    pub map: usize,
    pub me: usize,
    pub seats: Vec<LobbySeat>,
}

#[derive(Clone, Debug)]
pub struct LobbySeat {
    pub team: usize,
    pub cpu: bool,
    pub present: bool,
}

impl Lobby {
    pub(super) fn from_match(state: &State, present: &[usize]) -> Self {
        let seats = (0..state.cpu.len() + 2)
            .map(|id| LobbySeat {
                team: state.team(id),
                cpu: match id {
                    0 => false,
                    1 => state.cpu_opponent,
                    _ => !state.cpu[id - 2].human,
                },
                present: present.contains(&id),
            })
            .collect();
        Self {
            map: state.map_id,
            me: 0,
            seats,
        }
    }

    pub fn switch_target(&self) -> Option<usize> {
        let me = self.seats.get(self.me)?;
        let target = 1 - me.team;
        (me.present
            && !me.cpu
            && self.seats.iter().filter(|s| s.team == target).count() < isle_rules::TEAM_LIMIT)
            .then_some(target)
    }

    pub fn both_teams(&self) -> bool {
        self.seats.iter().any(|s| s.team != self.seats[0].team)
    }

    fn packet(&self, seat: usize) -> Vec<u8> {
        let mut data = ((self.seats.len() + 3) as u32).to_le_bytes().to_vec();
        // Zero distinguishes a roster from a reconnect count.
        data.extend([0, self.map as u8, seat as u8]);
        for s in &self.seats {
            data.push(s.team as u8 | ((s.cpu as u8) << 1) | ((s.present as u8) << 2));
        }
        data
    }

    pub(super) fn read(bytes: &[u8]) -> anyhow::Result<View> {
        use anyhow::ensure;
        ensure!(
            (5..=MAX_ROSTER_BYTES).contains(&bytes.len()) && bytes[0] == 0,
            "Invalid roster size"
        );
        let map = bytes[1] as usize;
        let me = bytes[2] as usize;
        ensure!(
            map < isle_rules::maps::COUNT && me > 0 && me < bytes.len() - 3,
            "Invalid guest slot"
        );
        let mut seats = Vec::new();
        let mut present = Vec::new();
        let mut counts = [0; 2];
        let mut total = 0;
        for (id, &flags) in bytes[3..].iter().enumerate() {
            ensure!(flags < 6, "Invalid roster flags");
            let team = (flags & 1) as usize;
            counts[team] += 1;
            let cpu = flags & 2 != 0;
            if !cpu {
                total += 1;
            }
            if flags & 4 != 0 {
                present.push(id);
            }
            seats.push(LobbySeat {
                team,
                cpu,
                present: flags & 4 != 0,
            });
        }
        ensure!(
            counts.into_iter().all(|n| n <= isle_rules::TEAM_LIMIT)
                && present.contains(&0)
                && present.contains(&me),
            "Invalid roster"
        );
        let status = if counts.contains(&0) {
            "One team is empty".into()
        } else if present.len() == total {
            "Waiting for host to open deployment".into()
        } else {
            format!("Waiting {}/{total}", present.len())
        };
        Ok(View {
            lobby: Some(Self { map, me, seats }),
            present,
            status,
            ..View::default()
        })
    }
}

// While awaiting reconnects, a short control frame replaces state snapshots.
// Game snapshots are larger than either control frame. The frame contains only
// the expected count and occupied indices. Tickets never go to other guests.
fn waiting(present: &[usize], total: usize) -> Vec<u8> {
    let mut packet = ((present.len() + 1) as u32).to_le_bytes().to_vec();
    packet.push(total as u8);
    packet.extend(present.iter().map(|&i| i as u8));
    packet
}

pub(super) fn read_waiting(bytes: &[u8]) -> anyhow::Result<(Vec<usize>, String)> {
    let Some((&total, seats)) = bytes.split_first() else {
        anyhow::bail!("Empty room message")
    };
    anyhow::ensure!(
        (2..=PLAYER_LIMIT).contains(&usize::from(total))
            && seats.len() <= total as usize
            && seats.first() == Some(&0)
            && seats.windows(2).all(|pair| pair[0] < pair[1])
            && seats.last().is_some_and(|&n| usize::from(n) < PLAYER_LIMIT),
        "Invalid waiting room"
    );
    Ok((
        seats.iter().map(|&n| n as usize).collect(),
        if seats.len() == total as usize {
            "Waiting for host to open deployment".into()
        } else {
            format!("Waiting {}/{total}", seats.len())
        },
    ))
}

fn publish(
    seats: &[Seat],
    state: &State,
    receipts: &[Receipts; PLAYER_LIMIT],
    output: &Output,
    host_lobby: bool,
) -> Result<()> {
    let present = std::iter::once(0)
        .chain(seats.iter().filter(|s| s.channel.is_some()).map(|s| s.id))
        .collect::<Vec<_>>();
    let total = seats.len() + 1;
    if host_lobby || present.len() < total {
        let lobby = host_lobby.then(|| Lobby::from_match(state, &present));
        let both_teams = lobby.as_ref().is_some_and(Lobby::both_teams);
        for seat in seats {
            if let Some(channel) = seat.channel.as_ref() {
                let data = lobby
                    .as_ref()
                    .map_or_else(|| waiting(&present, total), |l| l.packet(seat.id));
                channel.snapshots.send_replace(data);
            }
        }
        let invites = seats
            .iter()
            .filter_map(|s| Some((s.id, s.invite.clone()?)))
            .collect();
        output.send_replace(View {
            state: state.for_seat(0),
            host_lobby,
            lobby,
            local_only: seats[0].local_only,
            can_deploy: both_teams && present.len() == total,
            status: if host_lobby && !both_teams {
                "One team is empty".into()
            } else if present.len() == total {
                "All guests connected".into()
            } else {
                format!("Waiting {}/{total}", present.len())
            },
            invite: seats[0].invite.clone(),
            invites,
            present,
            ..View::default()
        });
    } else {
        // Deployment can exchange guest battle accounts. Labels use the
        // original lobby player numbers, even in an extra guest's view.
        let player_view = |commander| {
            let mut view = state.for_seat(commander);
            for ping in &mut view.pings {
                if let Some(seat) = seats.iter().find(|s| s.commander == ping.sender) {
                    ping.sender = seat.id;
                }
            }
            view
        };
        let mut path = Path::Direct;
        let mut rtt = None;
        let mut peers: Vec<_> = seats
            .iter()
            .filter_map(|seat| {
                let channel = seat.channel.as_ref()?;
                let (ms, down) = super::path_stats(&channel.conn)?;
                Some((seat.id, ms, down, channel.upload_loss))
            })
            .collect();
        // Lead with the least healthy link in the collapsed HUD.
        peers.sort_by_key(|&(id, ms, down, up)| {
            (
                std::cmp::Reverse(ms.max(u32::from(down.max(up.unwrap_or_default())) * 5)),
                id,
            )
        });
        for seat in seats {
            let channel = seat.channel.as_ref().expect("all seats occupied");
            let (p, latency) = route(&channel.conn);
            if p == Path::Relay || path == Path::Direct {
                path = p;
            }
            rtt = rtt.max(latency);
            let mut receipt = receipts[seat.id].clone();
            receipt.peers.clone_from(&peers);
            receipt.present.clone_from(&present);
            let data = codec::view(player_view(seat.commander), &receipt)
                .map_err(|_| "Room snapshot too large")?;
            channel.snapshots.send_replace(data);
        }
        let mut view = connected(player_view(0), present, path, rtt);
        view.receipts.clone_from(&receipts[0]);
        view.receipts.peers = peers;
        output.send_replace(view);
    }
    Ok(())
}

pub(super) async fn host(
    ep: &Endpoint,
    lan: bool,
    output: &Output,
    local: &mut Input,
    mut state: State,
) -> Result<()> {
    let mut seats = state
        .human_seats()
        .into_iter()
        .skip(1)
        .map(|id| Seat::new(ep, lan, id))
        .collect::<Result<Vec<_>>>()?;
    if seats.is_empty() || seats.len() >= PLAYER_LIMIT {
        return Err("Invalid number of players");
    }
    let (events, mut incoming) = mpsc::channel(128);
    let mut handshakes = JoinSet::new();
    let mut clock = interval(Duration::from_secs_f64(1. / HZ as f64));
    let mut frame = 0u64;
    let mut full = false;
    let mut host_lobby = state.phase == isle_rules::Phase::Lobby;
    let mut receipts = std::array::from_fn(|_| Receipts::default());
    publish(&seats, &state, &receipts, output, host_lobby)?;
    loop {
        tokio::select! {
            connection = ep.accept() => {
                let connection = connection.ok_or("Room closed")?;
                if handshakes.len() >= 16 || full {
                    connection.refuse();
                    continue;
                }
                // Never let a slow handshake stall existing players or the clock.
                handshakes.spawn(async move {
                    timeout(Duration::from_secs(5), async move {
                        Claim::read(connection.await?).await
                    }).await.ok()?.ok()
                });
            }
            request = handshakes.join_next(), if !handshakes.is_empty() => {
                let Some(Ok(Some(claim))) = request else { continue };
                // Only the authoritative task claims seats, even on concurrent joins.
                let peer = claim.link.conn.remote_id();
                let bound = seats.iter().any(|s| s.admission.bound_to(peer));
                let open = seats.iter_mut().find(|s| {
                    s.channel.is_none() && s.deadline > Instant::now()
                        && (!bound || s.admission.bound_to(peer))
                        && s.admission.matches(&claim)
                });
                if let Some(seat) = open {
                    seat.join(claim, events.clone());
                    full = seats.iter().all(|s| s.channel.is_some());
                    publish(&seats, &state, &receipts, output, host_lobby)?;
                } else {
                    claim.link.conn.close(0u32.into(), b"Admission denied");
                }
            }
            event = incoming.recv() => match event.ok_or("Channel closed")? {
                Event::SwitchTeam(seat, target) => {
                    if host_lobby && state.team(seat) != target && state.switch_lobby_team(seat) {
                        publish(&seats, &state, &receipts, output, host_lobby)?;
                    }
                }
                Event::UploadLoss(id, loss) => {
                    if let Some(channel) = seats.iter_mut().find(|s| s.id == id).and_then(|s| s.channel.as_mut()) {
                        channel.upload_loss = Some(loss);
                    }
                }
                Event::Order(seat, round, id, order) => {
                    let commander = seats.iter().find(|s| s.id == seat).expect("authenticated seat").commander;
                    let count = if full && !host_lobby && state.round == round {state.apply_count(commander, order)} else {0};
                    receipts[seat].record(id, count);
                }
                Event::Left(id, exit) => {
                    exit?;
                    let seat = seats.iter_mut().find(|s| s.id == id).expect("authenticated seat");
                    seat.channel = None;
                    seat.deadline = Instant::now() + RESUME_WINDOW;
                    full = false;
                    publish(&seats, &state, &receipts, output, host_lobby)?;
                }
            },
            input = local.recv() => match input.ok_or("Host left")? {
                Local::SwitchTeam(target) => {
                    if host_lobby && state.team(0) != target && state.switch_lobby_team(0) {
                        publish(&seats, &state, &receipts, output, host_lobby)?;
                    }
                }
                Local::OpenDeployment if host_lobby && full => {
                    let Some(second) = state.prepare_deployment() else {continue};
                    // Only battle accounts move. Invites, transport identity,
                    // reconnects, network stats and receipts retain wire IDs.
                    for seat in &mut seats {
                        if seat.id == 1 {
                            seat.commander = second;
                        } else if seat.id == second {
                            seat.commander = 1;
                        }
                    }
                    host_lobby = false;
                    publish(&seats, &state, &receipts, output, host_lobby)?;
                }
                Local::OpenDeployment => {}
                Local::Order(round, id, order) => {
                    let change = matches!(order, Order::AddCpu{..} | Order::Setup{..} | Order::Deck(_)) && host_lobby;
                    let allowed = change || (full && !host_lobby);
                    let count = if allowed && state.round == round {state.apply_count(0, order)} else {0};
                    receipts[0].record(id, count);
                    if change {publish(&seats, &state, &receipts, output, host_lobby)?;}
                }
            },
            _ = clock.tick() => {
                if full && !host_lobby {
                    if state.cpu_opponent {
                        if state.phase==isle_rules::Phase::Finished && state.ready[0]{state.apply(1,Order::Rematch);}
                        else if state.phase!=isle_rules::Phase::Lobby || state.ready[0] {state.bot(1);}
                    }
                    state.step();
                } else if let Some(seat) = seats.iter().find(|s| {
                    s.channel.is_none() && Instant::now() >= s.deadline
                }) {
                    return Err(if seat.admission.joined() {
                        "Guest disconnected"
                    } else {
                        "Invite expired · host again"
                    });
                }
                if frame.is_multiple_of(if full && !host_lobby { 4 } else { u64::from(HZ) }) {
                    publish(&seats, &state, &receipts, output, host_lobby)?;
                }
                frame += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lobby_roster_identifies_the_guest_and_rejects_invalid_seats() {
        let state = State::default();
        let packet = Lobby::from_match(&state, &[0, 1]).packet(1);
        let view = Lobby::read(&packet[4..]).unwrap();
        assert_eq!(view.present, [0, 1]);
        assert_eq!(view.lobby.unwrap().me, 1);
        assert!(view.invites.is_empty());
        for invalid in [
            &[][..],
            &[0, 0, 1, 4],
            &[0, 255, 1, 4, 5],
            &[0, 0, 0, 4, 5],
            &[0, 0, 2, 4, 5],
            &[0, 0, 1, 4, 8],
            &[0, 0, 1, 4, 7],
            &[0, 0, 1, 4, 1],
            &[0, 0, 1, 0, 5],
            &[0, 0, 1, 4, 5, 0, 0, 0, 0, 0],
        ] {
            assert!(Lobby::read(invalid).is_err());
        }
    }

    #[test]
    fn waiting_status_supports_sparse_seats_but_rejects_forged_counts() {
        let packet = waiting(&[0, 1, 4, 7], 5);
        assert_eq!(
            read_waiting(&packet[4..]).unwrap(),
            (vec![0, 1, 4, 7], "Waiting 4/5".to_string())
        );
        for bad in [
            &[][..],
            &[11, 0],
            &[3, 0, 1, 1],
            &[3, 1],
            &[2, 0, 1, 2],
            &[5, 0, 10],
        ] {
            assert!(read_waiting(bad).is_err());
        }
    }
}
