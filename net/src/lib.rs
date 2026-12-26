//! Non-blocking two-to-ten-player Stellar Siege sessions. One worker owns Iroh and the
//! host's authoritative clock. Rendering can stall without stopping the match.
mod codec;
mod invite;
mod room;
mod wire;

use invite::{Invite, random_token};
use iroh::{
    Endpoint, RelayMode,
    endpoint::{Connection, presets},
};
use isle_rules::{Order, State};
use room::host;
pub use room::{Lobby, LobbySeat};
use std::sync::atomic::{AtomicU64, Ordering};
use std::{fmt, thread, time::Duration};
use tokio::{
    sync::{mpsc, watch},
    time::{Instant, timeout},
};
use wire::Link;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Path {
    #[default]
    Waiting,
    Relay,
    Direct,
}

/// Per-seat acknowledgements ride along with replaceable snapshots. A gap
/// (e.g. a queue overflow or reconnect) is never treated as a rejection.
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Receipts {
    /// Guest seat, RTT ms, down and up QUIC loss in tenths of a percent.
    /// Upload is pending until the guest's first heartbeat on this connection.
    #[serde(default)]
    pub peers: Vec<(usize, u32, u16, Option<u16>)>,
    // Public seat IDs stay fixed even if battle accounts are reassigned.
    #[serde(default)]
    present: Vec<usize>,
    newest: u64,
    seen: u64,
    accepted: u64,
    // Most replies are single accept/reject bits. Only multi-unit results
    // need extra space, and they age out with the same 64-ticket window.
    #[serde(default)]
    groups: Vec<(u64, usize)>,
}

impl Receipts {
    fn record(&mut self, id: u64, count: usize) {
        if id > self.newest {
            let shift = (id - self.newest).min(64) as u32;
            self.seen = self.seen.checked_shl(shift).unwrap_or(0);
            self.accepted = self.accepted.checked_shl(shift).unwrap_or(0);
            self.newest = id;
        }
        if let Some(bit) = self.bit(id) {
            self.seen |= bit;
            self.accepted &= !bit;
            self.groups
                .retain(|&(ticket, _)| ticket != id && self.newest - ticket < 64);
            if count > 0 {
                self.accepted |= bit;
                if count > 1 {
                    self.groups.push((id, count));
                }
            }
        }
    }

    fn bit(&self, id: u64) -> Option<u64> {
        let offset = self.newest.checked_sub(id)?;
        (offset < 64).then(|| 1 << offset)
    }

    pub fn count(&self, id: u64) -> Option<usize> {
        if !self.result(id)? {
            return Some(0);
        }
        Some(
            self.groups
                .iter()
                .find(|(ticket, _)| *ticket == id)
                .map_or(1, |&(_, n)| n),
        )
    }

    pub fn result(&self, id: u64) -> Option<bool> {
        let bit = self.bit(id)?;
        (self.seen & bit != 0).then_some(self.accepted & bit != 0)
    }
}

#[derive(Clone, Default)]
pub struct View {
    pub state: State,
    pub receipts: Receipts,
    pub connected: bool,
    /// Only the host may leave the pre-deployment lobby once all guests arrive.
    pub host_lobby: bool,
    pub can_deploy: bool,
    pub lobby: Option<Lobby>,
    pub local_only: bool,
    /// Seat 1 mirror retained for a two-player room.
    pub invite: Option<String>,
    /// Unclaimed tickets, visible only to the host. Never included in Debug.
    pub invites: Vec<(usize, String)>,
    /// The host is seat zero. Guest seat numbers can skip CPU seats.
    pub present: Vec<usize>,
    pub path: Path,
    pub rtt_ms: Option<u32>,
    pub error: Option<String>,
    pub status: String,
}

impl fmt::Debug for View {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("View")
            .field("state", &self.state)
            .field("connected", &self.connected)
            .field("path", &self.path)
            .field("rtt_ms", &self.rtt_ms)
            .field("error", &self.error)
            .field("status", &self.status)
            .finish_non_exhaustive()
    }
}

