import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { TextureTier } from '../../src/game/textures/textureManifest';
import type { TextureWarmupState } from '../../src/game/textures/textureWarmup';
import { createSettingsScreen } from '../../src/screens/SettingsScreen';

describe('createSettingsScreen', () => {
  beforeEach(() => localStorage.clear());

  afterEach(() => vi.unstubAllGlobals());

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

  it('migrates a saved Medium choice to High and offers only High and Low texture packs', async () => {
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

    expect(textureSelect?.value).toBe('high');
    expect(Array.from(textureSelect?.options ?? [], option => option.value)).toEqual(['high', 'low']);
    expect(activeTier?.textContent).toContain('HIGH');
    expect(screen.element.querySelector('#texture-recommended-tier')).toBeNull();
    expect(cacheHealth?.textContent).toBeTruthy();
    expect(clearButton?.textContent).toContain('Clear downloaded textures');

    clearButton?.dispatchEvent(new MouseEvent('click', { bubbles: true }));
    await Promise.resolve();
    await Promise.resolve();

    expect(deleteCache).toHaveBeenCalledTimes(1);
    expect(onBack).not.toHaveBeenCalled();
    screen.onExit?.();
  });

  it.each(['low', 'high'] as const)('downloads %s on Apply and shows progress', async (tier) => {
    const persist = vi.fn().mockResolvedValue(false);
    vi.stubGlobal('navigator', { storage: { persist } });

    let completeDownload!: (state: TextureWarmupState) => void;
    const download = new Promise<TextureWarmupState>((resolve) => {
      completeDownload = resolve;
    });
    const progress: TextureWarmupState = {
      tier,
      status: 'warming',
      manifestVersion: 'test',
      requiredBytes: 450_000,
      cachedBytes: 300_000,
      downloadBytes: 150_000,
      message: 'Downloading textures.',
    };
    const warmupTextureTier = vi.fn((_tier: TextureTier, onProgress?: (state: TextureWarmupState) => void) => {
      onProgress?.(progress);
      return download;
    });
    const screen = createSettingsScreen({ onBack: vi.fn() }, { warmupTextureTier });
    screen.onEnter?.();
    screen.onExit?.();
    screen.onEnter?.();

    const select = screen.element.querySelector<HTMLSelectElement>('#setting-texture-quality')!;
    const apply = screen.element.querySelector<HTMLButtonElement>('#settings-apply-btn')!;
    const status = screen.element.querySelector('#texture-summary-status');
    const downloaded = screen.element.querySelector('#texture-downloaded-bytes');
    select.value = tier;
    select.dispatchEvent(new Event('change'));
    expect(warmupTextureTier).not.toHaveBeenCalled();

    apply.click();
    expect(warmupTextureTier).toHaveBeenCalledTimes(1);
    expect(warmupTextureTier).toHaveBeenCalledWith(tier, expect.any(Function));
    expect(JSON.parse(localStorage.getItem('stellarSiegeTextureSettings')!).selection).toBe(tier);
    expect(persist).toHaveBeenCalledTimes(tier === 'high' ? 1 : 0);
    expect(downloaded?.textContent).toBe('300,000 bytes');
    expect(status?.textContent).toContain('Downloading');

    completeDownload({
      ...progress,
      status: 'ready',
      cachedBytes: 450_000,
      downloadBytes: 0,
      message: 'Textures are saved for later visits.',
    });
    await vi.waitFor(() => expect(status?.textContent).toContain('saved for later visits'));
    expect(downloaded?.textContent).toBe('450,000 bytes');
    screen.onExit?.();
  });
});
