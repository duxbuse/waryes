import { describe, expect, it, vi } from 'vitest';
import { prepareLiveMatchTextures } from '../../src/game/textures/prepareMatchTextures';

describe('texture selection for a live match', () => {
  it('starts with Low during a cold High download so deployment and reconnect do not wait', () => {
    const warmupTextureTier = vi.fn(() => new Promise<never>(() => {}));

    const result = prepareLiveMatchTextures({ activeTier: 'high', cacheHealth: 'incomplete' }, { warmupTextureTier });

    expect(result.tier).toBe('low');
    expect(result.notice).toContain('for this match');
    expect(warmupTextureTier).toHaveBeenCalledWith('high');
  });

  it('uses cached High immediately', () => {
    const warmupTextureTier = vi.fn();

    expect(prepareLiveMatchTextures({ activeTier: 'high', cacheHealth: 'ready' }, { warmupTextureTier }))
      .toEqual({ tier: 'high' });
    expect(warmupTextureTier).not.toHaveBeenCalled();
  });
});
