# Stellar Siege Multiplayer Server

WebSocket server for Stellar Siege multiplayer functionality.

## Requirements

- Bun (https://bun.sh)

## Quick Start

```bash
# From the server directory
bun start

# Or with auto-reload during development
bun dev
```

The server will start on `ws://localhost:3001`

## Features

- Game code generation (XXXX-NNNN format)
- Lobby creation and management
- Real-time player synchronization
- 30-second reconnection window
- Host privileges (kick players, start game)
- HTTP endpoint for lobby browsing: `http://localhost:3001/lobbies`
- Rate limiting protection against message floods

## Environment Variables

- `PORT` - Server port (default: 3001)
- `VICTORY_POINTS` - Positive integer live-match score limit (default: 2000)
- `BATTLE_TIME_LIMIT_SECONDS` - Optional positive integer limit on active battle time. The team ahead when time expires wins. An even score is a draw.

## Architecture

### WebSocket Messages

**Client → Server:**
- `create_lobby` - Create a new game lobby with an optional map seed
- `join_lobby` - Join existing lobby by code
- `leave_lobby` - Leave current lobby
- `update_state` - Update player state (team, deck, ready)
- `kick_player` - Kick a player (host only)
- `start_game` - Start the game (host only)
- `deployment_ready` - Confirm that the player is ready to start the battle
- `game_command` - Submit deployment, movement, combat, transport, or reinforcement orders for server validation
- `forfeit_match` - End the issuing player's active match with a win for the opponent
- `reconnect` - Reclaim a disconnected seat with its lobby code, player ID, and private `resumeToken`
- `game_state_update` - Relay state for legacy matches

**Server → Client:**
- `lobby_created` - Lobby creation confirmed with a private credential for the host seat
- `lobby_joined` - Lobby join confirmed with a private credential for the joining seat
- `player_joined` - Another player joined
- `player_left` - Player left lobby
- `player_updated` - Player state changed
- `game_starting` - Game is starting
- `phase_change` - Enter deployment or battle
- `state_snapshot` - Apply the units visible to this player and the public match state
- `reconnect_accepted` - Restore the original lobby, match setup, and the reconnecting player's snapshot
- `reconnect_rejected` - Report an unavailable or expired reconnect slot
- `game_event` - Report unit destruction, a reconnect pause or resume, or a final result
- `kicked` - You were kicked
- `error` - Error occurred
- `player_disconnected` - Player disconnected
- `player_reconnected` - Player reconnected
- `rate_limit_exceeded` - Message rate limit exceeded

The server starts the battle when both players confirm deployment readiness or the deployment timer expires. Each snapshot carries the recipient’s credits and remaining deck units during deployment and battle. Reinforcement orders reserve credits and deck stock when accepted and arrive one at a time at each friendly resupply point, three seconds apart. The public state in each snapshot carries capture-zone ownership and both teams’ scores.

During battle, the server validates attack orders against the issuing player’s units and their team’s vision. Visible unit health comes from server snapshots. A `unit_destroyed` event goes to the destroyed unit’s team and opponents with sight of its position.

During battle, selected infantry board when ordered to a friendly transport with room. Selecting your loaded transport and pressing E unloads its passengers. The server records mounted infantry and sends passenger counts to the transport’s team. Infantry return to battlefield snapshots at their server-assigned exit positions, subject to vision.

The server pauses a live match for up to 30 seconds when a player disconnects. The active match tab keeps its private seat credential through a reload and sends it to reclaim the same player slot. Quitting or surrendering during battle awards the result to the opposing player. Both browsers receive the server's outcome, score, and duration.

### Rate Limiting

The server implements per-connection rate limiting using a token bucket algorithm to protect against message floods and denial-of-service attacks.

**Rate Limits by Message Type:**

| Message Type | Limit | Time Window |
|--------------|-------|-------------|
| `game_command` | 60 messages | per minute |
| `update_state`, `game_state_update`, `deployment_ready` | 30 messages | per minute |
| `create_lobby`, `join_lobby`, `leave_lobby` | 10 messages | per minute |
| `kick_player`, `start_game` | 5 messages | per minute |
| `reconnect` | unlimited | (not rate limited) |

**Rate Limit Exceeded Response:**

When a client exceeds the rate limit, the server responds with:

```json
{
  "type": "rate_limit_exceeded",
  "messageType": "game_command",
  "retryAfter": 1000
}
```

- `messageType`: The type of message that was rate limited
- `retryAfter`: Milliseconds to wait before retrying (when next token available)

**Implementation Details:**

- Rate limits are enforced per WebSocket connection
- Token bucket algorithm allows bursts while maintaining average rate
- Rate limit state is automatically cleaned up when connection closes
- Reconnection attempts are never rate limited to allow quick recovery

**Adjusting Rate Limits:**

To modify rate limits, edit the `RateLimiter` constructor calls in `server.ts`:

```typescript
// Example: Increase game command limit to 120 per minute
this.rateLimitGameCommand = new RateLimiter(120, 60000);
```

Parameters: `new RateLimiter(capacity, windowMs)`
- `capacity`: Maximum tokens (messages allowed per window)
- `windowMs`: Time window in milliseconds

## Testing

Start the server and connect from the game client:

1. Start server: `bun start`
2. Start game client: `cd ../web && bun run dev`
3. Click "JOIN GAME" or create lobby from Skirmish Setup

## Troubleshooting

**Server won't start:**
- Check if port 3001 is already in use
- Ensure Bun is installed: `bun --version`

**Clients can't connect:**
- Verify server is running on correct port
- Check firewall settings
- Ensure WebSocket URL in client matches server address
