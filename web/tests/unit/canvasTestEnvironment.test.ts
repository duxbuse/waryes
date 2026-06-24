import { describe, expect, it } from 'vitest';

describe('canvas test environment', () => {
  it('provides a 2D canvas context for jsdom unit tests', () => {
    const canvas = document.createElement('canvas');

    expect(canvas.getContext('2d')).not.toBeNull();
  });
});
