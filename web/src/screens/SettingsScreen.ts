/**
 * SettingsScreen - Game settings configuration
 * Gothic themed with custom toggle switches, sliders, and dropdown controls
 */

import { ScreenType, type Screen } from '../core/ScreenManager';
import {
  clearDownloadedTextureCache,
  DEFAULT_TEXTURE_TIER,
  loadTextureQualitySelection,
  readBrowserTextureStorageSummary,
  requestPersistentTextureStorage,
  saveTextureQualitySelection,
  type TextureStorageSummary,
} from '../game/textures/textureSettings';
import {
  createBrowserTextureWarmupService,
  type TextureWarmupService,
  type TextureWarmupState,
} from '../game/textures/textureWarmup';
import { createEl, div, panelCorners } from '../ui/elements';
import '../styles/settings.css';
import { setFlourishedButtonLabel } from '../ui/FlourishedButton';

export interface SettingsCallbacks {
  onBack: () => void;
}

interface GameSettings {
  graphics: {
    quality: 'low' | 'medium' | 'high' | 'ultra';
    shadows: boolean;
    vsync: boolean;
  };
  audio: {
    master: number;
    music: number;
    sfx: number;
  };
  gameplay: {
    edgePanSpeed: number;
    scrollSpeed: number;
    showGrid: boolean;
    healthBars: 'always' | 'selected' | 'never';
  };
}

const DEFAULT_SETTINGS: GameSettings = {
  graphics: {
    quality: 'high',
    shadows: true,
    vsync: true,
  },
  audio: {
    master: 80,
    music: 70,
    sfx: 80,
  },
  gameplay: {
    edgePanSpeed: 50,
    scrollSpeed: 50,
    showGrid: false,
    healthBars: 'always',
  },
};

function loadSettings(): GameSettings {
  try {
    const saved = localStorage.getItem('stellarSiegeSettings');
    return saved ? { ...DEFAULT_SETTINGS, ...JSON.parse(saved) } : DEFAULT_SETTINGS;
  } catch {
    return DEFAULT_SETTINGS;
  }
}

function saveSettings(settings: GameSettings): void {
  try {
    localStorage.setItem('stellarSiegeSettings', JSON.stringify(settings));
  } catch {
    // Some browser profiles disable local storage.
  }
}

const QUALITY_SIGNAL_MAP: Record<string, number> = { low: 1, medium: 2, high: 3, ultra: 4 };

