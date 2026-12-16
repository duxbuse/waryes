use anyhow::{Context, Result, ensure};
use iroh::{
    Endpoint,
    endpoint::{Connection, RecvStream, SendStream},
};
use tokio::{
    sync::mpsc,
    time::{self, Duration, Instant, MissedTickBehavior},
};

use crate::{
    Mode,
    metrics::{Change, Path, Report, Samples},
};

// Each tuple gives the phase name, total frame size, and how many 100 ms ticks to send.
// The short diagnostic uses the same wire format and only five ticks of each size.
const PHASES: [(&str, usize, usize); 4] = [
    ("Warm-up", 64, 100),
    ("Compressed", 2500, 200),
    ("Typical", 8000, 300),
    ("Peak", 13600, 50),
];

fn schedule(short: bool) -> impl Iterator<Item = (&'static str, usize, usize)> {
    PHASES
        .into_iter()
        .map(move |(name, size, count)| (name, size, if short { 5 } else { count }))
}

fn path(conn: &Connection) -> Path {
    match conn.paths().iter().find(|p| p.is_selected()) {
        Some(p) if p.is_ip() => Path::Direct,
        Some(p) if p.is_relay() => Path::Relay,
        _ => Path::Unknown,
    }
}

fn notices(endpoint: &Endpoint) -> u64 {
    endpoint.metrics().socket.relay_conns_ratelimited.get()
}

const STOP: [u8; 4] = u32::MAX.to_be_bytes();

fn stop_for_limit(route: Path, rate_limited_connections: u64) -> bool {
    route == Path::Relay && rate_limited_connections > 0
}

struct Sent {
    when: Instant,
    path: Path,
}

async fn transmit(
    ep: &Endpoint,
    conn: &Connection,
    tx: &mut SendStream,
    short: bool,
    sent: mpsc::UnboundedSender<Sent>,
) -> Result<()> {
    let mut tick = time::interval(Duration::from_millis(100));
    tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let mut seq: u32 = 0;
    for (_, bytes, count) in schedule(short) {
        let mut frame = vec![0x57; bytes];
        for _ in 0..count {
            tick.tick().await;
            frame[..4].copy_from_slice(&seq.to_be_bytes());
            let route = path(conn);
            if stop_for_limit(route, notices(ep)) {
                tx.write_all(&STOP).await?;
                return Ok(());
            }
            sent.send(Sent {
                when: Instant::now(),
                path: route,
            })
            .context("Reply reader stopped")?;
            tx.write_all(&frame).await?;
            seq += 1;
        }
    }
    Ok(())
}

async fn measure(
    rx: &mut RecvStream,
    mut sent: mpsc::UnboundedReceiver<Sent>,
    started: Instant,
    report: &mut Report,
) -> Result<()> {
    let mut seq: u32 = 0;
    for (name, bytes, count) in schedule(report.self_test) {
        println!(
            "\n{name} | {} bytes/sec for {:.1} s",
            bytes * 10,
            count as f32 / 10.
        );
        let mut samples = Samples::default();
        for _ in 0..count {
            // A successful early return by the sender signals a relay limit.
            // Transport errors instead cancel both futures via try_join!.
            let Some(frame) = sent.recv().await else {
                report.stopped_on_rate_limit = true;
                break;
            };
            if report
                .path_changes
                .last()
                .is_none_or(|change| change.path != frame.path)
            {
                let at_ms = frame.when.duration_since(started).as_millis() as u64;
                println!("  +{:.1} s   {:?}", at_ms as f64 / 1000., frame.path);
                report.path_changes.push(Change {
                    at_ms,
                    path: frame.path,
                });
            }
            let mut ack = [0; 8];
            rx.read_exact(&mut ack)
                .await
                .context("Lost connection waiting for a reply")?;
            ensure!(ack[..4] == seq.to_be_bytes(), "Unexpected reply sequence");
            samples.paths.push(frame.path);
            samples.rtt_us.push(frame.when.elapsed().as_micros() as u64);
            if seq != 0 {
                samples
                    .gaps_us
                    .push(u32::from_be_bytes(ack[4..].try_into()?) as u64);
            }
            seq += 1;
        }
        if !samples.rtt_us.is_empty() {
            let phase = samples.summary(name, bytes);
            phase.print();
            report.phases.push(phase);
        }
        if report.stopped_on_rate_limit {
            println!("Stopped early. The relay reported rate limiting. Results are partial.");
            break;
        }
    }
    Ok(())
}

