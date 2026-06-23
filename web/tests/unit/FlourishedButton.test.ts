import { describe, expect, it } from 'vitest';
import { setFlourishedButtonLabel } from '../../src/ui/FlourishedButton';

describe('setFlourishedButtonLabel', () => {
  it('replaces button contents with matching flourish spans and label text', () => {
    const button = document.createElement('button');
    button.textContent = 'stale label';

    setFlourishedButtonLabel(button, 'AUTHENTICATE', {
      flourishGlyph: '⚜',
      flourishClassName: 'btn-flourish',
    });

    expect(button.children).toHaveLength(2);
    expect(button.children[0]?.tagName).toBe('SPAN');
    expect(button.children[0]?.className).toBe('btn-flourish');
    expect(button.children[0]?.textContent).toBe('⚜');
    expect(button.textContent).toBe('⚜ AUTHENTICATE ⚜');
  });

  it('supports alternate flourish class names for corrupted buttons', () => {
    const button = document.createElement('button');

    setFlourishedButtonLabel(button, 'PLAY AS GUEST', {
      flourishGlyph: '☠',
      flourishClassName: 'btn-flourish warp',
    });

    expect(button.children).toHaveLength(2);
    expect(button.children[0]?.className).toBe('btn-flourish warp');
    expect(button.children[1]?.className).toBe('btn-flourish warp');
    expect(button.textContent).toBe('☠ PLAY AS GUEST ☠');
  });
});
