/**
 * SettingsScreen - Game settings configuration
 * Gothic themed with custom toggle switches, sliders, and dropdown controls
 */

import { ScreenType, type Screen } from '../core/ScreenManager';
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
  const saved = localStorage.getItem('stellarSiegeSettings');
  if (saved) {
    try {
      return { ...DEFAULT_SETTINGS, ...JSON.parse(saved) };
    } catch {
      return DEFAULT_SETTINGS;
    }
  }
  return DEFAULT_SETTINGS;
}

function saveSettings(settings: GameSettings): void {
  localStorage.setItem('stellarSiegeSettings', JSON.stringify(settings));
}

const QUALITY_SIGNAL_MAP: Record<string, number> = { low: 1, medium: 2, high: 3, ultra: 4 };

export function createSettingsScreen(callbacks: SettingsCallbacks): Screen {
  let settings = loadSettings();

  const element = document.createElement('div');
  element.id = 'settings-screen';
  const panel = document.createElement('div');
  panel.className = 'panel settings-panel warp-flicker-border';
  panel.append(
    createCornerFlourish('tl'),
    createCornerFlourish('tr'),
    createCornerFlourish('bl'),
    createCornerFlourish('br'),
    createSideButtress('left'),
    createSideButtress('right'),
    createWatermark(),
    createPanelHeader(),
    createSettingsBody(),
    createSettingsFooter(),
  );

  const style = document.createElement('style');
  style.textContent = `
    #settings-screen {
      position: absolute;
      top: 0;
      left: 0;
      width: 100%;
      height: 100%;
      background: transparent;
      z-index: 100;
      display: flex;
      justify-content: center;
      align-items: center;
    }

    #settings-screen.hidden {
      display: none;
    }

    .settings-panel {
      width: 90%;
      max-width: 620px;
      max-height: 90vh;
      display: flex;
      flex-direction: column;
      overflow: hidden;
      min-height: 0;
    }

    .settings-body {
      flex: 1;
      overflow-y: auto;
      padding: 18px 24px !important;
    }

    .settings-footer {
      display: flex;
      justify-content: center;
      gap: 12px;
      padding: 14px 18px;
      border-top: 1px solid var(--steel-highlight);
      background: linear-gradient(90deg, var(--steel-dark), var(--steel-mid), var(--steel-dark));
    }

    .settings-footer .menu-btn {
      font-size: 11px;
      padding: 10px 20px;
      letter-spacing: 3px;
    }

    /* Focus styles for toggles */
    .toggle-switch:focus-visible {
      outline: 2px solid var(--blue-primary);
      outline-offset: 2px;
    }

    .slider-track:focus-visible {
      outline: 2px solid var(--blue-primary);
      outline-offset: 2px;
    }
  `;
  element.replaceChildren(panel, style);

  function updateSignalBars(): void {
    const quality = (element.querySelector('#setting-quality') as HTMLSelectElement).value;
    const activeBars = QUALITY_SIGNAL_MAP[quality] ?? 3;
    const bars = element.querySelectorAll('#quality-signal .signal-bar');
    for (let i = 0; i < bars.length; i++) {
      bars[i]!.classList.toggle('off', i >= activeBars);
    }
  }

  function setToggle(id: string, active: boolean): void {
    const toggle = element.querySelector(`#${id}`) as HTMLElement;
    if (toggle) {
      toggle.classList.toggle('active', active);
      toggle.setAttribute('aria-checked', active.toString());
    }
    // Update status text
    const statusId = id.replace('setting-', '') + '-status';
    const status = element.querySelector(`#${statusId}`) as HTMLElement;
    if (status) {
      status.textContent = active ? 'ON' : 'OFF';
    }
  }

  function getToggle(id: string): boolean {
    const toggle = element.querySelector(`#${id}`) as HTMLElement;
    return toggle?.classList.contains('active') ?? false;
  }

  function setSlider(trackId: string, valueId: string, value: number): void {
    const track = element.querySelector(`#${trackId}`) as HTMLElement;
    const fill = track?.querySelector('.slider-fill') as HTMLElement;
    const display = element.querySelector(`#${valueId}`) as HTMLElement;
    if (fill) fill.style.width = `${value}%`;
    if (display) display.textContent = value.toString();
    if (track) track.setAttribute('aria-valuenow', value.toString());
  }

  function getSliderValue(valueId: string): number {
    const display = element.querySelector(`#${valueId}`) as HTMLElement;
    return parseInt(display?.textContent ?? '0');
  }

  function bindSlider(trackId: string, valueId: string): void {
    const track = element.querySelector(`#${trackId}`) as HTMLElement;
    if (!track) return;

    const updateFromEvent = (clientX: number) => {
      const rect = track.getBoundingClientRect();
      const pct = Math.round(Math.max(0, Math.min(100, ((clientX - rect.left) / rect.width) * 100)));
      const fill = track.querySelector('.slider-fill') as HTMLElement;
      const display = element.querySelector(`#${valueId}`) as HTMLElement;
      if (fill) fill.style.width = `${pct}%`;
      if (display) display.textContent = pct.toString();
      track.setAttribute('aria-valuenow', pct.toString());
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
      setSlider(trackId, valueId, next);
    });
  }

  function updateUI(): void {
    // Graphics
    (element.querySelector('#setting-quality') as HTMLSelectElement).value = settings.graphics.quality;
    updateSignalBars();
    setToggle('setting-shadows', settings.graphics.shadows);
    setToggle('setting-vsync', settings.graphics.vsync);

    // Audio
    setSlider('slider-master', 'setting-master-value', settings.audio.master);
    setSlider('slider-music', 'setting-music-value', settings.audio.music);
    setSlider('slider-sfx', 'setting-sfx-value', settings.audio.sfx);

    // Gameplay
    setSlider('slider-edgepan', 'setting-edgepan-value', settings.gameplay.edgePanSpeed);
    setSlider('slider-scroll', 'setting-scroll-value', settings.gameplay.scrollSpeed);
    setToggle('setting-grid', settings.gameplay.showGrid);
    (element.querySelector('#setting-healthbars') as HTMLSelectElement).value = settings.gameplay.healthBars;
  }

  function readUI(): void {
    settings = {
      graphics: {
        quality: (element.querySelector('#setting-quality') as HTMLSelectElement).value as GameSettings['graphics']['quality'],
        shadows: getToggle('setting-shadows'),
        vsync: getToggle('setting-vsync'),
      },
      audio: {
        master: getSliderValue('setting-master-value'),
        music: getSliderValue('setting-music-value'),
        sfx: getSliderValue('setting-sfx-value'),
      },
      gameplay: {
        edgePanSpeed: getSliderValue('setting-edgepan-value'),
        scrollSpeed: getSliderValue('setting-scroll-value'),
        showGrid: getToggle('setting-grid'),
        healthBars: (element.querySelector('#setting-healthbars') as HTMLSelectElement).value as GameSettings['gameplay']['healthBars'],
      },
    };
  }

  let escHandler: ((e: KeyboardEvent) => void) | null = null;

  const onEnter = () => {
    settings = loadSettings();
    updateUI();

    // ESC key to go back
    escHandler = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        callbacks.onBack();
      }
    };
    document.addEventListener('keydown', escHandler);

    // Bind events
    element.querySelector('#settings-back-btn')?.addEventListener('click', callbacks.onBack);

    element.querySelector('#settings-apply-btn')?.addEventListener('click', () => {
      readUI();
      saveSettings(settings);
    });

    element.querySelector('#settings-reset-btn')?.addEventListener('click', () => {
      settings = { ...DEFAULT_SETTINGS };
      saveSettings(settings);
      updateUI();
    });

    // Quality dropdown -> update signal bars
    element.querySelector('#setting-quality')?.addEventListener('change', updateSignalBars);

    // Toggle switches
    const toggles = ['setting-shadows', 'setting-vsync', 'setting-grid'];
    for (const id of toggles) {
      const toggle = element.querySelector(`#${id}`) as HTMLElement;
      if (toggle) {
        const handler = () => {
          const isActive = toggle.classList.contains('active');
          setToggle(id, !isActive);
        };
        toggle.addEventListener('click', handler);
        toggle.addEventListener('keydown', (e: KeyboardEvent) => {
          if (e.key === 'Enter' || e.key === ' ') {
            e.preventDefault();
            handler();
          }
        });
      }
    }

    // Bind custom sliders
    bindSlider('slider-master', 'setting-master-value');
    bindSlider('slider-music', 'setting-music-value');
    bindSlider('slider-sfx', 'setting-sfx-value');
    bindSlider('slider-edgepan', 'setting-edgepan-value');
    bindSlider('slider-scroll', 'setting-scroll-value');
  };

  const onExit = () => {
    if (escHandler) {
      document.removeEventListener('keydown', escHandler);
      escHandler = null;
    }
  };

  return {
    type: ScreenType.Settings,
    element,
    onEnter,
    onExit,
  };
}

