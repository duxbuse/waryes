import { afterEach, describe, expect, it, vi } from 'vitest';
import { buildBackgroundField } from '../../src/ui/BackgroundCanvas';

function createDeterministicRandom(seed: number): () => number {
  let state = seed >>> 0;

  return () => {
    state = (1664525 * state + 1013904223) >>> 0;
    return state / 0x100000000;
  };
}

describe('BackgroundCanvas background field generation', () => {
  afterEach(() => {
    vi.restoreAllMocks();
  });

  it('builds repeatable stars and particles from a fixed random source', () => {
    const randomSpy = vi.spyOn(Math, 'random').mockImplementation(() => {
      throw new Error('ambient random should not be used');
    });

    const first = buildBackgroundField(createDeterministicRandom(12345));
    const second = buildBackgroundField(createDeterministicRandom(12345));

    expect(randomSpy).not.toHaveBeenCalled();
    expect(first).toEqual(second);
  });
});
