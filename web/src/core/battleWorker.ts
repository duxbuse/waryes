import { getUnitById, getWeaponById } from '@shared/data/gameData';
import { FixedClock } from '@shared/simulation/FixedClock';
import { SkirmishSimulation } from '@shared/simulation/SkirmishSimulation';
import type { BattleMessage } from './LocalBattle';

self.onmessage = (e: MessageEvent<BattleMessage>) => {
  if (e.data.type !== 'start') return;
  const match = new SkirmishSimulation(e.data.setup, { getUnitById, getWeaponById }, true);
  const clock = new FixedClock(performance.now());
  let nextFrame = match.game.getTick() + 3;
  // Backpressure keeps a stalled UI from having to drain obsolete snapshots.
  // While a frame is in flight the simulation continues and retains the events.
  let inFlight = true;
  self.postMessage(match.frame());
  self.onmessage = ({ data }: MessageEvent<BattleMessage>) => {
    if (data.type === 'consumed') inFlight = false;
    if (data.type === 'pause') clock.setPaused(data.paused, performance.now());
    if (data.type === 'order') {
      match.submit(data.command);
      nextFrame = match.game.getTick() + 1;
    }
  };
  const timer = setInterval(() => {
    const ticks = clock.advance(performance.now());
    if (!ticks) return;
    match.step(ticks);
    if (inFlight) return;
    if (match.game.getTick() < nextFrame && match.game.phase !== 'victory') return;
    const frame = match.frame();
    inFlight = true;
    self.postMessage(frame);
    nextFrame = frame.snapshot.tick + 3;
    if (frame.snapshot.result) clearInterval(timer);
  }, 1000 / 60);
};
