import { describe, expect, it } from 'vitest';
import { describeLowTierTextureWarmupState } from '../../src/game/textures/textureWarmup';

describe('describeLowTierTextureWarmupState', () => {
  it('maps a ready warmup state to a ready label and allows match start', () => {
    const view = describeLowTierTextureWarmupState({
      tier: 'low',
      status: 'ready',
      manifestVersion: '2026.06.25-1',
      requiredBytes: 12345,
      cachedBytes: 12345,
      downloadBytes: 0,
      message: 'Low-tier textures are ready.',
    });

    expect(view.headline).toBe('LOW-TIER TEXTURES ARE READY');
    expect(view.canStartMatch).toBe(true);
    expect(view.detail).toContain('match can start now');
  });

  it('maps a warming state to a progress label and keeps match start blocked', () => {
    const view = describeLowTierTextureWarmupState({
      tier: 'low',
      status: 'warming',
      manifestVersion: '2026.06.25-1',
      requiredBytes: 12345,
      cachedBytes: 4000,
      downloadBytes: 8345,
      message: 'Downloading low-tier textures.',
    });

    expect(view.headline).toBe('WARMING LOW-TIER TEXTURES');
    expect(view.canStartMatch).toBe(false);
    expect(view.detail).toContain('warming in the background');
    expect(view.detail).toContain('4,000');
  });

  it('maps a missing state to a blocked label', () => {
    const view = describeLowTierTextureWarmupState({
      tier: 'low',
      status: 'missing',
      manifestVersion: '2026.06.25-1',
      requiredBytes: 12345,
      cachedBytes: 0,
      downloadBytes: 12345,
      message: 'Low-tier textures are missing.',
    });

    expect(view.headline).toBe('LOW-TIER TEXTURES ARE MISSING');
    expect(view.canStartMatch).toBe(false);
    expect(view.detail).toContain('match start stays blocked');
  });

  it('maps a failed state to a blocked label and preserves the error message', () => {
    const view = describeLowTierTextureWarmupState({
      tier: 'low',
      status: 'failed',
      manifestVersion: '2026.06.25-1',
      requiredBytes: 12345,
      cachedBytes: 0,
      downloadBytes: 12345,
      message: 'Texture cache fetch failed.',
    });

    expect(view.headline).toBe('LOW-TIER TEXTURE WARMUP FAILED');
    expect(view.canStartMatch).toBe(false);
    expect(view.detail).toContain('Texture cache fetch failed.');
  });
});
