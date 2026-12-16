# Stellar Siege

Capture objectives and hold them to outscore the opposing army in this real-time strategy game.

## Archived TypeScript version

This branch preserves the browser game, shared simulation and multiplayer server for reference. Active development continues in Rust on [main](https://github.com/duxbuse/waryes/tree/main).

## Play against the computer in a browser

Install [Bun](https://bun.sh/) and use a browser with WebGL 2. Run these commands from the repository root.

```sh
(cd shared && bun install --frozen-lockfile)
(cd web && bun install --frozen-lockfile && bun run dev)
```

Open the address printed by Vite, usually [localhost:5173](http://localhost:5173). Skirmishes run in the browser without an account or game server.

Press **F3** during deployment or battle to check the active GPU. On Linux with NVIDIA, the launcher requests PRIME offload. When `BROWSER` specifies Chrome or Chromium, the launcher uses a separate game profile so another browser window cannot select the GPU for it. Decks and settings are local to each profile. Use `BROWSER=none bun run dev` and open the address in your usual profile to access earlier saves.

1. Choose **Skirmish**, keep the defaults and click **Start Battle** to open deployment.
2. Click **Deploy starter group**. Your units are already selected.
3. Right-click an objective to plan a move, then click **Start Battle** to begin.

Each starter has three presets under **Groups**. The first buys the core of the opening. **Deploy starter group** adds support around that core and leaves at least 100 credits on a fresh start. The other two presets each fit one 200-credit payout. Clone a starter in the **Armoury** to change its groups or add a fourth.

The default 100 km map allows up to 100 minutes of regulation play. Choose 10 km for a shorter game or 125 km for a longer one. A close contest can add 30 seconds of overtime.

The number beside each flag is its payout every four seconds. Hold anywhere inside the outline to capture it. An opponent inside the same outline stops scoring, even from the opposite riverbank. The victory target scales with the points on the map.

Both sides receive 200 credits each minute. Choose **Plan wave**, pick units and click their destinations, then **Confirm** to send them together when you can afford them. Unspent credits carry over.

Every infantry order buys a squad and its transport. Select the vehicle and press **E** to unload. Select a squad and right-click a friendly transport to board again. **Sell** sends an empty unarmed vehicle back to the nearest friendly entry for a full vehicle refund. **Stop return** cancels the trip.

During initial deployment, cards marked **+1 km**, **+2 km** or **+3 km** can start that far beyond your deployment line. A transport inherits the squad’s distance. Independent vehicles use their own rating. Later reinforcements enter at the normal entry points.

Optics set maximum sight. Stealth and cover reduce detection distance. Dismounted squads see farther into cover. Firing briefly makes a unit easier to spot.

Any friendly unit can spot for the whole team. Allies can engage that contact within range. Direct fire needs a clear path. Right-click a building to attack a spotted occupant.

In the **Armoury**, choose a squad and pick one of the transports offered by its division. The pair uses one squad card and one slot. The price in credits includes both units. Use **Load** to review older decks and choose any missing mounts. **Simulate both sides** tests your deck against the same opponent from each starting position.

## Try multiplayer on one computer

From the repository root, use the packages installed above and OpenSSL to start a local guest server. Guests can select starter decks or decks saved in their browser. The server requires a database address at startup, so the command supplies a placeholder.

```sh
(cd web && bun run build)
(cd server && bun install --frozen-lockfile && \
  SERVER_HOST=127.0.0.1 PORT=3001 ALLOWED_ORIGIN=http://127.0.0.1:3001 \
  JWT_SECRET="$(openssl rand -hex 32)" DATABASE_URL=postgres://guest:guest@127.0.0.1:1/guest \
  REDIS_URL='' bun start)
```

Open [127.0.0.1:3001](http://127.0.0.1:3001) in a regular window and a private window. In one, choose **Skirmish → Host Online**. In the other, choose **Join Game** and enter the lobby code. Once both players click **Ready**, the host selects **Start Game**.

Press **Ctrl+C** in the terminal to stop either server.
