import { expect, it } from 'vitest';
import { FrameTimings } from '../../src/game/debug/FrameTimings';

it('reports nearest-rank p95 over only the most recent rendered frames', () => {
  const frames = new FrameTimings(20);
  expect(frames.p95()).toBe(0);
  frames.record(2000);
  for (let i = 20; i > 0; i--) frames.record(i);
  expect(frames.p95()).toBe(19);
  frames.record(5);
  expect(frames.p95()).toBe(18);
});
