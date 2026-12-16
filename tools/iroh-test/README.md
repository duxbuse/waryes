# Waryes network test

Check whether two players can connect through Iroh and how the connection handles a game's worth of traffic. This standalone experiment sends synthetic data. It needs neither a game installation nor a separate match server.

## Run with a friend

1. Use the same build on both machines, ideally on different home networks. Extract the downloaded archive. On Windows 10 or 11 x64, double-click **waryes-nettest.exe**. On Linux x64, open a terminal in the extracted folder and run `./waryes-nettest`.
2. **Host** chooses **2** and sends the single line beginning with `wy1a.` privately to the guest. It expires after five minutes of waiting or when the host exits.
3. **Guest** chooses **1**, pastes the entire line and presses Enter. Leave both windows open for about 65 seconds. On Windows, avoid selecting text in the console while the test runs, as this can pause the program.
4. The host saves `waryes-nettest-<timestamp>.json` in the working directory and prints its path. Keep this file.
5. Open the program again. The host chooses **3** for a relay-only comparison. Send the new `wy1r.` invite. The guest still chooses **1**. A rate-limit notice can end this run early.

An invite should only go to someone you trust. In automatic mode the peers exchange network addresses to find a direct route. The invite contains an ephemeral public ID, relay region and one-use token. Reports exclude invite codes, endpoint IDs, tokens and player IP addresses. Each session uses a new identity. The program accepts a single connection and exits after a run. If a connection fails, create a new invite.

Both online modes need outbound access to Iroh's public relays for the initial connection. There is no account, port forwarding step or separate networking tool. The locally built Windows binary is unsigned. Verify the source and checksum before running it. If local policy blocks the binary, build from source on a trusted machine.

## Read the results

- **Path changes** record the host's selected Iroh path at the start of each 100 ms update. A relay at the start followed by sustained direct samples shows the handoff worked. A listed host relay alone does not indicate relayed gameplay. Selection is sampled, not a per-packet trace.
- **Round trip** starts immediately before the host writes a complete update. The guest replies after it has read that update. The host measures elapsed time through receipt of the reply. Compare the median, 95th percentile and worst case. No clock synchronisation is needed.
- **Guest gaps** are the intervals between complete updates as observed by the guest. Expect roughly 100 ms. Repeated gaps above 250 ms warrant investigation. This is a diagnostic threshold, not a verdict on playability.
- **Rate limits** count relay connections that reported throttling, at most once per connection. If the host detects a notice while still relayed, it stops adding load and records `stopped_on_rate_limit`. Later phases can be absent, and the last phase can be partial. A warning does not identify a fixed bandwidth cap. See [Iroh rate limiting](https://docs.iroh.computer/relays/rate-limiting).
- **Decision**. Compare the automatic and forced results from the same pair. If direct holds up but the relay falls behind, test smaller updates and a closer relay before relying on fallback for matches. A local self-test cannot establish how two home routers will behave.

## Traffic profile

A single reliable, ordered bidirectional QUIC stream carries ten updates per second and small guest replies. Updates continue while previous replies are in flight. The sizes approximate historical per-player snapshot volumes from the retired browser game. No real game state is sent and no compression occurs here.

| Stage | Seconds | Bytes per update | Target kB/s |
| --- | ---: | ---: | ---: |
| Warm-up and path selection | 10 | 64 | 0.64 |
| Compressed-size estimate | 20 | 2,500 | 25 |
| Typical raw snapshot | 30 | 8,000 | 80 |
| Peak raw snapshot | 5 | 13,600 | 136 |

A full run sends 650 updates or 3,586,400 bytes plus replies and transport overhead. These are target application rates. Slow writes can stretch the run. The test does not measure rendering, gameplay input latency, packet loss, reconnects or a final replication protocol.

## Build and check

Run in `tools/iroh-test` with stable Rust and the native C toolchain for the target. The lockfile pins dependencies. Build on each OS to get `target/release/waryes-nettest` or `target/release/waryes-nettest.exe`.

```sh
cargo test --locked
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo build --release --locked
```

The tests include a loopback-only UDP connection. For a short diagnostic with two local endpoints, use `self-test` (offline loopback), `self-test-auto` (public relay and automatic path selection) or `self-test-relay` (public relay only). The two online diagnostics exchange five updates per stage unless throttling stops the test. Their samples are too small for a sustained throughput claim.

```sh
./target/release/waryes-nettest self-test
./target/release/waryes-nettest self-test-auto
./target/release/waryes-nettest self-test-relay
```

The `host`, `host-relay` and `join` arguments bypass the menu. Join reads an invite from standard input so it stays out of the shell's argument history.
