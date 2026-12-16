# Stellar Siege · Conquest

Stellar Siege is a real-time strategy game written in Rust with Bevy and Iroh. Play offline against the CPU or host a private match for up to ten players. All five maps use the same rules for skirmishes, multiplayer and headless matches.

## Play on Linux

If you have the Linux archive, extract it and run `./stellar-siege` in the extracted folder. See [START-HERE.txt](START-HERE.txt) for controls, joining a friend and managing decks.

To build from the repository root, install stable Rust (tested on 1.100.1), a C/C++ toolchain, pkg-config, the Wayland, X11 and xkbcommon development files and a Vulkan-capable graphics driver. The lockfile pins Bevy 0.20.1 and Iroh 1.7.0.

```sh
cargo run --locked --release
```

Choose **Skirmish → Deploy vs CPU** or run `cargo run --locked --release -- --solo` to go straight to deployment. Press **P** to buy an opening, press **Home** to see all flags, right-click a flag and press **Enter**. Press **F2** for the field guide and **F3** for the renderer and frame timing.

`target/release/stellar-siege` runs independently of the source directory. Maps, game data, meshes and the [DejaVu font](client/fonts/LICENSE-DejaVu.txt) are embedded. For audio, put `pacat` on PATH, or use `STELLAR_SILENT=1`. Skirmish runs offline. The first screen defaults to Black Isle. A 10 km copy of its layout is reserved for tests. Playable maps start at 100 km per side.

## The five maps

| Battlefield | Width | Flags | Regulation | Routes |
| --- | ---: | ---: | ---: | --- |
| Black Isle | 100 km | 7 | 51 min | Cross the monastery island or split across the outer bridges. |
| Cinder Ward | 100 km | 8 | 51 min | Two canals divide a dense factory town and its cathedral square. |
| Iron Basin | 100 km | 8 | 51 min | Commit to the foundry belt or take an outer ridge past the slag lakes. |
| Bleak Sound | 100 km | 9 | 51 min | Cross the frozen fjord at the docks or take the upland pass. |
| The Crown | 125 km | 12 | 51 min | Follow the ring roads between forts or climb to the citadel. |

Allow about **45 minutes** for a battle at normal speed, plus deployment. The regulation clock runs for 51 minutes on every map. Reaching the points target or taking an insurmountable lead ends the game early. A close dispute can add 30 seconds. The target equals 17 minutes of scoring from all flags. The recovery relay check happens at 15m 18s. Income still arrives every minute through minute 50.

The authored layouts live in [atlas.rs](rules/src/maps/atlas.rs). Fixed road segments, occupation sites, approaches, elevations, forests, water and crossings feed both the renderer and the rules. Skirmish and hosted play offer the same five choices. The brass perimeter follows the map edge. The minimap shades open water and leaves bridge decks open. In tall windows the deck and orders move below the battlefield. Simulation seeds affect CPU decisions and combat. They never select terrain, objectives or routes.

[Ridge lines](rules/src/maps/relief.rs) define each summit, saddle and spur. The pairings keep the main ranges on opposing approaches, while smaller gullies follow local contours. Each board bakes its heights once on a 201 × 201 grid. Slopes taper into rivers and reservoirs. The sight check, camera picking and scenery use the same triangular surface.

## Map scale and camera

Deployment frames a 16 km sector at the middle gate. **Home** fits the full map. **Shift+Tab** or **Inspect** frames 480 m around a selected unit, or the closest friendly unit to the centre if none are selected. Use the wheel to zoom down to 240 m across. Click the minimap to refocus. The ruler and optional grid share a horizontal distance in metres or kilometres.

Press **?** for controls. **Tab** cycles the types in a mixed selection. Double-click a unit to select the same type across your army. Double-tap a saved group number to centre the camera. Hold **C** for line of sight at the pointer, even with no units selected.

Right-click to issue an order on release. Hold **F**, **R** or **A** for fast, reverse or attack movement. Right-drag to distribute units along a curved line, or hold **Shift** to queue a single destination. The host checks each formation and receives all positions in one message. Right-click cancels placement of a card or group. See [the control reference](START-HERE.txt) for the roster shortcuts.

