//! One authoritative clock for every human and CPU. Per-peer IO tasks never
//! advance the match or block the host when an individual route is congested.
use super::{
    INVITE_LIFE, Input, Output, Path, RESUME_WINDOW, Receipts, Result, View, codec, connected,
    invite::{Invite, random_token},
    route,
    wire::{Admission, Claim},
};
use iroh::{Endpoint, endpoint::Connection};
use isle_rules::{HZ, Order, State};
use std::time::Duration;
use tokio::{
    sync::{mpsc, watch},
    task::JoinSet,
    time::{Instant, interval, timeout},
};

pub(super) enum Event {
    Order(usize, u32, u64, Order),
    Left(usize, Result<()>),
}

struct Channel {
    conn: Connection,
    snapshots: watch::Sender<Vec<u8>>,
}

struct Seat {
    id: usize,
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
            id,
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

// While anyone is missing, a short control frame replaces state snapshots.
// No game state can encode to ten or fewer bytes. The frame contains only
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
        (2..=10).contains(&total)
            && seats.len() < total as usize
            && seats.first() == Some(&0)
            && seats.windows(2).all(|pair| pair[0] < pair[1])
            && seats.last().is_some_and(|&n| n < 10),
        "Invalid waiting room"
    );
    Ok((
        seats.iter().map(|&n| n as usize).collect(),
        format!("Waiting {}/{total}", seats.len()),
    ))
}

fn publish(
    seats: &[Seat],
    state: &State,
    receipts: &[Receipts; 10],
    output: &Output,
) -> Result<()> {
    let present = std::iter::once(0)
        .chain(seats.iter().filter(|s| s.channel.is_some()).map(|s| s.id))
        .collect::<Vec<_>>();
    let total = seats.len() + 1;
    if present.len() < total {
        let message = waiting(&present, total);
        for channel in seats.iter().filter_map(|s| s.channel.as_ref()) {
            channel.snapshots.send_replace(message.clone());
        }
        let invites = seats
            .iter()
            .filter_map(|s| Some((s.id, s.invite.clone()?)))
            .collect();
        output.send_replace(View {
            state: state.for_seat(0),
            status: format!("Waiting {}/{total}", present.len()),
            invite: seats[0].invite.clone(),
            invites,
            present,
            ..View::default()
        });
    } else {
        let mut path = Path::Direct;
        let mut rtt = None;
        for seat in seats {
            let channel = seat.channel.as_ref().expect("all seats occupied");
            let (p, latency) = route(&channel.conn);
            if p == Path::Relay || path == Path::Direct {
                path = p;
            }
            rtt = rtt.max(latency);
            let data = codec::view(&state.for_seat(seat.id), &receipts[seat.id])
                .map_err(|_| "Room snapshot too large")?;
            channel.snapshots.send_replace(data);
        }
        let mut view = connected(state.for_seat(0), present, path, rtt);
        view.receipts.clone_from(&receipts[0]);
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
    if seats.is_empty() || seats.len() > 9 {
        return Err("Invalid number of players");
    }
    let (events, mut incoming) = mpsc::channel(128);
    let mut handshakes = JoinSet::new();
    let mut clock = interval(Duration::from_secs_f64(1. / HZ as f64));
    let mut frame = 0u64;
    let mut full = false;
    let mut receipts = std::array::from_fn(|_| Receipts::default());
    publish(&seats, &state, &receipts, output)?;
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
                    publish(&seats, &state, &receipts, output)?;
                } else {
                    claim.link.conn.close(0u32.into(), b"Admission denied");
                }
            }
            event = incoming.recv() => match event.ok_or("Channel closed")? {
                Event::Order(seat, round, id, order) => {
                    let count = if full && state.round == round {state.apply_count(seat, order)} else {0};
                    receipts[seat].record(id, count);
                }
                Event::Left(id, exit) => {
                    exit?;
                    let seat = seats.iter_mut().find(|s| s.id == id).expect("authenticated seat");
                    seat.channel = None;
                    seat.deadline = Instant::now() + RESUME_WINDOW;
                    full = false;
                    publish(&seats, &state, &receipts, output)?;
                }
            },
            order = local.recv() => {
                let (round, id, order) = order.ok_or("Host left")?;
                let count = if full && state.round == round {state.apply_count(0, order)} else {0};
                receipts[0].record(id, count);
            }
            _ = clock.tick() => {
                if full {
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
                if frame.is_multiple_of(if full { 4 } else { u64::from(HZ) }) {
                    publish(&seats, &state, &receipts, output)?;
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
            &[2, 0, 1],
            &[5, 0, 10],
        ] {
            assert!(read_waiting(bad).is_err());
        }
    }
}