type Output = watch::Sender<View>;
enum Local {
    OpenDeployment,
    SwitchTeam(usize),
    Order(u32, u64, Order),
}
type Input = mpsc::Receiver<Local>;
type Result<T> = std::result::Result<T, &'static str>;

pub struct Session {
    orders: mpsc::Sender<Local>,
    next_id: AtomicU64,
    views: watch::Receiver<View>,
}

#[derive(Clone, Copy, PartialEq)]
enum HostRoute {
    Automatic,
    Local,
    Internet,
}

enum Role {
    Host(HostRoute, Box<State>),
    Join(String),
}

impl Role {
    fn initial_view(&self) -> View {
        match self {
            Self::Host(_, state) if state.phase == isle_rules::Phase::Lobby => View {
                state: state.for_seat(0),
                lobby: Some(Lobby::from_match(state, &[0])),
                host_lobby: true,
                present: vec![0],
                status: "Opening room".into(),
                ..View::default()
            },
            _ => View {
                status: "Connecting".into(),
                ..View::default()
            },
        }
    }
}

#[test]
fn room_opening_keeps_the_host_roster_and_map_while_route_is_pending() {
    let mut state = State::default();
    state.apply(
        0,
        Order::Setup {
            map: 2,
            difficulty: 1,
        },
    );
    let view = Role::Host(HostRoute::Automatic, Box::new(state)).initial_view();
    assert!(view.host_lobby);
    assert!(!view.can_deploy);
    assert!(view.invites.is_empty());
    let lobby = view.lobby.unwrap();
    assert_eq!(lobby.map, 2);
    assert_eq!(lobby.me, 0);
    assert!(lobby.seats[0].present);
    assert!(!lobby.seats[1].present);
}

#[test]
fn each_published_view_is_consumed_once_including_a_final_disconnect() {
    let (tx, views) = watch::channel(View::default());
    let (orders, _) = mpsc::channel(1);
    let mut session = Session {
        orders,
        next_id: AtomicU64::new(1),
        views,
    };
    tx.send_modify(|v| v.connected = true);
    assert!(session.next_view().unwrap().connected);
    assert!(session.next_view().is_none());
    tx.send_modify(|v| v.connected = false);
    drop(tx);
    assert!(!session.next_view().unwrap().connected);
    assert!(session.next_view().is_none());
}

impl Session {
    /// LAN tickets work without a relay or internet connection.
    pub fn host(lan: bool) -> Self {
        Self::host_match(lan, State::default())
    }

    pub fn host_match(lan: bool, mut state: State) -> Self {
        state.enable_combat_feedback();
        let route = if lan {
            HostRoute::Local
        } else {
            HostRoute::Internet
        };
        Self::spawn(Role::Host(route, Box::new(state)))
    }

    /// Prefer relay-assisted discovery and fall back to local addresses offline.
    pub fn host_auto(mut state: State) -> Self {
        state.enable_combat_feedback();
        Self::spawn(Role::Host(HostRoute::Automatic, Box::new(state)))
    }

    /// No seat argument. Each player can change only their own team.
    pub fn switch_team(&self) -> bool {
        let view = self.views.borrow();
        let Some(lobby) = &view.lobby else {
            return false;
        };
        view.present.contains(&lobby.me)
            && lobby
                .switch_target()
                .is_some_and(|team| self.orders.try_send(Local::SwitchTeam(team)).is_ok())
    }

    pub fn join(code: String) -> Self {
        Self::spawn(Role::Join(code))
    }

    pub fn view(&self) -> View {
        self.views.borrow().clone()
    }

    /// At display rates above the snapshot rate, keep the previous projection
    /// until a fresh packet or status arrives. Preserve the final disconnect.
    pub fn next_view(&mut self) -> Option<View> {
        let view = self.views.borrow_and_update();
        view.has_changed().then(|| view.clone())
    }

    /// This local-only instruction cannot arrive over a guest's wire protocol.
    pub fn open_deployment(&self) -> bool {
        self.views.borrow().can_deploy && self.orders.try_send(Local::OpenDeployment).is_ok()
    }

    /// A bounded queue keeps the UI responsive under backpressure. The host
    /// independently authenticates the seat and validates the order and round.
    pub fn order(&self, order: Order) {
        let _ = self.try_order(order);
    }

