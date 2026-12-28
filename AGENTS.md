# Development

- Start with the smallest failing test, make it pass, then refactor. Use descriptive names and explicit dependencies.
- Keep structural and behavioural changes in separate commits. Make structural changes first and test before and after.
- For meaningful changes, create a throwaway HTML review in `.scratch/` showing the change and verification.
- Keep issues local in `.scratch/<feature>/PRD.md` and `.scratch/<feature>/issues/NN-slug.md`. Use a `Status:` line with `needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human` or `wontfix`. Append discussion under `## Comments`.

## Game and checks

The root Cargo workspace is the game. The Bevy client in `client/` renders a filtered player view. Skirmishes, the Iroh host in `net/` and the headless driver in `rules/examples/conquest.rs` all run `rules/src/`. The separate network experiment in `tools/iroh-test/` has its own manifest and lockfile.

- Run from the repository root with `cargo run --locked --release`. Add `-- --solo` for skirmish deployment.
- Edit game data in `data/`. Keep starter deck references as stable IDs. Run `python3 rules/src/catalog/export.py` to regenerate the embedded catalogue and `python3 rules/src/catalog/export.py --check` to verify it. Include the generated JSON with source changes.
- Run `cargo fmt --all --check`, `cargo clippy --release --locked --workspace --all-features --all-targets -- -D warnings` and `cargo test --release --locked --workspace --all-targets --all-features`. Add `-- --include-ignored --skip internet_room` for full local matches. Local multiplayer tests need UDP. The separate `internet_room` test uses a public relay.
- Build the headless driver with `cargo build --locked --release --example conquest`. Use `target/release/examples/conquest --help` for JSON requests, `--record orders.ndjson` for recording and standard input for replay. Check maps with `{"action":"validate_maps"}`.
- To check the 33% overall win-rate floor, pipe `{"action":"tournament","map":0,"seeds":[45,1700,3200,5400,7400,9200],"workers":4}` into the driver. Save stdout for `resume`. Verify balance on fresh seeds too.
- See [README.md](README.md) for desktop playtests and packaging. Rebuild without the playtest feature before distribution.

## Stable releases

After publishing a stable release, [update the local Linux desktop installation](README.md#after-publishing-a-stable-release) before reporting the release complete. Both shortcut actions use `~/.local/opt/stellar-siege/stellar-siege`. Verify the installed files, launch both actions and check that decks and settings are unchanged. Record the results in the release review. If blocked, report the published and installed versions separately and flag the desktop update as pending.