export function createSettingsScreen(
  callbacks: SettingsCallbacks,
  textureWarmupService: Pick<TextureWarmupService, 'warmupTextureTier'> = createBrowserTextureWarmupService(),
): Screen {
  let settings = loadSettings();
  let textureSelection = loadTextureQualitySelection();
  let textureSummary: TextureStorageSummary | null = null;
  let textureDownload: TextureWarmupState | null = null;
  let textureOperation: 'idle' | 'downloading' | 'clearing' = 'idle';
  let textureSummaryRequest = 0;
  let texturePersistenceRequested = false;

  const panel = div('panel settings-panel',
    ...panelCorners(),
    div('buttress-left'), div('buttress-right'),
    div('panel-header', createEl('span', { className: 'title', text: 'COGITATOR SETTINGS' })),
    createSettingsBody(),
    div('settings-footer', footerButton('back'), footerButton('apply'), footerButton('reset')),
  );
  const element = createEl('div', { id: 'settings-screen' }, [panel]);
  const quality = element.querySelector<HTMLSelectElement>('#setting-quality')!;
  const textures = element.querySelector<HTMLSelectElement>('#setting-texture-quality')!;
  const healthBars = element.querySelector<HTMLSelectElement>('#setting-healthbars')!;

  function updateSignalBars(): void {
    const activeBars = QUALITY_SIGNAL_MAP[quality.value] ?? 3;
    const bars = element.querySelectorAll('#quality-signal .signal-bar');
    for (let i = 0; i < bars.length; i++) {
      bars[i]!.classList.toggle('off', i >= activeBars);
    }
  }

  function setToggle(toggle: HTMLElement, active: boolean): void {
    toggle.classList.toggle('active', active);
    toggle.setAttribute('aria-checked', String(active));
    toggle.nextElementSibling!.textContent = active ? 'ON' : 'OFF';
  }

  function setSlider(track: HTMLElement, value: number): void {
    track.querySelector<HTMLElement>('.slider-fill')!.style.width = value + '%';
    track.nextElementSibling!.textContent = String(value);
    track.setAttribute('aria-valuenow', String(value));
  }

  function bindSlider(track: HTMLElement): void {
    const updateFromEvent = (clientX: number) => {
      const rect = track.getBoundingClientRect();
      const pct = Math.round(Math.max(0, Math.min(100, ((clientX - rect.left) / rect.width) * 100)));
      setSlider(track, pct);
    };

    track.addEventListener('mousedown', (e: MouseEvent) => {
      updateFromEvent(e.clientX);

      const onMove = (ev: MouseEvent) => updateFromEvent(ev.clientX);
      const onUp = () => {
        document.removeEventListener('mousemove', onMove);
        document.removeEventListener('mouseup', onUp);
      };
      document.addEventListener('mousemove', onMove);
      document.addEventListener('mouseup', onUp);
    });

    // Keyboard support for sliders
    track.addEventListener('keydown', (e: KeyboardEvent) => {
      const current = parseInt(track.getAttribute('aria-valuenow') ?? '50');
      let next = current;
      if (e.key === 'ArrowRight' || e.key === 'ArrowUp') next = Math.min(100, current + 5);
      else if (e.key === 'ArrowLeft' || e.key === 'ArrowDown') next = Math.max(0, current - 5);
      else return;
      e.preventDefault();
      setSlider(track, next);
    });
  }

  const shadows = element.querySelector<HTMLElement>('#setting-shadows')!;
  const vsync = element.querySelector<HTMLElement>('#setting-vsync')!;
  const grid = element.querySelector<HTMLElement>('#setting-grid')!;
  const sliders = {
    master: element.querySelector<HTMLElement>('#slider-master')!,
    music: element.querySelector<HTMLElement>('#slider-music')!,
    sfx: element.querySelector<HTMLElement>('#slider-sfx')!,
    edge: element.querySelector<HTMLElement>('#slider-edgepan')!,
    scroll: element.querySelector<HTMLElement>('#slider-scroll')!,
  };

  function updateUI(): void {
    quality.value = settings.graphics.quality;
    updateSignalBars();
    textures.value = textureSelection;
    renderTextureSummary();
    setToggle(shadows, settings.graphics.shadows);
    setToggle(vsync, settings.graphics.vsync);
    setToggle(grid, settings.gameplay.showGrid);
    setSlider(sliders.master, settings.audio.master);
    setSlider(sliders.music, settings.audio.music);
    setSlider(sliders.sfx, settings.audio.sfx);
    setSlider(sliders.edge, settings.gameplay.edgePanSpeed);
    setSlider(sliders.scroll, settings.gameplay.scrollSpeed);
    healthBars.value = settings.gameplay.healthBars;
  }

  function readUI(): void {
    const value = (track: HTMLElement) => Number(track.getAttribute('aria-valuenow'));
    settings = {
      graphics: {
        quality: quality.value as GameSettings['graphics']['quality'],
        shadows: shadows.classList.contains('active'),
        vsync: vsync.classList.contains('active'),
      },
      audio: { master: value(sliders.master), music: value(sliders.music), sfx: value(sliders.sfx) },
      gameplay: {
        edgePanSpeed: value(sliders.edge),
        scrollSpeed: value(sliders.scroll),
        showGrid: grid.classList.contains('active'),
        healthBars: healthBars.value as GameSettings['gameplay']['healthBars'],
      },
    };
    textureSelection = textures.value as typeof textureSelection;
  }

  const escHandler = (e: KeyboardEvent) => {
    if (e.key === 'Escape') {
      e.stopPropagation();
      callbacks.onBack();
    }
  };
  const onEnter = () => {
    settings = loadSettings();
    textureSelection = loadTextureQualitySelection();
    if (textureOperation === 'idle') {
      textureDownload = null;
    }
    updateUI();

    document.addEventListener('keydown', escHandler);
    void refreshTextureSummary();
  };

  function bindControls(): void {
    element.querySelector('#settings-back-btn')?.addEventListener('click', callbacks.onBack);

    element.querySelector('#settings-apply-btn')?.addEventListener('click', () => {
      readUI();
      saveSettings(settings);
      saveTextureQualitySelection(textureSelection);
      void downloadSelectedTextures();
    });

    element.querySelector('#settings-reset-btn')?.addEventListener('click', () => {
      settings = { ...DEFAULT_SETTINGS };
      textureSelection = DEFAULT_TEXTURE_TIER;
      textureDownload = null;
      saveSettings(settings);
      saveTextureQualitySelection(textureSelection);
      updateUI();
      void refreshTextureSummary();
    });

    quality.addEventListener('change', updateSignalBars);
    textures.addEventListener('change', () => {
      textureSelection = textures.value as typeof textureSelection;
      textureDownload = null;
      renderTextureSummary();
      void refreshTextureSummary();
    });

    for (const toggle of [shadows, vsync, grid]) {
      const change = () => setToggle(toggle, !toggle.classList.contains('active'));
      toggle.addEventListener('click', change);
      toggle.addEventListener('keydown', event => {
        if (event.key !== 'Enter' && event.key !== ' ') return;
        event.preventDefault();
        change();
      });
    }

    Object.values(sliders).forEach(bindSlider);

    element.querySelector('#texture-clear-btn')?.addEventListener('click', async () => {
      if (textureOperation !== 'idle') {
        return;
      }
      setTextureOperation('clearing');
      textureDownload = null;
      const clearStatus = element.querySelector('#texture-clear-status')!;
      clearStatus.textContent = 'Clearing downloaded textures...';
      const result = await clearDownloadedTextureCache();
      clearStatus.textContent = result.status === 'cleared'
        ? 'Downloaded textures cleared.'
        : result.status === 'missing'
          ? 'Texture cache was already empty.'
          : 'Texture cache clear failed.';

      await refreshTextureSummary();
      setTextureOperation('idle');
    });
  }

  const onExit = () => document.removeEventListener('keydown', escHandler);

  function renderTextureSummary(): void {
    const summary = textureSummary?.selection === textureSelection ? textureSummary : null;
    const download = textureDownload?.tier === textureSelection ? textureDownload : null;
    const checking = 'Checking local textures…';
    element.querySelector('#texture-active-tier')!.textContent = textureSelection.toUpperCase();
    element.querySelector('#texture-downloaded-bytes')!.textContent =
      formatTextureBytes(download?.cachedBytes ?? summary?.approxDownloadedBytes ?? 0);
    element.querySelector('#texture-cache-health')!.textContent = download?.status ?? summary?.cacheHealth ?? 'unknown';
    element.querySelector('#texture-download-progress')!.textContent = download
      ? `${formatTextureBytes(download.cachedBytes)} of ${formatTextureBytes(download.requiredBytes)} downloaded.`
      : summary?.downloadProgressLabel ?? checking;

    const status = element.querySelector('#texture-summary-status')!;
    const message = textureOperation === 'downloading' && !download
      ? checking
      : download?.status === 'ready'
        ? 'Textures are saved for later visits.'
        : download?.message ?? summary?.statusLabel ?? checking;
    if (status.textContent !== message) status.textContent = message;
  }

  async function refreshTextureSummary(): Promise<void> {
    const request = ++textureSummaryRequest;
    const summary = await readBrowserTextureStorageSummary(textureSelection);
    if (request === textureSummaryRequest) {
      textureSummary = summary;
      renderTextureSummary();
    }
  }

  function setTextureOperation(operation: typeof textureOperation): void {
    textureOperation = operation;
    const controls = element.querySelectorAll<HTMLButtonElement | HTMLSelectElement>(
      '#setting-texture-quality, #settings-reset-btn, #settings-apply-btn, #texture-clear-btn',
    );
    for (const control of controls) {
      control.disabled = operation !== 'idle';
    }
  }

  async function downloadSelectedTextures(): Promise<void> {
    if (textureOperation !== 'idle') {
      return;
    }
    setTextureOperation('downloading');
    textureDownload = null;
    renderTextureSummary();
    if (!texturePersistenceRequested && textureSelection === 'high') {
      texturePersistenceRequested = true;
      requestPersistentTextureStorage();
    }

    try {
      textureDownload = await textureWarmupService.warmupTextureTier(textureSelection, (progress) => {
        textureDownload = progress;
        renderTextureSummary();
      });
    } finally {
      setTextureOperation('idle');
      renderTextureSummary();
    }
  }

  bindControls();
  return { type: ScreenType.Settings, element, onEnter, onExit };
}

