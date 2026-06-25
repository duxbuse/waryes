# Use Server-Authoritative Multiplayer for the Friend Test

The first internet-playable friend test will use a server-authoritative multiplayer model rather than browser-host-authoritative relay. Remote play needs a single consistent simulation authority, and the test must expose the real battle rules so a remote friend can understand the game rather than just validate networking. The public game server will validate player commands, advance the match through the full battle simulation, broadcast confirmed ticks/checksums, and provide the basis for resync or loud failure when clients diverge.
