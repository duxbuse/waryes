import { afterEach, expect, it, vi } from 'vitest';
import * as THREE from 'three';
import { SpatialAudioManager } from '../../src/game/audio/SpatialAudioManager';
import type { SoundLibrary } from '../../src/game/audio/SoundLibrary';

vi.mock('three', async importOriginal => {
  const actual = await importOriginal<typeof import('three')>();
  class PositionalAudio {
    position = new actual.Vector3();
    isPlaying = false;
    setBuffer() {}
    setRefDistance() {}
    setMaxDistance() {}
    setRolloffFactor() {}
    setDistanceModel() {}
    setVolume = vi.fn();
    setPlaybackRate = vi.fn();
    disconnect = vi.fn();
    play() { this.isPlaying = true; }
    stop() { this.isPlaying = false; }
  }
  return { ...actual, PositionalAudio };
});

afterEach(() => vi.restoreAllMocks());

it('uses the injected pitch variation and disconnects simultaneous sounds once they finish', () => {
  const library = { getAudioBuffer: () => ({ duration: 2 }) } as unknown as SoundLibrary;
  const rng = vi.fn(() => 0.75);
  const manager = new SpatialAudioManager({} as THREE.AudioListener, library, rng);
  const now = vi.spyOn(performance, 'now').mockReturnValue(0);
  const random = vi.spyOn(Math, 'random');
  const point = new THREE.Vector3(10, 0, -5);
  const play = () => manager.playSoundAt('test', point, { volume: 0.8, pitchVariation: 0.2 })!;
  const first = play();
  expect(random).not.toHaveBeenCalled();
  expect(rng).toHaveBeenCalledOnce();
  expect(first.setPlaybackRate).toHaveBeenCalledWith(1.1);
  expect(first.setVolume).toHaveBeenCalledWith(0.12);
  expect(first.position).toEqual(point);
  const second = play();
  manager.update();
  expect(first.isPlaying).toBe(true);
  now.mockReturnValue(2000);
  manager.update();
  manager.update();
  for (const sound of [first, second]) {
    expect(sound.isPlaying).toBe(false);
    expect(sound.disconnect).toHaveBeenCalledOnce();
  }
});
