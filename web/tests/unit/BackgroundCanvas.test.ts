import { afterEach, describe, expect, it, vi } from 'vitest';
import { buildBackgroundField, initBackground, hideBackground, showBackground } from '../../src/ui/BackgroundCanvas';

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

  it('uses one decorative layer, hides it for battle and reuses its embers on returning', () => {
    document.body.innerHTML = '<div id="siege-sky"></div>';
    const sky = document.getElementById('siege-sky')!;
    initBackground(createDeterministicRandom(42));
    showBackground();
    expect(sky.firstElementChild).not.toBeNull();
    const first = sky.firstElementChild;
    expect(sky.getAttribute('aria-hidden')).toBe('true');
    hideBackground();
    expect(sky.hidden).toBe(true);
    showBackground();
    expect(sky.hidden).toBe(false);
    expect(sky.firstElementChild).toBe(first);
    document.body.replaceChildren();
  });

  it('builds repeatable embers from a fixed random source', () => {
    const randomSpy = vi.spyOn(Math, 'random').mockImplementation(() => {
      throw new Error('ambient random should not be used');
    });

    const first = buildBackgroundField(createDeterministicRandom(12345));
    const second = buildBackgroundField(createDeterministicRandom(12345));

    expect(randomSpy).not.toHaveBeenCalled();
    expect(first).toEqual(second);
  });
});
