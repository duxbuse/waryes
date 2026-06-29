import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('../../src/api/ApiClient', () => ({
  getUsername: vi.fn().mockReturnValue(null),
  isAuthenticated: vi.fn().mockReturnValue(false),
}));

vi.mock('../../src/screens/ArmouryScreen', () => ({
  loadSavedDecks: vi.fn().mockReturnValue([]),
}));

vi.mock('../../src/game/map/generateMapAsync', () => ({
  generateMapAsync: vi.fn().mockResolvedValue({
    biome: 'plains',
    width: 10,
    height: 10,
    cellSize: 10,
    terrain: [[0]],
    hills: [],
    mountains: [],
    waterBodies: [],
    roads: [],
    buildings: [],
    captureZones: [],
    deploymentZones: [],
    resupplyPoints: [],
  }),
}));

import { createSkirmishSetupScreen } from '../../src/screens/SkirmishSetupScreen';

const TEST_DIR = dirname(fileURLToPath(import.meta.url));
const SOURCE_FILE = '../../src/screens/SkirmishSetupScreen.ts';

describe('createSkirmishSetupScreen', () => {
  beforeEach(() => {
    document.body.innerHTML = '';
  });

  afterEach(() => {
    document.body.innerHTML = '';
  });

  it('renders the skirmish setup shell and visible control states through DOM nodes', async () => {
    const rng = {
      next: vi.fn()
        .mockReturnValueOnce(0.123456)
        .mockReturnValueOnce(0.654321),
    };
    const onBack = vi.fn();
    const onStartBattle = vi.fn();
    const onHostOnline = vi.fn().mockResolvedValue('ABCD-1234');
    const onCancelHosting = vi.fn();
    const textureWarmupService = {
      warmupLowTierTextures: vi.fn().mockResolvedValue({
        tier: 'low',
        status: 'ready',
        manifestVersion: '2026.06.25-1',
        requiredBytes: 12345,
        cachedBytes: 12345,
        downloadBytes: 0,
        message: 'Low-tier textures are ready.',
      }),
    };

    const screen = createSkirmishSetupScreen({
      onBack,
      onStartBattle,
      onHostOnline,
      onCancelHosting,
    }, rng, textureWarmupService);

    screen.onEnter?.();
    await Promise.resolve();
    await Promise.resolve();

    const element = screen.element;
    const team1Slots = element.querySelector('#team1-slots');
    const team2Slots = element.querySelector('#team2-slots');
    const deckPreview = element.querySelector('#deck-preview');
    const startBtn = element.querySelector('#skirmish-start-btn') as HTMLButtonElement | null;
    const hostBtn = element.querySelector('#skirmish-host-online-btn') as HTMLButtonElement | null;

    expect(element.id).toBe('skirmish-setup-screen');
    expect(team1Slots?.children).toHaveLength(5);
    expect(team2Slots?.children).toHaveLength(5);
    expect(team1Slots?.textContent).toContain('Guest-');
    expect(deckPreview?.textContent).toContain('Quick Start Deck');
    expect(deckPreview?.textContent).toContain('Activation Points');
    expect(startBtn?.textContent).toContain('START BATTLE');
    expect(hostBtn?.textContent).toContain('HOST ONLINE');

    hostBtn?.dispatchEvent(new MouseEvent('click', { bubbles: true }));
    await Promise.resolve();
    await Promise.resolve();

    expect(onHostOnline).toHaveBeenCalledTimes(1);
    expect(hostBtn?.textContent).toContain('HOSTING');
    expect(hostBtn?.textContent).toContain('press to cancel');

    screen.onExit?.();

    expect(onCancelHosting).toHaveBeenCalledTimes(1);
    expect(onStartBattle).not.toHaveBeenCalled();
    expect(onBack).not.toHaveBeenCalled();
  });

  it('starts low-tier texture warmup on enter and blocks battle start while textures are missing', async () => {
    const rng = {
      next: vi.fn()
        .mockReturnValueOnce(0.123456)
        .mockReturnValueOnce(0.654321),
    };
    const onStartBattle = vi.fn();
    const textureWarmupService = {
      warmupLowTierTextures: vi.fn().mockResolvedValue({
        tier: 'low',
        status: 'missing',
        manifestVersion: '2026.06.25-1',
        requiredBytes: 12345,
        cachedBytes: 0,
        downloadBytes: 12345,
        message: 'Low-tier textures are missing from cache.',
      }),
    };

    const screen = createSkirmishSetupScreen({
      onBack: vi.fn(),
      onStartBattle,
      onHostOnline: vi.fn().mockResolvedValue(null),
      onCancelHosting: vi.fn(),
    }, rng, textureWarmupService);

    screen.onEnter?.();
    await Promise.resolve();
    await Promise.resolve();

    const status = screen.element.querySelector('#texture-warmup-status');
    const startBtn = screen.element.querySelector('#skirmish-start-btn') as HTMLButtonElement | null;

    expect(textureWarmupService.warmupLowTierTextures).toHaveBeenCalledTimes(1);
    expect(status?.textContent).toContain('LOW-TIER TEXTURES ARE MISSING');
    expect(status?.textContent).toContain('match start stays blocked');
    expect(startBtn?.disabled).toBe(true);

    startBtn?.dispatchEvent(new MouseEvent('click', { bubbles: true }));
    expect(onStartBattle).not.toHaveBeenCalled();
  });

  it('uses the injected deterministic RNG for the guest label, initial map seed, and reseed button', async () => {
    const rng = {
      next: vi.fn()
        .mockReturnValueOnce(0.123456)
        .mockReturnValueOnce(0.654321)
        .mockReturnValueOnce(0.987654),
    };
    const expectedGuestId = Math.floor(0.123456 * 900) + 100;
    const expectedInitialSeed = Math.floor(0.654321 * 999999);
    const expectedRerollSeed = Math.floor(0.987654 * 999999);

    const screen = createSkirmishSetupScreen({
      onBack: vi.fn(),
      onStartBattle: vi.fn(),
      onHostOnline: vi.fn().mockResolvedValue(null),
      onCancelHosting: vi.fn(),
    }, rng);

    screen.onEnter?.();
    await Promise.resolve();

    const team1Slots = screen.element.querySelector('#team1-slots');
    const mapSeedInput = screen.element.querySelector('#map-seed') as HTMLInputElement | null;
    const randomSeedButton = screen.element.querySelector('#random-seed-btn') as HTMLButtonElement | null;

    expect(team1Slots?.textContent).toContain(`Guest-${expectedGuestId}`);
    expect(mapSeedInput?.value).toBe(String(expectedInitialSeed));

    randomSeedButton?.dispatchEvent(new MouseEvent('click', { bubbles: true }));

    expect(mapSeedInput?.value).toBe(String(expectedRerollSeed));
  });

  it('restores the cached multiplayer deck selection on a later visit', async () => {
    const storage = new Map<string, string>([['waryes_friend_test_deck_id', 'deck-1']]);
    storage.set('stellarSiege_decks', JSON.stringify([
      {
        id: 'deck-1',
        name: 'Cached Deck',
        divisionId: 'division-a',
        units: [],
        activationPoints: 0,
      },
    ]));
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

    const screen = createSkirmishSetupScreen({
      onBack: vi.fn(),
      onStartBattle: vi.fn(),
      onHostOnline: vi.fn().mockResolvedValue(null),
      onCancelHosting: vi.fn(),
    }, {
      next: vi.fn()
        .mockReturnValueOnce(0.123456)
        .mockReturnValueOnce(0.654321),
    });

    screen.onEnter?.();
    await Promise.resolve();
    await Promise.resolve();

    const deckSelect = screen.element.querySelector('#your-deck-select') as HTMLSelectElement | null;
    const deckPreview = screen.element.querySelector('#deck-preview');

    expect(deckSelect?.value).toBe('deck-1');
    expect(deckPreview?.textContent).toContain('Cached Deck');
  });

  it('allows battle start once low-tier textures are reported ready', async () => {
    const rng = {
      next: vi.fn()
        .mockReturnValueOnce(0.123456)
        .mockReturnValueOnce(0.654321),
    };
    const onStartBattle = vi.fn();
    const textureWarmupService = {
      warmupLowTierTextures: vi.fn().mockResolvedValue({
        tier: 'low',
        status: 'ready',
        manifestVersion: '2026.06.25-1',
        requiredBytes: 12345,
        cachedBytes: 12345,
        downloadBytes: 0,
        message: 'Low-tier textures are ready.',
      }),
    };

    const screen = createSkirmishSetupScreen({
      onBack: vi.fn(),
      onStartBattle,
      onHostOnline: vi.fn().mockResolvedValue(null),
      onCancelHosting: vi.fn(),
    }, rng, textureWarmupService);

    screen.onEnter?.();
    await Promise.resolve();
    await Promise.resolve();

    const status = screen.element.querySelector('#texture-warmup-status');
    const startBtn = screen.element.querySelector('#skirmish-start-btn') as HTMLButtonElement | null;

    expect(status?.textContent).toContain('LOW-TIER TEXTURES ARE READY');
    expect(startBtn?.disabled).toBe(false);

    startBtn?.dispatchEvent(new MouseEvent('click', { bubbles: true }));
    expect(onStartBattle).toHaveBeenCalledTimes(1);
  });

  it('does not import the ambient gameRNG singleton into the setup screen', () => {
    const sourcePath = resolve(TEST_DIR, SOURCE_FILE);
    const source = readFileSync(sourcePath, 'utf8');

    expect(source).not.toMatch(/\bgameRNG\b/);
  });

  it('does not use raw HTML assignment in the skirmish setup screen', () => {
    const sourcePath = resolve(TEST_DIR, SOURCE_FILE);
    const source = readFileSync(sourcePath, 'utf8');

    expect(source).not.toMatch(/\b(?:innerHTML|outerHTML|insertAdjacentHTML)\b/);
  });
});