function createCornerFlourish(position: 'tl' | 'tr' | 'bl' | 'br'): HTMLDivElement {
  const flourish = document.createElement('div');
  flourish.className = `corner-flourish ${position}`;

  const diamond = document.createElement('div');
  diamond.className = 'diamond';

  flourish.appendChild(diamond);
  return flourish;
}

function createSideButtress(side: 'left' | 'right'): HTMLDivElement {
  const buttress = document.createElement('div');
  buttress.className = `buttress-${side}`;
  return buttress;
}

function createWatermark(): HTMLDivElement {
  const watermark = document.createElement('div');
  watermark.className = 'panel-watermark';
  watermark.textContent = '\u2720';
  return watermark;
}

function createPanelHeader(): HTMLDivElement {
  const header = document.createElement('div');
  header.className = 'panel-header';

  const warningLight = document.createElement('div');
  warningLight.className = 'warning-light';

  const title = document.createElement('span');
  title.className = 'title';
  title.textContent = 'COGITATOR SETTINGS';

  const fleetTag = document.createElement('span');
  fleetTag.className = 'fleet-tag';
  fleetTag.textContent = 'SYS-CONFIG';

  header.append(warningLight, title, fleetTag);
  return header;
}

function createSettingsBody(): HTMLDivElement {
  const body = document.createElement('div');
  body.className = 'panel-body settings-body';
  body.append(
    createSectionHeader('GRAPHICS'),
    createSettingsGrid(
      createGraphicsQualityRow(),
      createToggleRow('Shadows:', 'setting-shadows', 'shadows-status', true),
      createToggleRow('VSync:', 'setting-vsync', 'vsync-status', true),
    ),
    createPanelFiligree('\u2726'),
    createSectionHeader('AUDIO'),
    createSettingsGrid(
      createSliderRow('Master Volume:', 'slider-master', 'setting-master-value', 80),
      createSliderRow('Music:', 'slider-music', 'setting-music-value', 70),
      createSliderRow('SFX:', 'slider-sfx', 'setting-sfx-value', 80),
    ),
    createPanelFiligree('\u2020'),
    createSectionHeader('GAMEPLAY'),
    createSettingsGrid(
      createSliderRow('Edge Pan Speed:', 'slider-edgepan', 'setting-edgepan-value', 50),
      createSliderRow('Scroll Speed:', 'slider-scroll', 'setting-scroll-value', 50),
      createToggleRow('Show Grid:', 'setting-grid', 'grid-status', false),
      createHealthBarsRow(),
    ),
  );
  return body;
}

