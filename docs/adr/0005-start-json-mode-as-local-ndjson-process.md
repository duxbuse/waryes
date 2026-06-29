# Start JSON Mode as a Local NDJSON Process

JSON Mode will start as a local newline-delimited JSON process interface over stdin and stdout rather than a WebSocket or HTTP API. Agents need a deterministic, scriptable way to create sessions, receive snapshots and events, and submit commands without browser automation, auth setup, CORS, ports, or a custom socket client; the process still wraps the real server-authoritative gameplay simulation so the transport simplicity does not create a separate game model.

JSON Mode sessions will default to manual time advancement rather than the live server's real-time 60 Hz interval. Tests and agent playthroughs need to run faster than wall clock and stop exactly at decision points, so callers advance the simulation with explicit step requests while real-time ticking remains a later optional mode.

JSON Mode will support configurable event detail profiles instead of one fixed stream. The default should stay concise for ordinary playthroughs, while callers can opt into deeper gameplay or diagnostic events when they need to understand specific behavior without changing the simulation path. Event detail will be configured with named profiles such as `summary`, `gameplay`, and `diagnostic`, plus optional category toggles such as `combat`, `movement`, `economy`, `visibility`, `commands`, `rng`, and `performance`.

JSON Mode will default to player-limited observations rather than omniscient state. Agents running realistic playthroughs should see the same class of information a player is allowed to know, while explicit observer or omniscient options can be used for diagnostics, assertions, and test harnesses.

JSON Mode will support both agent-vs-AI and two-agent sessions. The first implementation will prioritize agent-vs-AI because the existing game AI can create useful pressure for solo agent playthroughs sooner. In agent-vs-AI mode, one external agent controls a player slot while the existing game AI drives the opponent; in two-agent mode, two external agents control opposing slots through the same protocol.

JSON Mode will expose a stable agent-facing action vocabulary above raw `GameCommand` enum objects. Normal agents should submit domain actions such as moving, attacking, waiting, stepping, taking snapshots, changing detail profiles, and queueing reinforcements; raw command submission can remain an advanced diagnostic escape hatch. The feature will also include an agent interaction guide, similar in spirit to a `SKILL.md`, that documents this vocabulary, expected observations, and safe playthrough patterns.

The terminal entry point for JSON Mode must expose CLI-style help, including `--help` and an in-protocol help action, so agents can discover supported actions, detail profiles, mode options, and examples from the command line without opening the guide first.

Invalid or unauthorized JSON Mode actions should fail loudly as structured `action_rejected` events while keeping the session alive. Rejections should include a stable code, message, `requestId` when provided, and current tick; the process should terminate only for unrecoverable input framing failures, internal fatal errors, or an explicit quit action.

Every inbound JSON Mode action should support an optional caller-supplied `requestId`. Direct response events such as `action_accepted`, `action_rejected`, `snapshot`, and `help` should echo that value so agents can correlate outputs to inputs; a separate session-level trace id may be emitted at startup but should not replace per-action `requestId`.

JSON Mode will treat stdout NDJSON as the primary transcript and will not write run transcripts to disk by default. Durable replay or debug artifacts should be opt-in through an explicit recording option such as `--record <path>`, which prevents routine fast playthroughs from creating noisy files.