import type { Vector3 } from 'three';
import type { WeaponData, WeaponFireSound, ImpactSound, UnitVoiceSound } from '../../data/types';
import type { SoundLibrary } from './SoundLibrary';
import type { SpatialAudioManager } from './SpatialAudioManager';
import { getSoundById } from '../../data/audioManifest';

/** Frequencies in Hz. Duration, spacing between note starts and cooldown are in seconds. */
interface Cue {
  notes: readonly number[];
  duration: number;
  volume: number;
  cooldown: number;
  spacing?: number;
  waveform?: OscillatorType;
  slideTo?: number;
}

const effects = {
  weapon_fire: { notes: [200], slideTo: 50, waveform: 'square', duration: 0.05, volume: 0.03, cooldown: 0.05 },
  explosion: { notes: [100], slideTo: 20, waveform: 'sawtooth', duration: 0.3, volume: 0.03, cooldown: 0.1 },
  unit_select: { notes: [800], duration: 0.1, volume: 0.08, cooldown: 0.05 },
  unit_move: { notes: [600], duration: 0.08, volume: 0.06, cooldown: 0.05 },
  unit_death: { notes: [400], slideTo: 100, waveform: 'triangle', duration: 0.4, volume: 0.03, cooldown: 0.1 },
  victory: { notes: [523, 659, 784], spacing: 0.1, duration: 0.5, volume: 0.1, cooldown: 1 },
  defeat: { notes: [440, 349, 262], spacing: 0.15, duration: 0.6, volume: 0.1, cooldown: 1 },
  button_click: { notes: [1000], duration: 0.05, volume: 0.05, cooldown: 0.05 },
  zone_capture: { notes: [523, 659, 784, 1046], spacing: 0.15, duration: 0.6, volume: 0.12, cooldown: 2 },
  income_tick: { notes: [1200, 1600], spacing: 0.08, duration: 0.15, volume: 0.08, cooldown: 4 },
  zone_contested: {
    notes: [900, 1100, 900, 1100, 900, 1100], waveform: 'square',
    spacing: 0.08, duration: 0.3, volume: 0.1, cooldown: 2,
  },
} satisfies Record<string, Cue>;

export type SoundEffect = keyof typeof effects;

const voices: Record<UnitVoiceSound, Cue> = {
  move_order: { notes: [700, 700], spacing: 0.1, duration: 0.08, volume: 0.08, cooldown: 2 },
  attack_order: { notes: [600, 750, 900], spacing: 0.08, duration: 0.08, volume: 0.09, cooldown: 2 },
  under_fire: {
    notes: [800, 950, 800, 950], waveform: 'square',
    spacing: 0.06, duration: 0.05, volume: 0.1, cooldown: 5,
  },
  low_morale: { notes: [600], slideTo: 400, waveform: 'triangle', duration: 0.3, volume: 0.07, cooldown: 5 },
  retreating: {
    notes: [900, 800, 700, 600, 500], waveform: 'sawtooth',
    spacing: 0.05, duration: 0.05, volume: 0.09, cooldown: 5,
  },
};

// Explicit and inferred asset IDs share a cooldown. Custom IDs have no category throttle.
const weaponCooldowns = new Map(Object.entries({
  machinegun_fire: 0.03,
  rifle_fire: 0.05,
  cannon_fire: 0.1,
  artillery_fire: 0.2,
  missile_launch: 0.15,
  launcher_fire: 0.15,
} satisfies Record<WeaponFireSound, number>));

const impactCooldowns: Record<ImpactSound, number> = {
  penetration: 0.05,
  deflection: 0.05,
  infantry_hit: 0.03,
  vehicle_explosion: 0.15,
  building_hit: 0.1,
};

function defaultSound(data: WeaponData): WeaponFireSound {
  if (data.rateOfFire > 300) return 'machinegun_fire';
  if (data.rateOfFire > 100) return 'rifle_fire';
  if (data.damage > 100) return 'cannon_fire';
  const name = data.name.toLowerCase();
  if (name.includes('missile')) return 'missile_launch';
  if (name.includes('artillery')) return 'artillery_fire';
  return 'launcher_fire';
}

