import { expect, it, vi } from 'vitest';
import { MultiplayerBattleSync } from '../../src/game/managers/MultiplayerBattleSync';
import { FixedClock } from '@shared/simulation/FixedClock';
import type { Game } from '../../src/core/Game';

it('steps the simulation independently from the display, excluding paused time', () => {
  const clock = new FixedClock(100);
  expect(clock.advance(110)).toBe(0);
  expect(clock.advance(150)).toBe(3);
  clock.setPaused(true, 150);
  expect(clock.advance(5150)).toBe(0);
  clock.setPaused(false, 5300);
  expect(clock.advance(5400)).toBe(6);
  expect(clock.advance(10000)).toBeLessThanOrEqual(12);
});
it('sends single-player commands to the worker without sending lobby traffic', () => {
  const sendGameCommand = vi.fn(),
    submit = vi.fn();
  const sync = new MultiplayerBattleSync({ multiplayerManager: { sendGameCommand } } as unknown as Game);
  sync.enableLocalAuthority(submit);
  sync.sendMoveCommand(['one'], 4, 8);
  expect(submit).toHaveBeenCalledWith(
    expect.objectContaining({ unitIds: ['one'], targetX: 4, targetZ: 8, playerId: 'player' }),
  );
  expect(sync.isActive()).toBe(false);
  expect(sendGameCommand).not.toHaveBeenCalled();
  sync.disableMultiplayer();
  sync.sendMoveCommand(['one'], 4, 8);
  expect(submit).toHaveBeenCalledTimes(1);
});

it('acknowledges a consumed frame so a slow display cannot accumulate snapshots', async () => {
  const { LocalBattle } = await import('../../src/core/LocalBattle');
  const postMessage = vi.fn();
  const worker = { postMessage, terminate: vi.fn(), onmessage: null as any };
  vi.stubGlobal(
    'Worker',
    vi.fn(() => worker),
  );
  try {
    const frame = vi.fn();
    const battle = new LocalBattle({} as any, frame, vi.fn());
    worker.onmessage({ data: { snapshot: { tick: 3 }, events: [] } });
    expect(frame).toHaveBeenCalledOnce();
    expect(postMessage).toHaveBeenLastCalledWith({ type: 'consumed' });
    battle.dispose();
    expect(worker.onmessage).toBeNull();
    expect(worker.terminate).toHaveBeenCalledOnce();
  } finally {
    vi.unstubAllGlobals();
  }
});