function formatTextureBytes(bytes: number): string {
  return `${bytes.toLocaleString('en-US')} bytes`;
}

function createSettingsBody() {
  const bars = createEl('div', { className: 'signal-bars', id: 'quality-signal' },
    Array.from({ length: 4 }, () => div('signal-bar')));
  const textureQuality = dropdown('Texture Quality:', 'texture-quality', ['High', 'Low']);
  textureQuality.append(div('texture-quick-status', textureStatus('Selected pack', 'active-tier', DEFAULT_TEXTURE_TIER.toUpperCase())));

  return div('panel-body settings-body',
    div('section-header', 'GRAPHICS'),
    div('settings-grid',
      dropdown('Quality:', 'quality', ['Low', 'Medium', 'High', 'Ultra'], bars),
      toggle('Shadows:', 'shadows', true),
      toggle('VSync:', 'vsync', true)),
    filigree('✦'),
    div('section-header', 'TEXTURES'),
    div('texture-section', div('settings-grid', textureQuality), textureStorage()),
    filigree('✦'),
    div('section-header', 'AUDIO'),
    div('settings-grid',
      slider('Master Volume:', 'master', DEFAULT_SETTINGS.audio.master),
      slider('Music:', 'music', DEFAULT_SETTINGS.audio.music),
      slider('SFX:', 'sfx', DEFAULT_SETTINGS.audio.sfx)),
    filigree('†'),
    div('section-header', 'GAMEPLAY'),
    div('settings-grid',
      slider('Edge Pan Speed:', 'edgepan', DEFAULT_SETTINGS.gameplay.edgePanSpeed),
      slider('Scroll Speed:', 'scroll', DEFAULT_SETTINGS.gameplay.scrollSpeed),
      toggle('Show Grid:', 'grid', false),
      dropdown('Health Bars:', 'healthbars', ['Always', 'Selected Only', 'Never'])),
  );
}

