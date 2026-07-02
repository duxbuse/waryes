# JSON Mode Guide

JSON Mode lets an agent run real server-authoritative gameplay from a terminal without driving the browser UI. The interface is newline-delimited JSON: write one JSON action per line to stdin and read one JSON event or response per line from stdout.

## When Agents Should Use It

Use JSON Mode as part of testing when a change affects server-authoritative gameplay, multiplayer command handling, AI-vs-player behavior, simulation event output, capture/win conditions, reinforcements, movement, attack orders, or any flow where browser automation would mainly be exercising the UI shell around the same match logic.

JSON Mode does not replace UI, rendering, or input-device tests. Pair it with browser or visual checks when the change affects the client presentation, screen flow, or mouse/keyboard interactions.

For gameplay changes, run the JSON Mode suite from `server/`:

```powershell
bun run test:json-mode
```

## Terminal Help

Use the CLI help and in-session help action to discover the protocol:

```powershell
bun run json-mode -- --help
```

```json
{"requestId":"help-1","action":"help"}
```

## Session Modes

- `agent-vs-ai`: one external agent controls the player side while the existing game AI controls the opponent. This is the first implementation priority.
- `two-agent`: two external agents control opposing slots through the same action and observation protocol. This remains required full scope after the first milestone.

## Observation Views

- `player`: default. Shows only information available to the controlled player plus public match state.
- `observer`: explicit opt-in for diagnostics and test assertions.
- `omniscient`: explicit opt-in full-state view for deep debugging.

## Event Detail

Named profiles:

- `summary`: lifecycle, accepted/rejected actions, snapshots on request, victory/failure.
- `gameplay`: summary plus command outcomes, spawned/destroyed units, capture-zone changes, score changes, visible combat outcomes, and per-step tick summaries.
- `diagnostic`: gameplay plus deeper categories selected by the caller.

Optional categories:

- `combat`
- `movement`
- `economy`
- `visibility`
- `commands`
- `rng`
- `performance`

## Request Correlation

Every action may include `requestId`. Direct responses should echo it.

```json
{"requestId":"turn-42-move-1","action":"move","playerId":"agent","unitIds":["unit_7"],"target":{"x":40,"z":12}}
```

```json
{"type":"action_accepted","requestId":"turn-42-move-1","tick":120,"action":"move"}
```

In `two-agent` mode, include `playerId` on command-bearing actions and player snapshots so each external agent can target its own slot explicitly.

## Core Actions

### start_session

Starts a JSON Mode session.

```json
{"requestId":"start-1","action":"start_session","mode":"agent-vs-ai","mapSize":"small","seed":12345,"detail":{"profile":"gameplay"}}
```

### snapshot

Requests a current observation.

```json
{"requestId":"snapshot-1","action":"snapshot","view":"player"}
```

### step

Advances manual simulation time.

```json
{"requestId":"step-60","action":"step","ticks":60}
```

### wait

Agent-level no-op that can optionally step time.

```json
{"requestId":"wait-1","action":"wait","ticks":30}
```

### queue_reinforcement

Queues a reinforcement using stable domain fields.

```json
{"requestId":"reinforce-1","action":"queue_reinforcement","entryPointId":"resupply_north","unitType":"sdf_trooper","target":{"x":20,"z":10},"moveType":"normal"}
```

### move

Moves owned units.

```json
{"requestId":"move-1","action":"move","unitIds":["unit_1","unit_2"],"target":{"x":40,"z":12},"queue":false}
```

### attack

Orders owned units to attack a visible target.

```json
{"requestId":"attack-1","action":"attack","unitIds":["unit_1"],"targetUnitId":"enemy_3"}
```

### set_detail_profile

Changes observability without restarting the match.

```json
{"requestId":"detail-1","action":"set_detail_profile","profile":"diagnostic","categories":["combat","rng"]}
```

### raw_command

Advanced diagnostic escape hatch for submitting a raw internal command. Normal agents should avoid this.

```json
{"requestId":"raw-1","action":"raw_command","command":{"type":6,"tick":10,"playerId":"agent","unitIds":[]}}
```

### quit

Ends the process intentionally.

```json
{"requestId":"quit-1","action":"quit"}
```

## Rejections

Invalid actions should not terminate the session. They should emit `action_rejected`.

```json
{"type":"action_rejected","requestId":"bad-1","tick":90,"code":"unknown_action","message":"Unsupported action: fly_to_moon"}
```

## Recording

Stdout is the primary transcript. Durable recording is explicit:

```powershell
bun run json-mode -- --record .scratch/json-mode/runs/smoke.ndjson
```

## Example Transcript

This short agent-vs-AI playthrough shows the core loop:

```json
{"requestId":"start-1","action":"start_session","mode":"agent-vs-ai","mapSize":"small","seed":42,"detail":{"profile":"gameplay"}}
{"type":"session_started","requestId":"start-1","mode":"agent-vs-ai","mapSize":"small","seed":42}
{"requestId":"snapshot-1","action":"snapshot","view":"player"}
{"type":"state_snapshot","requestId":"snapshot-1","view":"player"}
{"requestId":"move-1","action":"move","unitIds":["unit_0"],"target":{"x":20,"z":10},"queue":false}
{"type":"action_accepted","requestId":"move-1","action":"move"}
{"requestId":"step-1","action":"step","ticks":1}
{"type":"tick_update","requestId":"step-1","commands":[{"playerId":"agent","unitIds":["unit_0"]},{"playerId":"enemy","unitIds":["unit_1"]}]}
{"type":"step_completed","requestId":"step-1","ticks":1}
{"requestId":"bad-1","action":"fly_to_moon"}
{"type":"action_rejected","requestId":"bad-1","code":"unknown_action","message":"Unsupported action: fly_to_moon"}
{"requestId":"quit-1","action":"quit"}
{"type":"session_ended","requestId":"quit-1","reason":"quit"}
```

## First Playthrough Loop

1. Run `bun run json-mode -- --help`.
2. Start `agent-vs-ai` with a deterministic seed and `gameplay` detail.
3. Request a player snapshot.
4. Queue a reinforcement or move visible owned units.
5. Step 60 ticks.
6. Inspect gameplay events.
7. Submit one intentionally invalid action and verify `action_rejected`.
8. Continue stepping and acting until victory, defeat, or an explicit test stop.
