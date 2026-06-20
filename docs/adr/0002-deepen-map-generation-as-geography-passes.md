# Deepen map generation as explicit geography passes

We will keep `MapGenerator.generate()` as the public map generation interface while moving its ordered terrain, water, settlement, road, bridge, zone, and finalization work behind explicit geography pass modules. This preserves deterministic seed-based map generation while improving locality: each pass owns its input/output draft data and invariants instead of relying on one large mutable generator body.
