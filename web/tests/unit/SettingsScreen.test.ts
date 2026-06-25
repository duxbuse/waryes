import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { createSettingsScreen } from '../../src/screens/SettingsScreen';

const SCREEN_FILES = [
  '../../src/screens/LoginScreen.ts',
  '../../src/screens/RegisterScreen.ts',
  '../../src/screens/MainMenuScreen.ts',
  '../../src/screens/SettingsScreen.ts',
] as const;

const TEST_DIR = dirname(fileURLToPath(import.meta.url));
const storage = new Map<string, string>();

describe('createSettingsScreen', () => {
  beforeEach(() => {
    document.body.innerHTML = '';
    storage.clear();
    vi.stubGlobal('localStorage', {
      getItem: (key: string) => storage.get(key) ?? null,
      setItem: (key: string, value: string) => {
        storage.set(key, value);
      },
      removeItem: (key: string) => {
        storage.delete(key);
      },
      clear: () => {
        storage.clear();
      },
    });
  });

  it('restores saved values into the visible controls and removes its escape handler on exit', () => {
    localStorage.setItem(
      'stellarSiegeSettings',
      JSON.stringify({
        graphics: {
          quality: 'ultra',
          shadows: false,
          vsync: false,
        },
        audio: {
          master: 25,
          music: 40,
          sfx: 55,
        },
        gameplay: {
          edgePanSpeed: 15,
          scrollSpeed: 30,
          showGrid: true,
          healthBars: 'selected',
        },
      }),
    );

    const onBack = vi.fn();
    const screen = createSettingsScreen({ onBack });

    screen.onEnter?.();

    expect((screen.element.querySelector('#setting-quality') as HTMLSelectElement).value).toBe('ultra');
    expect((screen.element.querySelector('#setting-healthbars') as HTMLSelectElement).value).toBe('selected');
    expect(screen.element.querySelector('#setting-shadows')?.classList.contains('active')).toBe(false);
    expect(screen.element.querySelector('#setting-vsync')?.classList.contains('active')).toBe(false);
    expect(screen.element.querySelector('#setting-grid')?.classList.contains('active')).toBe(true);
    expect(screen.element.querySelector('#shadows-status')?.textContent).toBe('OFF');
    expect(screen.element.querySelector('#vsync-status')?.textContent).toBe('OFF');
    expect(screen.element.querySelector('#grid-status')?.textContent).toBe('ON');
    expect(screen.element.querySelector('#setting-master-value')?.textContent).toBe('25');
    expect(screen.element.querySelector('#setting-music-value')?.textContent).toBe('40');
    expect(screen.element.querySelector('#setting-sfx-value')?.textContent).toBe('55');
    expect(screen.element.querySelector('#setting-edgepan-value')?.textContent).toBe('15');
    expect(screen.element.querySelector('#setting-scroll-value')?.textContent).toBe('30');

    screen.onExit?.();

    document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));

    expect(onBack).not.toHaveBeenCalled();
  });

  it('renders texture delivery controls and the clear downloaded textures action', async () => {
    localStorage.setItem(
      'stellarSiegeTextureSettings',
      JSON.stringify({
        selection: 'medium',
      }),
    );

    const deleteCache = vi.fn().mockResolvedValue(true);
    vi.stubGlobal('caches', {
      delete: deleteCache,
    });

    const onBack = vi.fn();
    const screen = createSettingsScreen({ onBack });

    screen.onEnter?.();
    await Promise.resolve();
    await Promise.resolve();

    const textureSelect = screen.element.querySelector('#setting-texture-quality') as HTMLSelectElement | null;
    const activeTier = screen.element.querySelector('#texture-active-tier');
    const cacheHealth = screen.element.querySelector('#texture-cache-health');
    const clearButton = screen.element.querySelector('#texture-clear-btn') as HTMLButtonElement | null;

    expect(textureSelect?.value).toBe('medium');
    expect(textureSelect?.options).toHaveLength(4);
    expect(activeTier?.textContent).toContain('MEDIUM');
    expect(cacheHealth?.textContent).toBeTruthy();
    expect(clearButton?.textContent).toContain('Clear downloaded textures');

    clearButton?.dispatchEvent(new MouseEvent('click', { bubbles: true }));
    await Promise.resolve();
    await Promise.resolve();

    expect(deleteCache).toHaveBeenCalledTimes(1);
    expect(onBack).not.toHaveBeenCalled();
  });

  it('does not use raw HTML shell APIs in the auth, menu, or settings screens', () => {
    for (const relativePath of SCREEN_FILES) {
      const sourcePath = resolve(TEST_DIR, relativePath);
      const source = readFileSync(sourcePath, 'utf8');

      expect(source).not.toMatch(/\b(?:innerHTML|outerHTML|insertAdjacentHTML)\b/);
    }
  });
});
