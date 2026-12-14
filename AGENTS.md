# Development

- Start with the smallest failing test, make it pass, then refactor. Use descriptive names and explicit dependencies.
- Keep structural and behavioural changes in separate commits. Make structural changes first and test before and after.
- For meaningful changes, create a throwaway HTML review in `.scratch/` showing the change and verification.
- Keep issues local in `.scratch/<feature>/PRD.md` and `.scratch/<feature>/issues/NN-slug.md`. Use a `Status:` line with `needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human` or `wontfix`. Append discussion under `## Comments`.

## Game and checks

The browser renders player snapshots. The skirmish worker and multiplayer server run the same rules in `shared/src/simulation`. Game data lives in `shared/src/data`.

- From `server/`, run `bun run test:headless` for skirmish, balance, tournament and map checks. Use `bun run headless -- --help` for JSON examples. Record inputs with `bun run headless -- --record orders.ndjson` and replay with `bun run headless < orders.ndjson`.
- To check starter decks against the 33% overall win-rate floor, pipe `{"action":"tournament","seeds":[45,1700,3200,5400,7400,9200],"workers":4}` into `bun run headless`. Save stdout for `resume`. Verify balance on fresh seeds too.
- For lobbies and reconnects use `JWT_SECRET="$(openssl rand -hex 32)" DATABASE_URL=postgres://guest:guest@127.0.0.1:1/guest bun test tests/MultiplayerServer.test.ts` from `server/`.
- From `web/`, run `bun run test` for unit tests, `bun run test:e2e` for browser flows and `bun run build && bun run check:bundle` for delivery checks.
