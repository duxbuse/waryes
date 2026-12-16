import { createQuickStartDeck, getStarterDeckById } from '../../src/data/starterDecks';
import { DEFAULT_MAP_SIZE, PLAYABLE_MAP_SIZES, mapSizeLabel } from '@shared/data/mapSizes';
import { getMatchRules } from '@shared/simulation/MatchRules';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('../../src/api/ApiClient', () => ({
  getUsername: vi.fn().mockReturnValue(null),
  isAuthenticated: vi.fn().mockReturnValue(false),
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
    captureZones: [
      { id: 'zone_A', name: 'Alpha', x: -0.25, z: 0, objectiveX: 0, width: 1, height: 1, pointsPerTick: 1 },
      { id: 'zone_C', name: 'Charlie', x: 0.8, z: 0, width: 1, height: 1, pointsPerTick: 3 },
    ],
    deploymentZones: [],
    resupplyPoints: [],
  }),
}));

import { createSkirmishSetupScreen } from '../../src/screens/SkirmishSetupScreen';
import { generateMapAsync } from '../../src/game/map/generateMapAsync';
import { saveTextureQualitySelection } from '../../src/game/textures/textureSettings';

import type { TextureWarmupService } from '../../src/game/textures/textureWarmup';

function openSetup({
  next = () => 0.123, onHostOnline = vi.fn(),
  warmupTextureTier = vi.fn<TextureWarmupService['warmupTextureTier']>(async tier => ({
    tier, status: 'ready', manifestVersion: 'test', requiredBytes: 100,
    cachedBytes: 100, downloadBytes: 0, message: 'Cached',
  })),
} = {}) {
  const onStartBattle = vi.fn();
  const onBack = vi.fn();
  const screen = createSkirmishSetupScreen({ onBack, onStartBattle, onHostOnline }, { next }, { warmupTextureTier });
  screen.onEnter?.();
  const { element } = screen;
  const start = element.querySelector<HTMLButtonElement>('#skirmish-start-btn')!;
  const status = element.querySelector('#texture-warmup-status')!;
  return { screen, element, start, status, onBack, onStartBattle, onHostOnline, warmupTextureTier };
}