**WASD** pans with no selection or while waiting after Ready. With units selected, **W** plans a reinforcement wave during play, **A** modifies a right-click to attack move, **S** stops and **D** digs in. Click **Clear** to return to panning. The arrow keys and middle drag work with a selection too. In replays, the horizontal arrows seek and WASD pans.

The simulation uses metres. Rendering uses a 100-unit board with a map-specific conversion. Physical models, tree crowns, paving and structures retain their metre sizes on both map widths. At long distances the renderer uses symbols for units, broad strokes for routes and a ground layer for woodland. Nearby tiles add trees, scrub and individual courtyards. Street-level selection follows the actual terrain triangles. The decorative details stay on the same authored sites across sessions.

The minimap uses small green squares for agricultural villages, tan squares for regional towns and large gold squares for cities. With the selection clear, hover over a settlement on the terrain or minimap to see its name and role. A close view also identifies the settlement under the centre of the camera. At long range, gold marks highways and lighter, thinner lines mark local connections. At street scale their pavements measure 22 m and 11 m across respectively. Fast orders prefer both classes on the shared navigation grid, so paths can cut corners within the wider road corridors. Only highways carry causeways over water.

The [atlas](rules/src/maps/atlas.rs) names 193 places across the five battlefields. Each has a civilian role in addition to the original garrison landmark. The [street plans](rules/src/maps/districts.rs) give different places their own layout.

- 46 villages have grain elevators, packing sheds or dairy yards, a small shop, homes and working fields. Across the five maps, 337 outlying farmsteads add farmhouses, 674 sheds and barns and 1,682 grain bins among the fields.
- 124 regional centres have shopping streets, workshops and civic or industrial districts. They include market towns, mill towns, cathedral towns, garrison towns, industrial towns and freight hubs.
- 23 cities have a business district, heavy industry and a rail terminal. [Outer neighbourhoods](rules/src/maps/districts/suburbs.rs) increase the area of developed city blocks by a factor of 6.46 to 8.93, keeping the scale of individual buildings. Financial centres emphasise the skyline, steel cities concentrate on the foundries and freight cities have cargo gantries.

**F2 → Map key** explains the landscape. Hover over the map or minimap with no selection to inspect a place, line or reserve.

- [Freight corridors](rules/src/maps/railways.rs) connect 44 stations across the five maps. Double track continues through each terminal to another station or one of two routes beyond the map edge. Cinder Ward has two turnouts off its freight loop. Follow the copper lines to inspect cargo and destinations. Rail bridges carry no ground traffic. Trains and cargo are static scenery.
- [Agricultural holdings](rules/src/maps/districts/farms.rs) count the rural houses including the central homestead. The 979 farming households have 7,763 distinct parcels, with 5–27 each. Their boundaries respect the railway, settlements, roads, water and protected land. The inspector shows village totals.
- [Water supplies](rules/src/maps/water.rs) assign each settlement a municipal reservoir. The 46 basins include 18 larger ones serving cities. [Teal water mains](client/src/terrain/reservoirs/mains.rs) connect the treatment plants to all 193 settlements. They run under roads and tracks. Two lines share the east canal causeway in Cinder Ward. The reservoirs block ground movement and the buried crossings remain passable. Water consumption and production are outside the simulation.
- [Protected areas](rules/src/maps/parks.rs) include one national park, one forest reserve and one nature reserve per battlefield. The woodland contributes cover. Trails stay open. The ranger buildings and tree trunks affect ground movement.

Main streets meet the [intercity roads](rules/src/maps/roads.rs) at fixed entrances. Each district has one garrison and one health pool. A remote farmstead and its silos share the village's health. Destroying the site ejects its occupants and leaves the whole district in ruins. Field defences have their own health. Trees, roads, rail lines, water infrastructure and terrain have no separate damage state. The accelerated match pace, movement ranges and objective boundaries are unchanged.

### Ground movement and line of sight