    /// Return a local ticket, or None if the order could not be queued.
    /// Only View::receipts can confirm that the host accepted it.
    pub fn try_order(&self, order: Order) -> Option<u64> {
        let v = self.views.borrow();
        if !v.connected
            && !(matches!(
                order,
                Order::AddCpu { .. } | Order::Setup { .. } | Order::Deck(_)
            ) && v.host_lobby)
        {
            return None;
        }
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        self.orders
            .try_send(Local::Order(v.state.round, id, order))
            .ok()?;
        Some(id)
    }

    fn spawn(role: Role) -> Self {
        let (output, mut views) = watch::channel(role.initial_view());
        views.mark_changed();
        let (orders, mut input) = mpsc::channel(64);
        let failed = output.clone();
        let worker = thread::Builder::new()
            .name("conquest".into())
            .spawn(move || {
                let result = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .map_err(|_| "Cannot start networking")
                    .and_then(|runtime| runtime.block_on(run(role, &output, &mut input)));
                if let Err(message) = result {
                    fail(&output, message);
                }
            });
        if worker.is_err() {
            fail(&failed, "Cannot start networking");
        }
        Self {
            orders,
            views,
            next_id: AtomicU64::new(1),
        }
    }
}

fn fail(output: &Output, message: &str) {
    output.send_modify(|v| {
        v.connected = false;
        v.host_lobby = false;
        v.can_deploy = false;
        v.path = Path::Waiting;
        v.invite = None;
        v.invites.clear();
        v.present.clear();
        v.lobby = None;
        v.rtt_ms = None;
        v.status = message.into();
        v.error = Some(message.into());
    });
}

fn pause(output: &Output) {
    output.send_modify(|v| {
        v.connected = false;
        v.path = Path::Waiting;
        v.rtt_ms = None;
        v.invite = None;
        v.invites.clear();
        v.present.clear();
        v.status = "Paused · reconnecting".into();
    });
}

// Cumulative loss on the current QUIC path. Exclude deliberate path MTU probes.
fn path_stats(conn: &Connection) -> Option<(u32, u16)> {
    let paths = conn.paths();
    let stats = paths.iter().find(|p| p.is_selected())?.stats();
    let sent = stats.sent_packets.saturating_sub(stats.sent_plpmtud_probes);
    let lost = stats.lost_packets.saturating_sub(stats.lost_plpmtud_probes);
    Some((
        stats.rtt.as_millis() as u32,
        ((lost as f64 * 1000.) / sent.max(1) as f64)
            .round()
            .min(1000.) as u16,
    ))
}

fn route(conn: &Connection) -> (Path, Option<u32>) {
    let paths = conn.paths();
    let selected = paths.iter().find(|p| p.is_selected());
    let path = match selected.as_ref() {
        Some(p) if p.is_ip() => Path::Direct,
        Some(p) if p.is_relay() => Path::Relay,
        _ => Path::Waiting,
    };
    let rtt_ms = selected.map(|p| p.rtt().as_millis() as u32);
    (path, rtt_ms)
}

fn connected(state: State, present: Vec<usize>, path: Path, rtt_ms: Option<u32>) -> View {
    View {
        state,
        present,
        connected: true,
        path,
        rtt_ms,
        status: match path {
            Path::Waiting => "Connecting",
            Path::Direct => "Direct",
            Path::Relay => "Relayed",
        }
        .into(),
        ..View::default()
    }
}

const JOIN_TIMEOUT: Duration = Duration::from_secs(30);
pub const INVITE_LIFE: Duration = Duration::from_secs(300);
const RESUME_WINDOW: Duration = Duration::from_secs(30);
// Version both the map and wire contract here. A mismatched build fails
// during the QUIC handshake, before accepting any application messages.
const ALPN: &[u8] = concat!(
    "stellar-siege/conquest/55/rooms/",
    env!("CARGO_PKG_VERSION")
)
.as_bytes();