describe('createSkirmishSetupScreen', () => {
  beforeEach(() => localStorage.clear());
  afterEach(() => localStorage.clear());

  it('offers the playable sizes and keeps the default consistent from preview to play', async () => {
    const { element, screen, start, onStartBattle, onHostOnline } = openSetup();
    const sizes = [...element.querySelectorAll<HTMLButtonElement>('.size-btn')];
    expect(sizes.map(button => button.textContent)).toEqual(PLAYABLE_MAP_SIZES.map(mapSizeLabel));
    expect(sizes.filter(button => button.getAttribute('aria-pressed') === 'true').map(button => button.dataset.size)).toEqual([DEFAULT_MAP_SIZE]);
    expect(generateMapAsync).toHaveBeenLastCalledWith(expect.any(Number), DEFAULT_MAP_SIZE, undefined, undefined, expect.any(AbortSignal));
    const biome = element.querySelector<HTMLSelectElement>('#biome-select')!;
    const plains = biome.querySelector('option[value="plains"]')!;
    expect(biome.options[0]!.text).toBe('Auto (From Seed)');
    await vi.waitFor(() => expect(start.disabled).toBe(false));
    start.click();
    expect(onStartBattle).toHaveBeenCalledWith(expect.objectContaining({ mapSize: DEFAULT_MAP_SIZE }));
    sizes[0]!.click();
    expect(plains.textContent).toBe('River countryside');
    biome.value = 'plains';
    biome.dispatchEvent(new Event('change'));
    sizes[2]!.click();
    expect(plains.textContent).toBe('Plains');
    expect(generateMapAsync).toHaveBeenLastCalledWith(expect.any(Number), 'xxl', 'plains', undefined, expect.any(AbortSignal));
    element.querySelector<HTMLButtonElement>('#skirmish-host-online-btn')!.click();
    expect(onHostOnline).toHaveBeenCalledWith(expect.objectContaining({ mapSize: 'xxl', biome: 'plains' }));
    screen.onExit?.();
  });

  it('reports the generated zone count and active rules next to the complete preview', async () => {
    const { element, screen, onBack } = openSetup();
    const panel = element.querySelector('.map-preview-section')!;
    await vi.waitFor(() => expect(panel.textContent).toContain('2 zones'));
    expect(panel.textContent).toContain('Plains');
    const rules = getMatchRules(DEFAULT_MAP_SIZE);
    expect(panel.textContent).toContain('2,000 points');
    expect(panel.textContent).toContain(rules.durationSeconds / 60 + ' min');
    expect(panel.querySelector('canvas')!.width).toBeGreaterThanOrEqual(360);
    element.querySelector<HTMLButtonElement>('[data-size="large"]')!.click();
    expect(panel.textContent).not.toContain('2 zones');
    await vi.waitFor(() => expect(panel.textContent).toContain('2 zones'));
    expect(panel.textContent).toContain('200 points');
    expect(panel.textContent).toContain('10 min');
    expect(panel.textContent).toContain('30 s');
    element.querySelector<HTMLButtonElement>('#skirmish-back-btn')!.click();
    expect(onBack).toHaveBeenCalledOnce();
    screen.onExit?.();
  });

  it('marks objectives at their field positions and describes the deployment ink in the key', async () => {
    const { screen } = openSetup();
    const canvas = screen.element.querySelector('canvas')!;
    const labels = vi.spyOn(canvas.getContext('2d')!, 'fillText');
    await vi.waitFor(() => expect(screen.element.querySelector('#map-summary')?.textContent).toContain('2 zones'));
    const centre = canvas.width / 2;
    expect(labels.mock.calls.some(([text, x]) => text === 'A' && x === centre)).toBe(true);
    expect(labels.mock.calls.some(([text, x]) => text === 'C' && x > centre && x < canvas.width)).toBe(true);
    // Keep the gap between two close flags clear of numbers.
    expect(labels.mock.calls.find(([text]) => text === '1')?.[1]).toBeLessThan(centre);
    expect(labels.mock.calls.find(([text]) => text === '3')?.[1]).toBeGreaterThan(centre);
    expect(canvas.getAttribute('aria-label')).toContain('Alpha (1 VP), Charlie (3 VP)');
    const legend = screen.element.querySelector('.map-key');
    expect(legend?.textContent).toContain('Defenders');
    expect(legend?.textContent).toContain('VP / 4 s');
    expect(legend?.textContent).toContain('Attackers');
    screen.onExit?.();
  });

  it('keeps CPU difficulty, deck and team seats through roster changes and hosting', async () => {
    const { screen, element, onHostOnline } = openSetup();
    const clickSeat = (slot: number, action: string) => element.querySelector<HTMLButtonElement>(
      `#team1-slots [data-slot="${slot}"][data-action="${action}"]`,
    )!.click();
    const matchup = element.querySelector('.team-strength');
    expect(matchup?.textContent).toBe('1 vs 1');
    clickSeat(3, 'cpu');
    expect(matchup?.textContent).toBe('2 vs 1');
    const difficulty = element.querySelector<HTMLSelectElement>('#team1-slots .difficulty-select')!;
    expect(difficulty.getAttribute('aria-label')).toContain('slot 4');
    difficulty.value = 'Hard';
    difficulty.dispatchEvent(new Event('change'));
    const deck = element.querySelector<HTMLSelectElement>('#team1-slots .cpu .deck-select')!;
    deck.selectedIndex = 1;
    deck.dispatchEvent(new Event('change'));
    clickSeat(1, 'open');
    clickSeat(2, 'cpu');
    clickSeat(2, 'close');
    expect(matchup?.textContent).toBe('3 vs 1');
    element.querySelector<HTMLButtonElement>('#skirmish-host-online-btn')!.click();
    const { team1, team2 } = onHostOnline.mock.calls[0]![0];
    expect(team1.map((seat: { type: string }) => seat.type)).toEqual(['YOU', 'OPEN', 'CLOSED', 'CPU', 'CLOSED']);
    expect(team1[3]).toMatchObject({ difficulty: 'Hard', deckId: deck.value });
    expect(team2[0].difficulty).toBe('Medium');
    screen.onExit?.();
  });

  it('does not repeat reseed or navigation actions after returning to setup', () => {
    const next = vi.fn(() => 0.25);
    const { screen, onBack } = openSetup({ next });
    screen.onExit?.();
    screen.onEnter?.();
    next.mockClear();
    screen.element.querySelector<HTMLButtonElement>('#random-seed-btn')!.click();
    screen.element.querySelector<HTMLButtonElement>('#skirmish-back-btn')!.click();
    expect(next).toHaveBeenCalledOnce();
    expect(onBack).toHaveBeenCalledOnce();
    screen.onExit?.();
  });

  it('renders the skirmish setup shell and visible control states through DOM nodes', async () => {
    let finishHosting!: () => void;
    const onHostOnline = vi.fn(() => new Promise<void>(resolve => { finishHosting = resolve; }));
    const { screen, element, onStartBattle, onBack, start: startBtn } = openSetup({ onHostOnline });
    const team1Slots = element.querySelector('#team1-slots');
    const team2Slots = element.querySelector('#team2-slots');
    const deckPreview = element.querySelector('#deck-preview');
    const hostBtn = element.querySelector('#skirmish-host-online-btn') as HTMLButtonElement | null;
    await vi.waitFor(() => expect(startBtn?.disabled).toBe(false));

    expect(element.id).toBe('skirmish-setup-screen');
    expect(team1Slots?.children).toHaveLength(5);
    expect(team2Slots?.children).toHaveLength(5);
    expect(team1Slots?.textContent).toContain('Guest-');
    expect(team1Slots?.textContent).not.toContain('CPU (Medium)');
    expect(team2Slots?.querySelectorAll('.difficulty-select').length).toBe(1);
    expect(element.querySelector('.size-btn.active')?.getAttribute('data-size')).toBe(DEFAULT_MAP_SIZE);
    expect(team2Slots?.querySelector<HTMLSelectElement>('.deck-select')?.value).toBe('starter_sdf_7th_mechanized');
    expect(deckPreview?.textContent).toContain('Quick Start Deck');
    expect(deckPreview?.textContent).toContain('Activation Points');
    expect(startBtn?.textContent).toContain('START BATTLE');
    expect(hostBtn?.textContent).toContain('HOST ONLINE');

    hostBtn?.dispatchEvent(new MouseEvent('click', { bubbles: true }));

    expect(onHostOnline).toHaveBeenCalledTimes(1);
    expect(hostBtn?.disabled).toBe(true);
    expect(hostBtn?.textContent).toContain('CONNECTING');

    finishHosting();
    await Promise.resolve();
    expect(hostBtn?.disabled).toBe(false);
    expect(hostBtn?.textContent).toContain('HOST ONLINE');

    screen.onExit?.();

    expect(onStartBattle).not.toHaveBeenCalled();
    expect(onBack).not.toHaveBeenCalled();
  });

  it('starts High texture warmup by default and waits for it before battle start', async () => {
    const warmupTextureTier = vi.fn<TextureWarmupService['warmupTextureTier']>((tier, progress) => {
      progress?.({
        tier, status: 'warming', manifestVersion: 'test', requiredBytes: 12345,
        cachedBytes: 0, downloadBytes: 12345, message: 'Downloading High textures.',
      });
      return new Promise<never>(() => {});
    });
    const { screen, onStartBattle, status, start: startBtn } = openSetup({ warmupTextureTier });

    await vi.waitFor(() => expect(warmupTextureTier).toHaveBeenCalledTimes(1));
    expect(warmupTextureTier).toHaveBeenCalledWith('high', expect.any(Function));
    expect(status?.textContent).toContain('WARMING HIGH-TIER TEXTURES');
    expect(startBtn?.disabled).toBe(true);

    startBtn?.dispatchEvent(new MouseEvent('click', { bubbles: true }));
    expect(onStartBattle).not.toHaveBeenCalled();
    screen.onExit?.();
  });

  it('shows city presets for Urban and uses the selection for preview and match creation', async () => {
    const { screen, element, onStartBattle, onHostOnline, start } = openSetup();
    element.querySelector<HTMLButtonElement>('.size-btn[data-size="xl"]')!.click();
    const cityRow = element.querySelector<HTMLElement>('#urban-city-row')!;
    const city = element.querySelector<HTMLSelectElement>('#urban-city-select')!;
    const biome = element.querySelector<HTMLSelectElement>('#biome-select')!;
    expect(cityRow.hidden).toBe(true);
    expect(city.disabled).toBe(true);

    biome.value = 'cities';
    biome.dispatchEvent(new Event('change'));
    expect(cityRow.hidden).toBe(false);
    expect(city.disabled).toBe(false);
    expect([...city.options].filter(option => option.value)).toHaveLength(20);

    city.value = 'tokyo';
    city.dispatchEvent(new Event('change'));
    const seed = Number(element.querySelector<HTMLInputElement>('#map-seed')!.value);
    expect(generateMapAsync).toHaveBeenLastCalledWith(seed, 'xl', 'cities', 'tokyo', expect.any(AbortSignal));

    await vi.waitFor(() => expect(start.disabled).toBe(false));
    start.click();
    element.querySelector<HTMLButtonElement>('#skirmish-host-online-btn')!.click();
    expect(onStartBattle).toHaveBeenCalledWith(expect.objectContaining({ urbanCity: 'tokyo' }));
    expect(onHostOnline).toHaveBeenCalledWith(expect.objectContaining({ urbanCity: 'tokyo' }));

    biome.value = 'plains';
    biome.dispatchEvent(new Event('change'));
    expect(cityRow.hidden).toBe(true);
    expect(generateMapAsync).toHaveBeenLastCalledWith(seed, 'xl', 'plains', undefined, expect.any(AbortSignal));
    screen.onExit?.();
  });

  it('stops obsolete preview workers when the map changes or setup closes', async () => {
    const real = await vi.importActual<typeof import('../../src/game/map/generateMapAsync')>('../../src/game/map/generateMapAsync');
    vi.mocked(generateMapAsync).mockImplementationOnce(real.generateMapAsync).mockImplementationOnce(real.generateMapAsync);
    const terminate = vi.fn();
    vi.stubGlobal('Worker', class { postMessage() {} terminate = terminate; });
    try {
      const { element, screen } = openSetup();
      element.querySelector<HTMLButtonElement>('#random-seed-btn')!.click();
      expect(terminate).toHaveBeenCalledOnce();
      screen.onExit?.();
      expect(terminate).toHaveBeenCalledTimes(2);
    } finally {
      vi.unstubAllGlobals();
    }
  });

  it('keeps Start disabled through obsolete and current worker failures until the selected city is ready', async () => {
    const { screen, start, onStartBattle } = openSetup();
    const loading = screen.element.querySelector('#map-loading')!;
    const biome = screen.element.querySelector<HTMLSelectElement>('#biome-select')!;
    const cities = screen.element.querySelector<HTMLSelectElement>('#urban-city-select')!;
    biome.value = 'cities';
    biome.dispatchEvent(new Event('change'));
    await vi.waitFor(() => expect(start.disabled).toBe(false));

    type Battlefield = Awaited<ReturnType<typeof generateMapAsync>>;
    let rejectTokyo!: (error: Error) => void;
    let rejectCairo!: (error: Error) => void;
    vi.mocked(generateMapAsync)
      .mockReturnValueOnce(new Promise<Battlefield>((_, reject) => { rejectTokyo = reject; }))
      .mockReturnValueOnce(new Promise<Battlefield>((_, reject) => { rejectCairo = reject; }));

    cities.value = 'tokyo';
    cities.dispatchEvent(new Event('change'));
    cities.value = 'cairo';
    cities.dispatchEvent(new Event('change'));

    rejectTokyo(new Error('Obsolete request failed'));
    await Promise.resolve();
    await Promise.resolve();
    expect(start.disabled).toBe(true);
    expect(loading.textContent).toContain('Generating');
    expect(loading.classList.contains('hidden')).toBe(false);

    rejectCairo(new Error('Current request failed'));
    await vi.waitFor(() => expect(loading.textContent).toContain('Select a map size to retry'));
    expect(start.disabled).toBe(true);
    start.click();
    expect(onStartBattle).not.toHaveBeenCalled();

    const retryMap: Battlefield = {
      ...await generateMapAsync(1, 'xxl'),
      biome: 'cities',
      urban: { blocks: [], cityId: 'cairo' },
    };
    vi.mocked(generateMapAsync).mockResolvedValueOnce(retryMap);
    screen.element.querySelector<HTMLButtonElement>('.size-btn[data-size="xxl"]')!.click();
    await vi.waitFor(() => expect(start.disabled).toBe(false));
    expect(loading.classList.contains('hidden')).toBe(true);
    start.click();
    expect(onStartBattle).toHaveBeenCalledWith(expect.objectContaining({ urbanCity: 'cairo', existingMap: retryMap }));
    screen.onExit?.();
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

    const { screen } = openSetup(rng);
    await Promise.resolve();
    const team1Slots = screen.element.querySelector('#team1-slots');
    const mapSeedInput = screen.element.querySelector('#map-seed') as HTMLInputElement | null;
    const randomSeedButton = screen.element.querySelector('#random-seed-btn') as HTMLButtonElement | null;

    expect(team1Slots?.textContent).toContain(`Guest-${expectedGuestId}`);
    expect(mapSeedInput?.value).toBe(String(expectedInitialSeed));

    randomSeedButton?.dispatchEvent(new MouseEvent('click', { bubbles: true }));

    expect(mapSeedInput?.value).toBe(String(expectedRerollSeed));
    screen.onExit?.();
  });

  it('restores the cached multiplayer deck selection on a later visit', async () => {
    const { screen } = openSetup();
    screen.onExit?.();
    localStorage.setItem('waryes_friend_test_deck_id', 'deck-1');
    localStorage.setItem('stellarSiege_decks', JSON.stringify([{
      ...createQuickStartDeck(), id: 'deck-1', name: 'Cached Deck', emblem: '✦ Star', description: 'Hold fast',
    }]));
    screen.onEnter?.();
    const deckSelect = screen.element.querySelector('#your-deck-select') as HTMLSelectElement | null;
    const deckPreview = screen.element.querySelector('#deck-preview');

    expect(deckSelect?.value).toBe('deck-1');
    expect(deckPreview?.textContent).toContain('✦ Cached Deck');
    expect(deckPreview?.querySelector('p')?.textContent).toBe('Hold fast');
    expect(deckSelect?.getAttribute('aria-describedby')).toBe(deckPreview?.id);
    screen.onExit?.();
  });

  it('updates the division, plan and portrait when changing the commander deck', () => {
    const { screen } = openSetup();
    const preview = screen.element.querySelector('#deck-preview')!;
    const deck = screen.element.querySelector<HTMLSelectElement>('#your-deck-select')!;
    deck.value = 'starter_vanguard_1st_veteran';
    deck.dispatchEvent(new Event('change'));
    expect(preview.querySelector('[data-faction="vanguard"]')).not.toBeNull();
    expect(preview.textContent).toContain('1st Veteran Company');
    expect(preview.querySelector('p')?.textContent).toBe(getStarterDeckById(deck.value)?.description);
    deck.value = 'default_deck';
    deck.dispatchEvent(new Event('change'));
    expect(preview.querySelector('[data-faction="sdf"]')).not.toBeNull();
    expect(preview.textContent).toContain('7th Mechanized Infantry');
    expect(preview.querySelector('p')?.textContent).toBe(createQuickStartDeck().description);
    expect(preview.textContent).toMatch(/\d+ squads · \d+ infantry · \d+ armed carriers/);
    deck.value = '';
    deck.dispatchEvent(new Event('change'));
    expect(preview.querySelector('[data-faction]')).toBeNull();
    screen.onExit?.();
  });

  it.each(['low', 'high'] as const)('prepares the saved %s pack before starting and passes it to the match', async (tier) => {
    saveTextureQualitySelection(tier);
    const { screen, start, status, onStartBattle, warmupTextureTier } = openSetup();
    expect(start.disabled).toBe(true);
    await vi.waitFor(() => expect(start.disabled).toBe(false));
    start.click();

    expect(status.textContent).toContain(tier.toUpperCase() + '-TIER TEXTURES ARE READY');
    expect(onStartBattle).toHaveBeenCalledOnce();
    expect(warmupTextureTier).toHaveBeenCalledTimes(1);
    expect(warmupTextureTier).toHaveBeenCalledWith(tier, expect.any(Function));
    expect(onStartBattle).toHaveBeenCalledWith(expect.objectContaining({ textureTier: tier }));
    screen.onExit?.();
  });

  it('allows a Low match even when browser storage is unavailable for the saved High pack', async () => {
    saveTextureQualitySelection('high');
    const warmupTextureTier = vi.fn<TextureWarmupService['warmupTextureTier']>(async tier => ({
      tier, status: 'failed', manifestVersion: 'test', requiredBytes: 100,
      cachedBytes: 0, downloadBytes: 100, message: 'Browser storage is unavailable.',
    }));
    const { screen, start, onStartBattle } = openSetup({ warmupTextureTier });
    await vi.waitFor(() => expect(start.disabled).toBe(false));
    expect(screen.element.querySelector('#texture-warmup-status')?.textContent).toContain('Using Low textures on demand.');
    start.click();

    expect(warmupTextureTier.mock.calls.map(([tier]) => tier)).toEqual(['high', 'low']);
    expect(onStartBattle).toHaveBeenCalledWith(expect.objectContaining({ textureTier: 'low' }));
    screen.onExit?.();
  });
});