function filigree(text: string) {
  const line = () => createEl('span', { className: 'fili-line' });
  return div('panel-filigree', line(), createEl('span', { className: 'fili-sym', text }), line());
}

function label(text: string) {
  return createEl('span', { className: 'setting-label', text });
}

function textureStatus(name: string, id: string, text: string) {
  const value = createEl('span', { id: 'texture-' + id, text });
  if (id === 'summary-status') value.setAttribute('role', 'status');
  return div('texture-storage-row', label(name + ':'), value);
}

function textureStorage() {
  return div('texture-storage-card',
    textureStatus('Downloaded size', 'downloaded-bytes', '0 bytes'),
    textureStatus('Cache health', 'cache-health', 'unknown'),
    textureStatus('Download progress', 'download-progress', 'Texture cache status is loading.'),
    textureStatus('Status', 'summary-status', 'Checking local textures…'),
    div('texture-clear-row',
      createEl('button', { id: 'texture-clear-btn', className: 'texture-clear-btn', text: 'Clear downloaded textures' }),
      createEl('span', { id: 'texture-clear-status', className: 'texture-clear-status' })));
}

function dropdown(title: string, key: string, choices: string[], ...extra: HTMLElement[]) {
  const select = createEl('select', {
    id: 'setting-' + key, className: 'dropdown-select', attrs: { 'aria-label': title },
  });
  for (const text of choices) {
    const value = text === 'Selected Only' ? 'selected' : text.toLowerCase();
    select.append(new Option(text, value));
  }
  return div('slider-row', label(title),
    div('dropdown-wrap', select, createEl('span', { className: 'dropdown-arrow', text: '▼' })),
    ...extra);
}

function slider(title: string, key: string, value: number) {
  const track = createEl('div', {
    className: 'slider-track', id: 'slider-' + key,
    attrs: {
      tabindex: '0', role: 'slider', 'aria-label': title, 'aria-valuemin': '0',
      'aria-valuemax': '100', 'aria-valuenow': String(value),
    },
  }, [createEl('div', { className: 'slider-fill', style: { width: value + '%' } }, [div('slider-thumb')])]);
  return div('slider-row', label(title), track,
    createEl('span', { className: 'slider-value', id: 'setting-' + key + '-value', text: String(value) }));
}

function toggle(title: string, key: string, active: boolean) {
  const control = createEl('div', {
    className: active ? 'toggle-switch active' : 'toggle-switch', id: 'setting-' + key,
    attrs: { tabindex: '0', role: 'switch', 'aria-label': title, 'aria-checked': String(active) },
  }, [div('toggle-knob')]);
  return div('toggle-row', label(title), control,
    createEl('span', { className: 'toggle-status', id: key + '-status', text: active ? 'ON' : 'OFF' }));
}

function footerButton(action: 'back' | 'apply' | 'reset') {
  const primary = action === 'apply';
  const button = createEl('button', {
    id: 'settings-' + action + '-btn', className: primary ? 'menu-btn primary' : 'menu-btn',
  });
  setFlourishedButtonLabel(button, action.toUpperCase(), { flourishGlyph: primary ? '⚜' : '✦' });
  return button;
}
