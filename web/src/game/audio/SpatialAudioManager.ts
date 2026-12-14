/**
 * SpatialAudioManager - Manages 3D positional audio with distance attenuation
 *
 * Uses Three.js AudioListener and PositionalAudio for spatial sound effects
 * Provides directional audio cues and distance-based volume attenuation
 */

import * as THREE from 'three';
import type { SoundLibrary } from './SoundLibrary';
import type { AudioConfig } from '../../data/types';

interface ActiveSound {
  audio: THREE.PositionalAudio | THREE.Audio;
  startTime: number;
  duration: number;
}

export type RandomSource = () => number;

export class SpatialAudioManager {
  private activeSounds: ActiveSound[] = [];
  private masterVolume: number = 0.15;
  private enabled: boolean = true;

  // Default spatial audio settings
  private defaultSpatialSettings: {
    refDistance: number;
    maxDistance: number;
    rolloffFactor: number;
    coneInnerAngle?: number;
    coneOuterAngle?: number;
    coneOuterGain?: number;
  } = {
    refDistance: 50, // Volume starts reducing at 50m
    maxDistance: 500, // Inaudible beyond 500m
    rolloffFactor: 1.0, // Linear distance model
  };

  constructor(
    private readonly listener: THREE.AudioListener,
    private readonly soundLibrary: SoundLibrary,
    private readonly rng: RandomSource,
  ) {}

  /**
   * Play a sound at a specific 3D position
   * @param soundId - Sound identifier from the sound library
   * @param position - THREE.Vector3 world position
   * @param config - Optional audio configuration override
   * @returns The created PositionalAudio instance, or null if failed
   */
  playSoundAt(
    soundId: string,
    position: THREE.Vector3,
    config?: AudioConfig
  ): THREE.PositionalAudio | null {
    if (!this.enabled) return null;

    const audioBuffer = this.soundLibrary.getAudioBuffer(soundId);
    if (!audioBuffer) {
      console.warn(`SpatialAudioManager: Sound "${soundId}" not found in library`);
      return null;
    }

    try {
      // Create positional audio
      const sound = new THREE.PositionalAudio(this.listener);
      sound.setBuffer(audioBuffer);

      // Apply volume
      const volume = config?.volume ?? 1.0;
      sound.setVolume(volume * this.masterVolume);

      // Apply pitch variation if specified
      if (config?.pitchVariation) {
        const pitchVariation = config.pitchVariation;
        const randomPitch = 1.0 + (this.rng() * 2 - 1) * pitchVariation;
        sound.setPlaybackRate(randomPitch);
      }

      // Apply spatial settings
      const spatialSettings = config?.spatialSettings ?? this.defaultSpatialSettings;
      sound.setRefDistance(spatialSettings.refDistance);
      sound.setMaxDistance(spatialSettings.maxDistance);
      sound.setRolloffFactor(spatialSettings.rolloffFactor);
      sound.setDistanceModel('linear');

      // Apply cone settings if specified (directional sounds)
      if (spatialSettings.coneInnerAngle !== undefined) {
        sound.setDirectionalCone(
          spatialSettings.coneInnerAngle,
          spatialSettings.coneOuterAngle ?? 360,
          spatialSettings.coneOuterGain ?? 0
        );
      }

      // Position the sound
      sound.position.copy(position);

      // Play the sound
      sound.play();

      // Track active sound for cleanup
      this.activeSounds.push({
        audio: sound,
        startTime: performance.now(),
        duration: audioBuffer.duration * 1000, // Convert to milliseconds
      });

      return sound;
    } catch (error) {
      console.error(`SpatialAudioManager: Failed to play sound "${soundId}"`, error);
      return null;
    }
  }

  /**
   * Update method - cleans up finished sounds
   * Should be called every frame
   */
  update(): void {
    if (this.activeSounds.length === 0) return;

    const now = performance.now();
    for (let i = this.activeSounds.length - 1; i >= 0; i--) {
      const { audio, startTime, duration } = this.activeSounds[i]!;
      if (audio.isPlaying && now - startTime < duration) continue;
      if (audio.isPlaying) audio.stop();
      audio.disconnect();
      this.activeSounds.splice(i, 1);
    }
  }

  /**
   * Set master volume (0-1)
   */
  setMasterVolume(volume: number): void {
    this.masterVolume = Math.max(0, Math.min(1, volume));

    // Update volume of currently playing sounds
    for (const activeSound of this.activeSounds) {
      const currentVolume = activeSound.audio.getVolume();
      activeSound.audio.setVolume(currentVolume * this.masterVolume);
    }
  }

  /**
   * Enable or disable spatial audio
   */
  setEnabled(enabled: boolean): void {
    this.enabled = enabled;

    if (!enabled) {
      // Stop all active sounds
      this.stopAllSounds();
    }
  }

  /**
   * Check if spatial audio is enabled
   */
  isEnabled(): boolean {
    return this.enabled;
  }

  /**
   * Stop all currently playing sounds
   */
  stopAllSounds(): void {
    for (const activeSound of this.activeSounds) {
      if (activeSound.audio.isPlaying) {
        activeSound.audio.stop();
      }
      activeSound.audio.disconnect();
    }
    this.activeSounds = [];
  }
}