function createSettingsGrid(...rows: HTMLElement[]): HTMLDivElement {
  const grid = document.createElement('div');
  grid.className = 'settings-grid';
  grid.append(...rows);
  return grid;
}

function createSectionHeader(text: string): HTMLDivElement {
  const header = document.createElement('div');
  header.className = 'section-header';
  header.textContent = text;
  return header;
}

function createPanelFiligree(symbol: string): HTMLDivElement {
  const filigree = document.createElement('div');
  filigree.className = 'panel-filigree';
  filigree.append(
    createFiliLine(),
    createFiliSymbol(symbol),
    createFiliLine(),
  );
  return filigree;
}

function createFiliLine(): HTMLSpanElement {
  const line = document.createElement('span');
  line.className = 'fili-line';
  return line;
}

function createFiliSymbol(symbol: string): HTMLSpanElement {
  const sym = document.createElement('span');
  sym.className = 'fili-sym';
  sym.textContent = symbol;
  return sym;
}

function createGraphicsQualityRow(): HTMLDivElement {
  const row = document.createElement('div');
  row.className = 'slider-row';
  row.append(
    createSettingLabel('Quality:'),
    createDropdownWrap(
      'setting-quality',
      [
        ['low', 'Low'],
        ['medium', 'Medium'],
        ['high', 'High'],
        ['ultra', 'Ultra'],
      ],
    ),
    createSignalBars('quality-signal', 4),
  );
  return row;
}

function createSliderRow(label: string, trackId: string, valueId: string, value: number): HTMLDivElement {
  const row = document.createElement('div');
  row.className = 'slider-row';
  row.append(
    createSettingLabel(label),
    createSliderTrack(trackId, value),
    createSliderValue(valueId, value),
  );
  return row;
}