pub async fn host(
    ep: &Endpoint,
    conn: &Connection,
    token: [u8; 16],
    mode: Mode,
    short: bool,
) -> Result<Report> {
    let (mut tx, mut rx) = conn.accept_bi().await?;
    let mut supplied = [0; 16];
    rx.read_exact(&mut supplied).await?;
    ensure!(
        token == supplied,
        "Incorrect invite token. Start a fresh test."
    );
    println!("Guest connected. Keep both windows open.");
    let mut report = Report {
        mode,
        self_test: short,
        host_relay: ep.addr().relay_urls().next().map(ToString::to_string),
        path_changes: vec![],
        phases: vec![],
        stopped_on_rate_limit: false,
        host_rate_limited_connections: 0,
        guest_rate_limited_connections: 0,
        elapsed_ms: 0,
    };
    let started = Instant::now();
    // At most one timestamp per scheduled frame (650 total). Do not wait for an
    // acknowledgement before sending the next tick, even if RTT exceeds 100 ms.
    let (sent, received) = mpsc::unbounded_channel();
    tokio::try_join!(
        transmit(ep, conn, &mut tx, short, sent),
        measure(&mut rx, received, started, &mut report)
    )?;
    report.elapsed_ms = started.elapsed().as_millis() as u64;
    let mut guest_notices = [0; 8];
    rx.read_exact(&mut guest_notices).await?;
    rx.read_to_end(0).await?;
    report.guest_rate_limited_connections = u64::from_be_bytes(guest_notices);
    report.host_rate_limited_connections = notices(ep);
    tx.finish()?;
    ensure!(tx.stopped().await?.is_none(), "Guest stopped receiving");
    Ok(report)
}

pub async fn guest(ep: &Endpoint, conn: &Connection, token: [u8; 16], short: bool) -> Result<()> {
    let (mut tx, mut rx) = conn.open_bi().await?;
    tx.write_all(&token).await?;
    let mut seq: u32 = 0;
    let mut last: Option<Instant> = None;
    'phases: for (name, bytes, count) in schedule(short) {
        if !short {
            println!("  {name} ({:.0} s)", count as f32 / 10.);
        }
        let mut frame = vec![0; bytes];
        for _ in 0..count {
            rx.read_exact(&mut frame[..4])
                .await
                .context("Host disconnected. Check the invite and retry.")?;
            if frame[..4] == STOP {
                if !short {
                    println!("Stopped early. The relay reported rate limiting.");
                }
                break 'phases;
            }
            rx.read_exact(&mut frame[4..]).await?;
            let now = Instant::now();
            let gap = last.map_or(0, |t| now.duration_since(t).as_micros() as u32);
            last = Some(now);
            ensure!(
                frame[..4] == seq.to_be_bytes(),
                "Unexpected update sequence"
            );
            let mut ack = [0; 8];
            ack[..4].copy_from_slice(&seq.to_be_bytes());
            ack[4..].copy_from_slice(&gap.to_be_bytes());
            tx.write_all(&ack).await?;
            seq += 1;
        }
    }
    tx.write_all(&notices(ep).to_be_bytes()).await?;
    tx.finish()?;
    rx.read_to_end(0).await?;
    Ok(())
}

#[test]
fn stop_loading_a_throttled_relay_but_allow_a_direct_path() {
    assert!(stop_for_limit(Path::Relay, 1));
    assert!(!stop_for_limit(Path::Direct, 1));
    assert!(!stop_for_limit(Path::Relay, 0));
}

#[test]
fn full_schedule_is_bounded_and_ticks_at_ten_hz() {
    let duration = schedule(false).map(|(_, _, n)| n).sum::<usize>();
    let bytes = schedule(false).map(|(_, size, n)| size * n).sum::<usize>();
    assert_eq!(duration, 650);
    assert_eq!(bytes, 3_586_400);
}
