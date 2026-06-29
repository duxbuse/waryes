# Context Glossary

## Friend Test

A first playable multiplayer milestone where two known remote players can connect over the public internet, create or join a lobby by code, choose opposing teams, start a small-map match, issue basic battle commands, and play for about 10 minutes without disconnects or desync warnings. It deliberately excludes matchmaking, account polish, ranked play, spectator flows, and 5v5 scale, but includes the minimum hosting and runtime configuration needed for remote friends to reach the same server.

## Friend Test Container

A platform-neutral single-container deployment for the first remote friend test. The container serves both the built web app and the multiplayer WebSocket/API server from one public origin so Railway, Cloud Run, or a similar container host can run the same artifact without a separate frontend/backend deployment split.

## Friend Test Deck

A browser-local multiplayer deck used for the first friend test. Players can build or select a legal deck before match start, and the browser may cache it for convenience across sessions, but account-backed permanent deck persistence is outside the first milestone.

## Friend Test Reconnection

A first-pass reconnection model where a disconnected slot can be reclaimed by the first browser that reconnects with the match code during the reconnection window. Account-bound reconnect identity is deferred until permanent player auth exists.

## JSON Mode

An agent-facing interactive session protocol for running and inspecting the real server-authoritative gameplay simulation through structured JSON events, snapshots, and submitted commands. It is headless because it excludes GUI rendering and browser interaction, not because it uses a separate or simplified game model.

## JSON Event Detail Profile

A per-session observability setting that controls how much structured simulation information JSON Mode emits. Profiles let an agent choose concise summaries, gameplay-relevant events, or deeper diagnostic data without changing the underlying game simulation.

## JSON Agent-vs-AI Mode

A JSON Mode session where one external agent controls a player slot and the opposing side is driven by the existing game AI. This mode exists for solo playthrough and regression testing without requiring a second external agent.

## JSON Two-Agent Mode

A JSON Mode session where two external agents control opposing player slots through the same structured command and observation protocol. This mode exists for agent-versus-agent playthroughs and multiplayer-style behavior testing.

## JSON Interaction Guide

A repo-local agent guide that documents JSON Mode's stable action vocabulary, observation shapes, event detail profiles, and recommended playthrough loops. It exists so agents can use JSON Mode without reverse-engineering internal command enums or GUI behavior.

## Texture Quality Tier

A selectable resolution level for the same visual asset pack, such as low, medium, or high. Tiers change download size, GPU memory use, and visual sharpness, but they do not represent separate art styles or separate rendering approaches.

## Texture Warmup

The background download of the low texture quality tier while the player is in non-match screens such as the main menu, deck editor, or setup flow. Texture warmup exists so the first match can start with the required baseline textures already available without asking the player to manage files manually.

## Recommended Texture Tier

The texture quality tier the game selects when the player has not chosen a fixed preference. It is derived from connection quality, device capability, available storage signals, and previously cached tiers, and it never overrides an explicit player choice.

## Replacement Texture Tier

A texture quality tier that provides a complete version of the same logical texture set at one resolution level. Replacement tiers are mutually substitutable: the renderer asks for texture IDs, while the active tier determines which resolution files satisfy those IDs.

## Texture Manifest

A versioned index of texture assets that maps stable logical texture IDs to tier-specific file URLs, byte sizes, and content hashes. The texture manifest lets the app validate cached files and download only missing or changed files rather than invalidating an entire tier.

## Cached Repeat Play

A PWA-supported experience where returning players reuse previously downloaded app shell and texture tier files to reduce startup and match preparation time. Cached repeat play does not mean the game guarantees full offline match play.

## Texture Coverage Scope

The set of game surfaces that a texture delivery phase is responsible for improving. For the initial texture feature, coverage includes map surfaces and unit surfaces, while other visuals such as effects sprites, cosmetic variants, and new model authoring remain separate unless explicitly added.

## Unit Texture Binding

The rule that maps unit visuals to texture IDs. The initial texture feature uses category-first bindings, such as infantry, tank, APC, artillery, and aircraft, with optional exact-unit overrides for later signature units.