function createToggleRow(label: string, switchId: string, statusId: string, active: boolean): HTMLDivElement {
  const row = document.createElement('div');
  row.className = 'toggle-row';
  row.append(
    createSettingLabel(label),
    createToggleSwitch(switchId, active),
    createToggleStatus(statusId, active),
  );
  return row;
}

function createHealthBarsRow(): HTMLDivElement {
  const row = document.createElement('div');
  row.className = 'slider-row';
  row.append(
    createSettingLabel('Health Bars:'),
    createDropdownWrap(
      'setting-healthbars',
      [
        ['always', 'Always'],
        ['selected', 'Selected Only'],
        ['never', 'Never'],
      ],
    ),
  );
  return row;
}

function createSettingLabel(text: string): HTMLSpanElement {
  const label = document.createElement('span');
  label.className = 'setting-label';
  label.textContent = text;
  return label;
}

function createDropdownWrap(
  selectId: string,
  options: Array<[value: string, label: string]>,
): HTMLDivElement {
  const wrap = document.createElement('div');
  wrap.className = 'dropdown-wrap';

  const select = document.createElement('select');
  select.id = selectId;
  select.className = 'dropdown-select';

  for (const [value, label] of options) {
    const option = document.createElement('option');
    option.value = value;
    option.textContent = label;
    select.appendChild(option);
  }

  const arrow = document.createElement('span');
  arrow.className = 'dropdown-arrow';
  arrow.textContent = '\u25BC';

  wrap.append(select, arrow);
  return wrap;
}

function createSignalBars(id: string, count: number): HTMLDivElement {
  const bars = document.createElement('div');
  bars.className = 'signal-bars';
  bars.id = id;

  for (let i = 0; i < count; i += 1) {
    const bar = document.createElement('div');
    bar.className = 'signal-bar';
    bars.appendChild(bar);
  }

  return bars;
}

function createSliderTrack(trackId: string, value: number): HTMLDivElement {
  const track = document.createElement('div');
  track.className = 'slider-track';
  track.id = trackId;
  track.tabIndex = 0;
  track.setAttribute('role', 'slider');
  track.setAttribute('aria-valuemin', '0');
  track.setAttribute('aria-valuemax', '100');
  track.setAttribute('aria-valuenow', value.toString());

  const fill = document.createElement('div');
  fill.className = 'slider-fill';
  fill.style.width = `${value}%`;

  const thumb = document.createElement('div');
  thumb.className = 'slider-thumb';

  fill.appendChild(thumb);
  track.appendChild(fill);
  return track;
}

function createSliderValue(valueId: string, value: number): HTMLSpanElement {
  const display = document.createElement('span');
  display.className = 'slider-value';
  display.id = valueId;
  display.textContent = value.toString();
  return display;
}

function createToggleSwitch(id: string, active: boolean): HTMLDivElement {
  const toggle = document.createElement('div');
  toggle.className = 'toggle-switch';
  toggle.id = id;
  toggle.tabIndex = 0;
  toggle.setAttribute('role', 'switch');
  toggle.setAttribute('aria-checked', active.toString());
  if (active) {
    toggle.classList.add('active');
  }

  const knob = document.createElement('div');
  knob.className = 'toggle-knob';
  toggle.appendChild(knob);
  return toggle;
}

function createToggleStatus(id: string, active: boolean): HTMLSpanElement {
  const status = document.createElement('span');
  status.className = 'toggle-status';
  status.id = id;
  status.textContent = active ? 'ON' : 'OFF';
  return status;
}

function createFooterButton(
  id: string,
  className: string,
  label: string,
  flourishGlyph: string,
  flourishClassName: string,
): HTMLButtonElement {
  const button = document.createElement('button');
  button.id = id;
  button.className = className;
  setFlourishedButtonLabel(button, label, {
    flourishGlyph,
    flourishClassName,
  });
  return button;
}

function createSettingsFooter(): HTMLDivElement {
  const footer = document.createElement('div');
  footer.className = 'settings-footer';
  footer.append(
    createFooterButton('settings-back-btn', 'menu-btn', 'BACK', '\u2726', 'btn-flourish'),
    createFooterButton('settings-apply-btn', 'menu-btn primary', 'APPLY', '\u269C', 'btn-flourish'),
    createFooterButton('settings-reset-btn', 'menu-btn', 'RESET', '\u2726', 'btn-flourish'),
  );
  return footer;
}
