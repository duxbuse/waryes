# Adopt BattleRuntime as composition root and remove Game dependencies

We will move runtime orchestration out of `Game` into a `BattleRuntime` module that owns manager construction, lifecycle, phase-gated update order, setup flow, battle flow, pause/victory orchestration, and frame timing. `BattleRuntime` is the composition root, not a dependency object: managers should receive narrow capability interfaces instead of depending on `Game` or `BattleRuntime`.

This refactor intentionally does not preserve `Game` as a compatibility shell. Interim compile and test breakage is acceptable inside the refactor branch, but each migrated cluster should return to green before the next cluster begins; the first cluster should characterize frame-loop and manager-lifecycle ordering.
