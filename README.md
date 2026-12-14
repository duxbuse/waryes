# Stellar Siege

Capture objectives and hold them to outscore the opposing army in this real-time strategy game.

## Play against the computer

Install [Bun](https://bun.sh/) and use a browser with WebGL 2. Run these commands from the repository root.

```sh
(cd shared && bun install --frozen-lockfile)
(cd web && bun install --frozen-lockfile && bun run dev)
```

Open the address printed by Vite, usually [localhost:5173](http://localhost:5173). Skirmishes run in the browser without an account or game server.

1. Choose **Skirmish**, keep the defaults and click **Start Battle** to open deployment.
2. Click **Deploy starter group**. Your units are already selected.
3. Right-click an objective to plan a move, then click **Start Battle** to begin.

## Try multiplayer on one computer

From the repository root, use the packages installed above and OpenSSL to start a local guest server. Guests use built-in decks. The server requires a database address at startup, so the command supplies a placeholder.

```sh
(cd web && bun run build)
(cd server && bun install --frozen-lockfile && \
  SERVER_HOST=127.0.0.1 PORT=3001 ALLOWED_ORIGIN=http://127.0.0.1:3001 \
  JWT_SECRET="$(openssl rand -hex 32)" DATABASE_URL=postgres://guest:guest@127.0.0.1:1/guest \
  REDIS_URL='' bun start)
```

Open [127.0.0.1:3001](http://127.0.0.1:3001) in a regular window and a private window. In one, choose **Skirmish → Host Online**. In the other, choose **Join Game** and enter the lobby code. Once both players click **Ready**, the host selects **Start Game**.

Press **Ctrl+C** in the terminal to stop either server.
