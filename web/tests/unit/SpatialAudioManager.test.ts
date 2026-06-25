import { afterEach, describe, expect, it, vi } from 'vitest';
import * as THREE from 'three';
import { SpatialAudioManager } from '../../src/game/audio/SpatialAudioManager';
import type { SoundLibrary } from '../../src/game/audio/SoundLibrary';

vi.mock('three', async importOriginal => {
  const actual = await importOriginal<typeof import('three')>();

  class MockPositionalAudio {
    listener: unknown;
    position = new actual.Vector3();
    volume = 0;
    playbackRate = 1;
    refDistance = 0;
    maxDistance = 0;
    rolloffFactor = 0;
    distanceModel = '';
    directionalCone: [number, number, number] | null = null;
    isPlaying = false;
    source: { disconnect: () => void; connect: (target: unknown) => void } | null = null;

    constructor(listener: unknown) {
      this.listener = listener;
    }

    setBuffer(_buffer: unknown): void {}

    setVolume(volume: number): void {
      this.volume = volume;
    }

    setPlaybackRate(rate: number): void {
      this.playbackRate = rate;
    }

    setRefDistance(distance: number): void {
      this.refDistance = distance;
    }

    setMaxDistance(distance: number): void {
      this.maxDistance = distance;
    }

    setRolloffFactor(factor: number): void {
      this.rolloffFactor = factor;
    }

    setDistanceModel(model: string): void {
      this.distanceModel = model;
    }

    setDirectionalCone(innerAngle: number, outerAngle: number, outerGain: number): void {
      this.directionalCone = [innerAngle, outerAngle, outerGain];
    }

    play(): void {
      this.isPlaying = true;
    }

    stop(): void {
      this.isPlaying = false;
    }

    disconnect(): void {}
  }

  return {
    ...actual,
    PositionalAudio: MockPositionalAudio,
    Audio: MockPositionalAudio,
  };
});

describe('SpatialAudioManager', () => {
  afterEach(() => {
    vi.restoreAllMocks();
  });

  it('uses the injected random source for pitch variation', () => {
    const rng = vi.fn(() => 0.75);
    const randomSpy = vi.spyOn(Math, 'random').mockImplementation(() => {
      throw new Error('ambient random should not be used');
    });
    const soundLibrary = {
      getAudioBuffer: vi.fn(() => ({ duration: 2 })),
    } as unknown as SoundLibrary;
    const listener = {} as THREE.AudioListener;
    const camera = {} as THREE.PerspectiveCamera;
    const manager = new SpatialAudioManager(listener, soundLibrary, camera, rng);

    const sound = manager.playSoundAt(
      'test_sound',
      new THREE.Vector3(10, 0, -5),
      { volume: 0.8, pitchVariation: 0.2 }
    ) as unknown as {
      playbackRate: number;
      volume: number;
      position: THREE.Vector3;
      isPlaying: boolean;
    };

    expect(randomSpy).not.toHaveBeenCalled();
    expect(rng).toHaveBeenCalledTimes(1);
    expect(sound.playbackRate).toBeCloseTo(1.1, 5);
    expect(sound.volume).toBeCloseTo(0.12, 5);
    expect(sound.position.equals(new THREE.Vector3(10, 0, -5))).toBe(true);
    expect(sound.isPlaying).toBe(true);
  });
});