The host keeps [a spatial index](rules/src/maps/obstacles.rs) of solid building footprints and tree trunks independent of the camera. A [local search](rules/src/maps/navigation/local.rs) fits a route between obstructions after the long-range planner chooses crossings. Every step checks the whole segment. Tree trunks, houses, railway sheds and treatment works obstruct travel. A click on blocked land can resolve to a nearby opening. Infantry enter and leave at the central landmark. Destroyed buildings lose their sight obstruction, while the foundations and rubble remain solid. Minor fixtures such as lamps and fences remain decorative.

**Fog of war** shades the battlefield and minimap. Clear terrain is currently in team sight, dim terrain was explored earlier and dark terrain is unexplored. The deployment strip starts clear and resets when the clock starts. Ground observers use the same terrain and structure checks as the simulation. Air observers see across obstructions. The client samples the team's view four times per game second during live play. In replays the shading follows the replay clock. A rematch clears exploration.

Use **Settings → Gameplay → Fog of war** to hide the shading. The host still filters contacts using sight, stealth and cover. Turning off the shading or surveying ground with C cannot reveal hidden enemies.

**Hold C** over the field to survey visibility from the pointer. With no selection, the five rings show the 1,200–2,000 metre optics thresholds. Selecting units uses the first unit’s range. Blue shows clear terrain and red shows obstruction. The overlay samples the host’s ground sight test. It never reveals a hidden enemy. Stealth and cover can still limit spotting.

## What runs where

- [**Rules**](rules/src/lib.rs) drive the 60 Hz clock, team visibility, movement, combat, unit ownership, transport, resupply, garrisons, defenses, captures, income, overtime, Lost Transmission and AI. Up to five commanders per team have independent cards, orders, stocks and budgets. A rematch swaps sides.
- **Game data** lives in [data/](data/). Starter decks in [starters.json](data/starters.json) refer to divisions and units by stable ID. After editing the JSON, run `python3 rules/src/catalog/export.py` from the root and commit [the generated catalogue](rules/src/catalog/catalog.json) with the source change. Keep the protocol version in sync when roster indices change. Building and playing use the embedded catalogue directly. The checked-in export contains 99 unit profiles, eight divisions and eight starters. The Armoury supports SS1 deck codes, transport and rank variants, up to four groups, local results, inspection, comparison and mirrored CPU trials.
- [**Client**](client/src/main.rs) renders a filtered player view. The same orders feed the local simulation or the host. Tactical replays retain visible models and public board state at one-second intervals, plus the final result. Leaving or starting a new round clears the replay.
- [**Network**](net/src/lib.rs) runs on a Tokio worker. Use `Host game` for a duel or `Skirmish → Edit teams` for a mixed roster. Hosting assigns the first Ember seat to a guest. Each other friend gets their own invitation. Once all humans join, each can pick a deck before purchasing and deploy privately from the other team. Everyone locks in to start. A player's forfeit ends the match for the team.
- **Transport** uses one Iroh connection per guest. Reliable, length-prefixed QUIC streams carry orders and replaceable snapshots at up to 15 Hz. Frames are limited to 16 KiB for commands and 2 MiB for snapshots. The host authenticates seats and rejects stale rounds. The map, invite and wire versions belong to this build. LAN tickets contain private or loopback IPv4 candidates. Online tickets use a relay for discovery and can upgrade to direct paths. A direct path is never guaranteed.
- **Recovery** binds a second in-memory token to the original guest identity. The room pauses on an interruption and waits up to 30 seconds. An intentional exit or expired seat closes the room. Unclaimed private invites expire after five minutes.

Decks and records live in `$XDG_DATA_HOME/stellar-siege/armoury.json` (default `~/.local/share`). Settings live in `$XDG_CONFIG_HOME/stellar-siege/settings.json` (default `~/.config`). Use SS1 codes to share decks.

## Verification

```sh
python3 rules/src/catalog/export.py --check
cargo fmt --all --check
cargo clippy --release --locked --workspace --all-features --all-targets -- -D warnings
cargo test --release --locked --workspace --all-targets --all-features
cargo test --release --locked --workspace --all-targets --all-features -- --include-ignored --skip internet_room
```

These checks use local UDP. The last command adds full matches. To test the public Iroh relay separately, run `cargo test --release --locked -p isle-net --test live internet_room -- --ignored`. For an isolated rules pass run `cargo test --release --locked -p isle-rules -- --include-ignored`.

