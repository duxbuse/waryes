import { afterEach, describe, expect, it, vi } from 'vitest';
import { Vector3 } from 'three';
import { AudioManager } from '../../src/game/audio/AudioManager';

function setup() {
  const parameter = () => ({ setValueAtTime: vi.fn(), exponentialRampToValueAtTime: vi.fn() });
  const context = {
    currentTime: 10,
    createOscillator: vi.fn(() => ({
      type: '', frequency: parameter(), connect: vi.fn(), start: vi.fn(), stop: vi.fn(),
    })),
    createGain: vi.fn(() => ({ gain: parameter(), connect: vi.fn() })),
  };
  vi.stubGlobal('AudioContext', vi.fn(() => context));
  return { audio: new AudioManager(), context };
}

describe('AudioManager', () => {
  afterEach(() => vi.unstubAllGlobals());

  it.each([
    { effect: 'unit_select', notes: [800], spacing: 0, duration: 0.1, volume: 0.08, cooldown: 0.05 },
    { effect: 'income_tick', notes: [1200, 1600], spacing: 0.08, duration: 0.15, volume: 0.08, cooldown: 4 },
    { effect: 'zone_capture', notes: [523, 659, 784, 1046], spacing: 0.15, duration: 0.6, volume: 0.12, cooldown: 2 },
  ] as const)('schedules $effect with its original envelope and cooldown', cue => {
    const { audio, context } = setup();
    audio.playSound(cue.effect);
    context.currentTime += cue.cooldown / 2;
    audio.playSound(cue.effect);
    expect(context.createOscillator).toHaveBeenCalledTimes(cue.notes.length);

    cue.notes.forEach((frequency, index) => {
      const start = 10 + index * cue.spacing;
      const end = start + cue.duration;
      const osc = context.createOscillator.mock.results[index]!.value;
      const { gain } = context.createGain.mock.results[index]!.value;
      expect(osc.type).toBe('sine');
      expect(osc.frequency.setValueAtTime).toHaveBeenCalledWith(frequency, start);
      expect(osc.start).toHaveBeenCalledWith(start);
      expect(osc.stop).toHaveBeenCalledWith(end);
      expect(gain.setValueAtTime).toHaveBeenCalledWith(0.15 * 0.4 * cue.volume, start);
      expect(gain.exponentialRampToValueAtTime).toHaveBeenCalledWith(0.01, end);
    });

    context.currentTime = 10 + cue.cooldown;
    audio.playSound(cue.effect);
    expect(context.createOscillator).toHaveBeenCalledTimes(cue.notes.length * 2);
  });

  it('keeps the descending low morale alert distinct from selection', () => {
    const { audio, context } = setup();
    audio.playSound('unit_select');
    audio.playVoiceLine('low_morale', new Vector3());
    const alert = context.createOscillator.mock.results[1]!.value;
    expect(alert.type).toBe('triangle');
    expect(alert.frequency.setValueAtTime).toHaveBeenCalledWith(600, 10);
    expect(alert.frequency.exponentialRampToValueAtTime).toHaveBeenCalledWith(400, 10.3);
  });
});
