//! One ordered stream with independent writer and reader tasks. The watch
//! slot replaces stale views while a congested peer is still receiving one.
use super::{ALPN, Input, Output, codec, connected, invite::Token, room::Event, route};
use anyhow::{Context, Result, ensure};
use iroh::{
    Endpoint, EndpointAddr, EndpointId,
    endpoint::{Connection, ConnectionError, RecvStream, SendStream},
};
#[cfg(test)]
use isle_rules::State;
use std::time::Duration;
use tokio::{
    sync::{mpsc, watch},
    time::{interval, timeout},
};

const HEARTBEAT: Duration = Duration::from_secs(1);
const IDLE: Duration = Duration::from_secs(6);

/// After authentication only the same ephemeral Iroh identity with a separate
/// resume token can reclaim the guest seat, even with a copied invitation.
pub struct Admission {
    token: Token,
    peer: Option<EndpointId>,
}

impl Admission {
    pub fn new(token: Token) -> Self {
        Self { token, peer: None }
    }
    pub fn joined(&self) -> bool {
        self.peer.is_some()
    }

    pub fn bound_to(&self, peer: EndpointId) -> bool {
        self.peer == Some(peer)
    }
    pub fn matches(&self, claim: &Claim) -> bool {
        self.token == claim.token
            && match self.peer {
                None => claim.token != claim.resume,
                Some(peer) => peer == claim.link.conn.remote_id() && claim.resume == claim.token,
            }
    }

    /// Validate the invitation once, then retain only the resume secret.
    pub fn bind(&mut self, claim: Claim) -> Link {
        debug_assert!(self.matches(&claim));
        self.peer = Some(claim.link.conn.remote_id());
        self.token = claim.resume;
        claim.link
    }

    #[cfg(test)]
    async fn accept(&mut self, ep: &Endpoint) -> Result<Link> {
        let claim = Claim::read(ep.accept().await.context("Closed")?.await?).await?;
        ensure!(self.matches(&claim), "Bad credentials");
        let mut link = self.bind(claim);
        link.tx.write_all(b"Y").await?;
        Ok(link)
    }
}

/// Inbound streams contain only the invitation or resume token. The server
/// assigns a seat after validation and never takes a seat number from a peer.
pub struct Claim {
    pub link: Link,
    token: Token,
    resume: Token,
}
impl Claim {
    pub async fn read(conn: Connection) -> Result<Self> {
        let (tx, mut rx) = conn.accept_bi().await?;
        let mut token = [0; 16];
        let mut resume = [0; 16];
        rx.read_exact(&mut token).await?;
        rx.read_exact(&mut resume).await?;
        Ok(Self {
            link: Link { conn, tx, rx },
            token,
            resume,
        })
    }
}

pub struct Link {
    pub conn: Connection,
    tx: SendStream,
    rx: RecvStream,
}

impl Link {
    pub async fn connect(
        ep: &Endpoint,
        addr: &EndpointAddr,
        token: Token,
        resume: Token,
    ) -> Result<Self> {
        let conn = ep.connect(addr.clone(), ALPN).await?;
        let (mut tx, mut rx) = conn.open_bi().await?;
        tx.write_all(&token).await?;
        tx.write_all(&resume).await?;
        let mut response = [0];
        rx.read_exact(&mut response).await?;
        ensure!(response == *b"Y", "Admission denied");
        Ok(Self { conn, tx, rx })
    }

    /// Retry only a transport interruption or idle timeout. A graceful exit
    /// ends the room. A stream or codec error on a live connection is fatal.
    pub fn check_exit(&self, cause: anyhow::Error, reason: &'static str) -> super::Result<()> {
        if cause.is::<tokio::time::error::Elapsed>() {
            // Release the old stream and let the bound peer resume. A write
            // that timed out might have sent only part of a framed message.
            self.conn.close(1u32.into(), b"Stream idle");
            return Ok(());
        }
        match self.conn.close_reason() {
            Some(ConnectionError::ApplicationClosed(closed))
                if closed.error_code == 0u32.into() =>
            {
                Err(reason)
            }
            Some(_) => Ok(()),
            None => {
                self.conn.close(0u32.into(), b"Invalid stream");
                Err("Invalid match data · check both game versions")
            }
        }
    }