### Simulation and balance

```sh
cargo build --locked --release -p isle-rules --example conquest
runner=target/release/examples/conquest
"$runner" --help
echo '{"action":"validate_maps"}' | "$runner"
echo '{"action":"run_match","map":0,"seed":45}' | "$runner"
echo '{"action":"tournament","map":0,"seeds":[45,1700,3200,5400,7400,9200],"workers":4}' | "$runner" > results.ndjson
echo '{"action":"tournament","map":0,"seeds":[113,829,2517,6743,10207,46631],"workers":4}' | "$runner" > fresh.ndjson
```

The map check requires a width of at least 100 km, tries normal and fast routes from every gate to every flag and checks the 200 × 200 terrain cells for disconnected ground. It counts bridge decks as ground. The movement regressions drive individual units across the banks at simulation speed. Tournament results from the 10 km prototype do not describe the larger maps.

Maps are zero-indexed in the table order. Each six-seed tournament plays 336 ordered pairings. Exit code 1 indicates a failed 33% floor or a failed map check. Use the same request with a `resume` path to complete an interrupted tournament. A session accepts one JSON object per line. Pass `--record orders.ndjson` to record inputs to a new file, then replay with `"$runner" < orders.ndjson`. The headless command log and the in-game tactical replay serve different purposes.

### Desktop checks

```sh
cargo build --locked --release --features playtest -p stellar-siege
export ISLE_SHOTS="$(mktemp -d)"
ISLE_SCENE=tour ./target/release/stellar-siege
ISLE_SCENE=host ./target/release/stellar-siege &
host_pid=$!
ISLE_SCENE=guest ./target/release/stellar-siege
wait "$host_pid"
```

The guest consumes a short-lived LAN ticket from the private directory. Compare `fog` and `unshaded` for the same CPU opening at 90 seconds with shading on and off. Use `formation` to check a curved right-drag preview before release. Use `isleridge`, `cinderhill`, `basinridge`, `icefalls` and `crownpeak` to compare high ground. Pair `intact` with `ruins`, `skyline` with `cityruins` or `farmstead` with `farmruins` to inspect a district at full and zero health. The damaged scenes set district health directly. Other capture scenes include `overview` (Bleak Sound), `sector`, `convoy`, `woods`, `district`, `street`, `town`, `links`, `grain`, `orchard`, `dairy`, `silos`, `hub`, `exchange`, `city`, `suburb`, `tower`, `mills`, `port`, `yard`, `rail`, `station`, `civic`, `market`, `works`, `crown`, `crossing`, `menu`, `teams`, `teamplay`, `lobby`, `editor`, `deploy`, `battle`, `close`, `wave`, `diagnostics`, `settings`, `guide`, `result` and `replay`. Use `sight`, `optics`, `formation`, `streetroute` and `groveroute` for control and routing checks. Expanded settlement captures include `city`, `capital`, `fields`, `farmstead`, `grainmills` and `endline`. Landscape checks use `crosscountry`, `grainstop`, `throat`, `viaduct`, `westline`, `circuit`, `canal`, `ironrail`, `crownrail`, `foothills`, `regional`, `reservoir`, `spillway`, `ranger`, `park`, `reserve`, `nature`, `tundra` and `mapkey`. Use `ISLE_TALL=1` with a scene to check the 1265 × 1545 window. These scenes automate input and fast-forward CPU turns where needed. Rebuild without the playtest feature for distribution.

```sh
cargo build --locked --release
python3 package.py target/release/stellar-siege --target x86_64-unknown-linux-gnu
```

The package script reads Cargo metadata offline, bundles the quick start and third-party notices, then prints the SHA-256 checksum.

## Moving from the browser game

The Rust workspace is the maintained game. The [legacy TypeScript branch](https://github.com/duxbuse/waryes/tree/codex/legacy-typescript) preserves the browser client, shared simulation, server and setup instructions for reference.

Previously exported SS1 deck codes can be imported in the Armoury. Browser accounts, profiles, replays and rooms do not migrate. Everyone joining a match must run the same version. Hosts share private one-use invitations. There is no public room list in this release.