#[tokio::test]
async fn automatic_invites_fall_back_to_private_addresses_without_a_relay() {
    let endpoint = Endpoint::builder(presets::Minimal)
        .relay_mode(RelayMode::Disabled)
        .bind()
        .await
        .unwrap();
    let local = automatic_local_only(&endpoint, Duration::from_millis(30)).await;
    assert!(local);
    let invite = Invite {
        addr: endpoint.addr(),
        token: random_token(),
    };
    let decoded = Invite::parse(&invite.encode(local).unwrap()).unwrap();
    assert!(decoded.addr.relay_urls().next().is_none());
    assert!(decoded.addr.ip_addrs().next().is_some());
    endpoint.close().await;
}

async fn automatic_local_only(ep: &Endpoint, wait: Duration) -> bool {
    timeout(wait, ep.online()).await.is_err() || ep.addr().relay_urls().next().is_none()
}

async fn run(role: Role, output: &Output, input: &mut Input) -> Result<()> {
    let (route, invite, initial) = match role {
        Role::Host(route, state) => (route, None, Some(state)),
        Role::Join(code) => {
            let ticket =
                Invite::parse(&code).map_err(|_| "Invalid invite · copy the full game code")?;
            let lan = ticket.addr.relay_urls().next().is_none();
            (
                if lan {
                    HostRoute::Local
                } else {
                    HostRoute::Internet
                },
                Some(ticket),
                None,
            )
        }
    };
    let ep = Endpoint::builder(presets::Minimal)
        .relay_mode(if route == HostRoute::Local {
            RelayMode::Disabled
        } else {
            RelayMode::Default
        })
        .alpns(vec![ALPN.to_vec()])
        .bind()
        .await
        .map_err(|_| "Cannot open a network socket")?;
    let session = async {
        let lan = match route {
            HostRoute::Local => true,
            HostRoute::Internet => {
                timeout(JOIN_TIMEOUT, ep.online())
                    .await
                    .map_err(|_| "Relay unreachable · check your connection")?;
                false
            }
            HostRoute::Automatic => automatic_local_only(&ep, Duration::from_secs(6)).await,
        };
        match invite {
            Some(invite) => guest(&ep, invite, output, input).await,
            None => host(&ep, lan, output, input, *initial.expect("host setup")).await,
        }
    };
    let result = tokio::select! {
        result = session => result,
        _ = output.closed() => Ok(()),
    };
    ep.close().await;
    result
}

async fn guest(ep: &Endpoint, invite: Invite, output: &Output, input: &mut Input) -> Result<()> {
    let resume = random_token();
    let dial = |token| Link::connect(ep, &invite.addr, token, resume);
    let mut link = timeout(JOIN_TIMEOUT, dial(invite.token))
        .await
        .map_err(|_| "Host unreachable · ask for a fresh invite")?
        .map_err(|_| "Cannot join · check invite and game version")?;
    loop {
        while input.try_recv().is_ok() {}
        if let Err(cause) = link.follow(output, input).await {
            link.check_exit(cause, "Host closed the room")?;
        }
        pause(output);
        drop(link);
        let until = Instant::now() + RESUME_WINDOW;
        link = tokio::time::timeout_at(until, async {
            loop {
                tokio::time::sleep(Duration::from_millis(600)).await;
                if let Ok(Ok(link)) = timeout(Duration::from_secs(4), dial(resume)).await {
                    break link;
                }
            }
        })
        .await
        .map_err(|_| "Host disconnected")?;
    }
}

#[test]
fn group_counts_survive_coalescing_and_expire_with_receipts() {
    let mut r = Receipts::default();
    r.record(1, 4);
    r.record(3, 0);
    r.record(4, 1);
    assert_eq!(r.count(1), Some(4));
    assert_eq!(r.count(2), None);
    assert_eq!(r.count(3), Some(0));
    assert_eq!(r.count(4), Some(1));
    r.record(2, 7);
    let packet = codec::view(State::default(), &r).unwrap();
    let (_, mut view) = codec::read_view(&packet[4..]).unwrap();
    assert_eq!(view.count(2), Some(7));
    view.record(65, 5);
    assert_eq!(view.count(1), None);
    assert_eq!(view.count(2), Some(7));
    assert_eq!(view.count(65), Some(5));
    view.record(200, 1);
    assert!(view.groups.is_empty());
}
