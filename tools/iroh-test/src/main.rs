mod invite;
mod metrics;

mod traffic;

use anyhow::{Context, Result, ensure};
use invite::Invite;
use iroh::{Endpoint, EndpointAddr, RelayMode, endpoint::presets};
use metrics::Report;
use serde::Serialize;
use std::{
    io::{self, Write},
    process::ExitCode,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::time::timeout;

const ALPN: &[u8] = b"waryes/nettest/1";
const CONNECT: Duration = Duration::from_secs(30);
const RUN: Duration = Duration::from_secs(100);

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
enum Mode {
    Local,
    Auto,
    RelayOnly,
}

async fn endpoint(mode: Mode) -> Result<Endpoint> {
    let builder = Endpoint::builder(presets::Minimal).alpns(vec![ALPN.to_vec()]);
    let builder = match mode {
        Mode::Local => builder
            .relay_mode(RelayMode::Disabled)
            .clear_ip_transports()
            .bind_addr("127.0.0.1:0")?,
        Mode::RelayOnly => builder.relay_mode(RelayMode::Default).clear_ip_transports(),
        Mode::Auto => builder.relay_mode(RelayMode::Default),
    };
    let ep = builder.bind().await?;
    if mode != Mode::Local {
        timeout(CONNECT, ep.online()).await.context(
            "Could not reach an Iroh relay within 30 seconds. Check your internet connection.",
        )?;
    }
    Ok(ep)
}

fn invitation(ep: &Endpoint, mode: Mode) -> Result<Invite> {
    let relay = ep
        .addr()
        .relay_urls()
        .next()
        .context("No relay available")?
        .clone();
    println!("Host relay   {relay}");
    Ok(Invite::new(ep.id(), relay, mode == Mode::RelayOnly))
}

async fn serve(ep: &Endpoint, token: [u8; 16], mode: Mode, short: bool) -> Result<Report> {
    let incoming = timeout(Duration::from_secs(300), ep.accept())
        .await
        .context("Invite expired after five minutes. Host again for a new invite.")?
        .context("Endpoint closed")?;
    let conn = timeout(CONNECT, async { incoming.await })
        .await
        .context("Handshake timed out")??;
    timeout(RUN, traffic::host(ep, &conn, token, mode, short))
        .await
        .context("Test timed out waiting for the guest")?
}

async fn join(ep: &Endpoint, addr: EndpointAddr, token: [u8; 16], short: bool) -> Result<()> {
    let conn = timeout(CONNECT, ep.connect(addr, ALPN))
        .await
        .context("Couldn't reach the host. Ask for a fresh invite.")??;
    if !short {
        println!("Connected. Keep this window open for 65 seconds.");
    }
    timeout(RUN, traffic::guest(ep, &conn, token, short))
        .await
        .context("Test timed out waiting for the host")?
}

async fn self_test(mode: Mode) -> Result<Report> {
    let (host, guest) = tokio::try_join!(endpoint(mode), endpoint(mode))?;
    let (addr, token) = if mode == Mode::Local {
        (
            EndpointAddr::new(host.id()).with_ip_addr(host.bound_sockets()[0]),
            [0; 16],
        )
    } else {
        let invite = invitation(&host, mode)?;
        (Invite::parse(&invite.code())?.addr(), invite.token)
    };
    let result = tokio::try_join!(
        serve(&host, token, mode, true),
        join(&guest, addr, token, true),
    );
    tokio::join!(host.close(), guest.close());
    let (report, ()) = result?;
    ensure!(
        report.phases.iter().all(|p| match mode {
            Mode::Local => p.direct == p.frames,
            Mode::RelayOnly => p.relayed == p.frames,
            Mode::Auto => true,
        }),
        "Unexpected transport for {mode:?}"
    );
    Ok(report)
}

fn prompt(message: &str) -> Result<String> {
    print!("{message}");
    io::stdout().flush()?;
    let mut reply = String::new();
    ensure!(io::stdin().read_line(&mut reply)? > 0, "Input closed");
    Ok(reply.trim().to_owned())
}

fn save(report: &Report) -> Result<()> {
    let timestamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis();
    let name = format!("waryes-nettest-{timestamp}.json");
    let mut file = std::fs::File::create_new(&name)?;
    serde_json::to_writer_pretty(&mut file, report)?;
    println!(
        "Report saved to {}",
        std::env::current_dir()?.join(name).display()
    );
    Ok(())
}

async fn run(command: &str) -> Result<()> {
    let report = match command {
        "1" | "join" => {
            let code = prompt("Paste your invite and press Enter\n> ")?;
            let invite = Invite::parse(&code).context("Check that you copied the whole invite")?;
            let mode = if invite.relay_only {
                Mode::RelayOnly
            } else {
                Mode::Auto
            };
            println!("Connecting ({mode:?})...");
            let ep = endpoint(mode).await?;
            let result = join(&ep, invite.addr(), invite.token, false).await;
            ep.close().await;
            result?;
            println!("Test complete. The host has the results. You can close this window.");
            return Ok(());
        }
        "2" | "host" | "3" | "host-relay" => {
            let mode = if matches!(command, "3" | "host-relay") {
                Mode::RelayOnly
            } else {
                Mode::Auto
            };
            println!("Contacting Iroh ({mode:?})...");
            let ep = endpoint(mode).await?;
            let invite = invitation(&ep, mode)?;
            println!(
                "\nSend this one-use invite privately. It expires in five minutes.\n\n{}\n\nWaiting for your friend...",
                invite.code()
            );
            let result = serve(&ep, invite.token, mode, false).await;
            ep.close().await;
            result?
        }
        "self-test" => self_test(Mode::Local).await?,
        "self-test-auto" => self_test(Mode::Auto).await?,
        "self-test-relay" => self_test(Mode::RelayOnly).await?,
        "-h" | "--help" => {
            println!(
                "waryes-nettest [join | host | host-relay | self-test | self-test-auto | self-test-relay]"
            );
            return Ok(());
        }
        _ => anyhow::bail!("Choose 1, 2 or 3, or run with --help."),
    };
    println!(
        "\nTest complete in {:.1} s. Relay connections reporting rate limits | host {} | guest {}",
        report.elapsed_ms as f64 / 1000.,
        report.host_rate_limited_connections,
        report.guest_rate_limited_connections
    );
    if let Err(error) = save(&report) {
        eprintln!("Could not save report ({error}). Keep these on-screen results.");
    }
    Ok(())
}

#[tokio::main]
async fn main() -> ExitCode {
    println!("Waryes network test   v{}\n", env!("CARGO_PKG_VERSION"));
    let command = std::env::args().nth(1);
    let interactive = command.is_none();
    let result = match command {
        Some(c) => run(&c).await,
        None => {
            println!(
                "  1   Join a friend\n  2   Host a test (automatic)\n  3   Host a test (force relay)\n"
            );
            match prompt("Choose 1, 2 or 3 and press Enter > ") {
                Ok(c) => run(&c).await,
                Err(e) => Err(e),
            }
        }
    };
    if let Err(err) = &result {
        eprintln!("Test failed. {err:#}");
    }
    if interactive {
        let _ = prompt("\nPress Enter to exit.");
    }
    if result.is_ok() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

#[tokio::test]
async fn two_local_endpoints_deliver_each_frame_directly() {
    let report = self_test(Mode::Local).await.unwrap();
    assert_eq!(report.phases.len(), 4);
    for phase in report.phases {
        assert_eq!(phase.frames, 5);
        assert_eq!(phase.direct, 5);
        assert_eq!(phase.relayed, 0);
    }
}
