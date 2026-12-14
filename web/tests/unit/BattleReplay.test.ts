import { it, expect } from 'vitest';
import { BattleReplay } from '../../src/game/ui/BattleReplay';
import type { AuthoritativeStateSnapshot } from '@shared/multiplayer/AuthoritativeState';

it('retains one tactical sample per second, lead changes and the final position', () => {
  const replay = new BattleReplay();
  for (const tick of [1, 2, 61, 62, 121, 126]) {
    replay.record({
      tick,
      publicState: { captureZones: [], score: { player: 5, enemy: tick > 62 ? 10 : 0 } },
      visibleUnits: [{ x: tick, z: -2, team: 'player', ownerId: 'player' }],
      result: tick === 126 ? {} : undefined,
    } as AuthoritativeStateSnapshot);
  }
  expect(replay.samples.map((s) => s.tick)).toEqual([1, 61, 121, 126]);
  expect(replay.leadChanges).toBe(1);
  expect(replay.samples.at(-1)?.units[0]).toBe(126);
});

it('times the first order and first contested objective independently of replay sampling', () => {
  const replay = new BattleReplay();
  replay.order(121);
  replay.order(361);
  const publicState = { score: { player: 0, enemy: 0 }, captureZones: [{ owner: 'neutral', isContested: false }] };
  replay.record({ tick: 176, publicState, visibleUnits: [] } as AuthoritativeStateSnapshot);
  publicState.captureZones[0]!.isContested = true;
  replay.record({ tick: 181, publicState, visibleUnits: [] } as AuthoritativeStateSnapshot);
  expect(replay.firstOrder).toBe(2);
  expect(replay.firstContest).toBe(3);
  expect(replay.samples).toHaveLength(1);
  replay.clear();
  expect(replay.firstOrder).toBeUndefined();
  expect(replay.firstContest).toBeUndefined();
});