export class AudioManager {
  private readonly audioContext: AudioContext | null = null;
  private masterVolume = 0.15; // Leave headroom for overlapping sounds.
  private sfxVolume = 0.4;
  private enabled = true;
  private soundLibrary?: SoundLibrary;
  private spatialAudioManager?: SpatialAudioManager;
  private readonly lastPlayTimes = new Map<string, number>();

  constructor() {
    try {
      const legacy = window as Window & { webkitAudioContext?: typeof AudioContext };
      const Context = window.AudioContext || legacy.webkitAudioContext;
      if (!Context) throw new Error('AudioContext is unavailable');
      this.audioContext = new Context();
    } catch (error) {
      console.warn('Web Audio API not supported', error);
      this.enabled = false;
    }
  }

  initializeSpatialAudio(soundLibrary: SoundLibrary, spatialAudioManager: SpatialAudioManager): void {
    this.soundLibrary = soundLibrary;
    this.spatialAudioManager = spatialAudioManager;
  }

  private throttled(id: string, now: number, cooldown: number): boolean {
    if (now - (this.lastPlayTimes.get(id) ?? 0) < cooldown) return true;
    this.lastPlayTimes.set(id, now);
    return false;
  }

  playSound(effect: SoundEffect): void {
    this.playCue(effect, effects[effect]);
  }

  playVoiceLine(voiceType: UnitVoiceSound, _position: Vector3): void {
    this.playCue(voiceType, voices[voiceType]);
  }

  private playCue(id: SoundEffect | UnitVoiceSound, cue: Cue): void {
    const context = this.audioContext;
    if (!this.enabled || !context) return;
    if (context.state === 'suspended') void context.resume();

    const now = context.currentTime;
    if (this.throttled(id, now, cue.cooldown)) return;

    const volume = this.masterVolume * this.sfxVolume * cue.volume;
    cue.notes.forEach((frequency, index) => {
      const start = now + index * (cue.spacing ?? 0);
      const end = start + cue.duration;
      const osc = context.createOscillator();
      const gain = context.createGain();
      osc.connect(gain);
      gain.connect(context.destination);

      osc.type = cue.waveform ?? 'sine';
      osc.frequency.setValueAtTime(frequency, start);
      if (cue.slideTo !== undefined) osc.frequency.exponentialRampToValueAtTime(cue.slideTo, end);
      gain.gain.setValueAtTime(volume, start);
      gain.gain.exponentialRampToValueAtTime(0.01, end);

      osc.start(start);
      osc.stop(end);
    });
  }

  playWeaponSound(weaponData: WeaponData, position: Vector3): void {
    const id = weaponData.soundId || defaultSound(weaponData);
    this.playAsset(id, position, weaponCooldowns.get(id));
  }

  playImpactSound(impactType: ImpactSound, position: Vector3, intensity = 1): void {
    this.playAsset(impactType, position, impactCooldowns[impactType], intensity);
  }

  private playAsset(id: string, position: Vector3, cooldown: number | undefined, intensity?: number): void {
    if (!this.enabled || !this.spatialAudioManager || !this.soundLibrary) return;
    if (this.audioContext && cooldown !== undefined && this.throttled(id, this.audioContext.currentTime, cooldown)) return;

    const config = getSoundById(id)?.config;
    if (!config) {
      const kind = intensity === undefined ? '' : 'impact type ';
      console.warn(`AudioManager: No sound configuration found for ${kind}"${id}"`);
      return;
    }

    // The manifest's default config is shared by multiple sounds.
    this.spatialAudioManager.playSoundAt(id, position, intensity === undefined ? config : {
      ...config, volume: config.volume * Math.max(0, Math.min(1, intensity)),
    });
  }

  setMasterVolume(volume: number): void {
    this.masterVolume = Math.max(0, Math.min(1, volume));
  }

  setSFXVolume(volume: number): void {
    this.sfxVolume = Math.max(0, Math.min(1, volume));
  }

  setEnabled(enabled: boolean): void {
    this.enabled = enabled;
  }

  isEnabled(): boolean {
    return this.enabled;
  }
}