    pub async fn serve(
        &mut self,
        seat: usize,
        events: &mpsc::Sender<Event>,
        mut pending: watch::Receiver<Vec<u8>>,
    ) -> Result<()> {
        timeout(IDLE, self.tx.write_all(b"Y")).await??;
        let writer = async {
            loop {
                pending.changed().await?;
                let bytes = pending.borrow_and_update().clone();
                timeout(IDLE, self.tx.write_all(&bytes)).await??;
            }
            #[allow(unreachable_code)]
            Ok::<(), anyhow::Error>(())
        };
        let reader = async {
            loop {
                let bytes =
                    timeout(IDLE, codec::receive(&mut self.rx, codec::MAX_ORDER_BYTES)).await??;
                if !bytes.is_empty() {
                    let (round, id, order) = codec::read_order(&bytes)?;
                    events.send(Event::Order(seat, round, id, order)).await?;
                }
            }
            #[allow(unreachable_code)]
            Ok::<(), anyhow::Error>(())
        };
        tokio::select! {
            _=self.conn.closed()=>anyhow::bail!("Closed"),
            result=writer=>result,
            result=reader=>result,
        }
    }
    pub async fn follow(&mut self, output: &Output, orders: &mut Input) -> Result<()> {
        let mut heartbeat = interval(HEARTBEAT);
        let reader = async {
            loop {
                let bytes = timeout(
                    IDLE,
                    codec::receive(&mut self.rx, codec::MAX_SNAPSHOT_BYTES),
                )
                .await??;
                if bytes.len() <= 10 {
                    let (present, status) = super::room::read_waiting(&bytes)?;
                    output.send_modify(|v| {
                        v.connected = false;
                        v.present = present;
                        v.status = status;
                    });
                } else {
                    let (state, receipts) = codec::read_view(&bytes)?;
                    let (path, rtt) = route(&self.conn);
                    let present = state.human_seats();
                    let mut view = connected(state, present, path, rtt);
                    view.receipts = receipts;
                    output.send_replace(view);
                }
            }
            #[allow(unreachable_code)]
            Ok::<(), anyhow::Error>(())
        };
        tokio::pin!(reader);
        loop {
            let bytes = tokio::select! {
                result=&mut reader=>return result,
                _=self.conn.closed()=>anyhow::bail!("Closed"),
                _=heartbeat.tick()=>vec![0;4],
                order=orders.recv()=>{
                    let (round,id,order)=order.context("Guest left")?;
                    codec::order(round,id,order)?
                }
            };
            timeout(IDLE, self.tx.write_all(&bytes)).await??;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Session,
        invite::{Invite, random_token},
    };
    use iroh::{RelayMode, endpoint::presets};
    use isle_rules::{Order, Phase};
    use tokio::time::sleep;

    #[tokio::test]
    async fn interrupted_match_pauses_and_resumes_only_for_the_credentialed_seat() {
        timeout(Duration::from_secs(10), async {
            let host = Session::host(true);
            let ticket = loop {
                let view = host.view();
                assert!(view.error.is_none(), "{view:?}");
                if let Some(code) = view.invite {
                    break Invite::parse(&code).unwrap();
                }
                sleep(Duration::from_millis(10)).await;
            };
            let ep = Endpoint::builder(presets::Minimal)
                .relay_mode(RelayMode::Disabled)
                .bind()
                .await
                .unwrap();
            let resume = random_token();
            let mut link = Link::connect(&ep, &ticket.addr, ticket.token, resume)
                .await
                .unwrap();
            let body = codec::order(1, 1, Order::Ready).unwrap();
            link.tx.write_all(&body).await.unwrap();
            while !host.view().connected {
                sleep(Duration::from_millis(10)).await;
            }
            host.order(Order::Ready);
            while host.view().state.tick < 12 {
                sleep(Duration::from_millis(10)).await;
            }
            link.conn.close(1u32.into(), b"interrupt");
            while host.view().connected {
                sleep(Duration::from_millis(10)).await;
            }
            let frozen = host.view().state.tick;
            assert!(host.view().error.is_none());
            assert!(
                Link::connect(&ep, &ticket.addr, ticket.token, resume)
                    .await
                    .is_err()
            );
            sleep(Duration::from_millis(100)).await;
            assert_eq!(host.view().state.tick, frozen);
            let mut restored = Link::connect(&ep, &ticket.addr, resume, resume)
                .await
                .unwrap();
            let bytes = codec::receive(&mut restored.rx, codec::MAX_SNAPSHOT_BYTES)
                .await
                .unwrap();
            let snapshot = codec::read_snapshot(&bytes).unwrap();
            assert!(snapshot.tick >= frozen);
            assert_eq!(snapshot.phase(), Phase::Playing);
            ep.close().await;
        })
        .await
        .expect("Could not rejoin within deadline");
    }

    #[tokio::test]
    async fn extra_seat_can_resume_while_other_peers_stay_in_the_room() {
        timeout(Duration::from_secs(15), async {
            let mut state = State::default();
            let decks = &isle_rules::catalog::catalog().starters;
            assert!(state.add_cpu(1, decks[5].clone(), 1));
            assert!(state.add_guest(0, decks[2].clone()));
            let host = Session::host_match(true, state);
            while host.view().invites.is_empty() {
                assert!(host.view().error.is_none());
                sleep(Duration::from_millis(10)).await;
            }
            let room = host.view();
            assert_eq!(room.invites[1].0, 3);
            let other = Session::join(room.invites[0].1.clone());
            let ticket = Invite::parse(&room.invites[1].1).unwrap();
            let ep = Endpoint::builder(presets::Minimal)
                .relay_mode(RelayMode::Disabled)
                .bind()
                .await
                .unwrap();
            let resume = random_token();
            let mut extra = Link::connect(&ep, &ticket.addr, ticket.token, resume)
                .await
                .unwrap();
            while !other.view().connected {
                assert!(other.view().error.is_none());
                sleep(Duration::from_millis(10)).await;
            }
            assert_eq!(host.view().present, [0, 1, 3]);
            for session in [&host, &other] {
                session.order(Order::Ready);
            }
            extra
                .tx
                .write_all(&codec::order(1, 1, Order::Ready).unwrap())
                .await
                .unwrap();
            while other.view().state.tick < 4 {
                sleep(Duration::from_millis(10)).await;
            }
            extra.conn.close(1u32.into(), b"Interrupt");
            while other.view().connected {
                sleep(Duration::from_millis(10)).await;
            }
            assert_eq!(other.view().status, "Waiting 2/3");
            assert_eq!(host.view().present, [0, 1]);
            assert!(host.view().invites.is_empty());
            let frozen = host.view().state.tick;
            // Knowing the resume secret alone cannot replace the endpoint.
            let impostor = Endpoint::builder(presets::Minimal)
                .relay_mode(RelayMode::Disabled)
                .bind()
                .await
                .unwrap();
            assert!(
                Link::connect(&impostor, &ticket.addr, resume, resume)
                    .await
                    .is_err()
            );
            assert_eq!(host.view().state.tick, frozen);
            let mut restored = Link::connect(&ep, &ticket.addr, resume, resume)
                .await
                .unwrap();
            let frame = codec::receive(&mut restored.rx, codec::MAX_SNAPSHOT_BYTES)
                .await
                .unwrap();
            let view = codec::read_snapshot(&frame).unwrap();
            assert_eq!(view.team(1), 0);
            assert_eq!(view.decks[0], decks[2]);
            while other.view().state.tick <= frozen {
                sleep(Duration::from_millis(10)).await;
            }
            assert!(other.view().connected);
            assert_eq!(host.view().present, [0, 1, 3]);
            ep.close().await;
            impostor.close().await;
        })
        .await
        .expect("Three-player room did not resume");
    }

    #[tokio::test]
    async fn guest_reconnects_to_same_room_with_fresh_stream() {
        timeout(Duration::from_secs(8), async {
            let ep = Endpoint::builder(presets::Minimal)
                .relay_mode(RelayMode::Disabled)
                .alpns(vec![ALPN.to_vec()])
                .clear_ip_transports()
                .bind_addr("127.0.0.1:0")
                .unwrap()
                .bind()
                .await
                .unwrap();
            let ticket = Invite {
                addr: EndpointAddr::new(ep.id()).with_ip_addr(ep.bound_sockets()[0]),
                token: random_token(),
            };
            let guest = Session::join(ticket.encode(true).unwrap());
            let mut admission = Admission::new(ticket.token);
            let mut original = admission.accept(&ep).await.unwrap();
            let mut state = State {
                ready: [true; 2],
                tick: 10,
                phase: Phase::Playing,
                ..Default::default()
            };
            original
                .tx
                .write_all(&codec::snapshot(&state.for_seat(1)).unwrap())
                .await
                .unwrap();
            while guest.view().state.tick != 10 {
                sleep(Duration::from_millis(10)).await;
            }
            original.conn.close(1u32.into(), b"interrupt");
            let mut resumed = admission.accept(&ep).await.unwrap();
            assert_eq!(original.conn.remote_id(), resumed.conn.remote_id());
            state.tick = 18;
            resumed
                .tx
                .write_all(&codec::snapshot(&state.for_seat(1)).unwrap())
                .await
                .unwrap();
            while guest.view().state.tick != 18 {
                sleep(Duration::from_millis(10)).await;
            }
            assert!(guest.view().connected);
            ep.close().await;
        })
        .await
        .expect("Guest did not reconnect");
    }
}
