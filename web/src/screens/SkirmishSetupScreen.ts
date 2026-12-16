/**
 * SkirmishSetupScreen - Setup screen before battle
 */

import { createEl, div } from '../ui/elements';
import { DEFAULT_MAP_SIZE, mapSizeLabel, PLAYABLE_MAP_SIZES } from '@shared/data/mapSizes';
import { getMatchRules } from '@shared/simulation/MatchRules';
import { ScreenType, type Screen } from '../core/ScreenManager';
import { getUrbanCityProfile, WORLD_URBAN_CITIES, type UrbanCityId } from '@shared/maps/urban/urbanCityProfiles';
import type { GameMap, DeckData, MapSize, BiomeType } from '../data/types';
import { STARTER_DECKS } from '../data/starterDecks';
import { getDivisionById } from '../data/factions';
import { dismountHint, infantryStrength } from '../data/unitStats';
import { BIOME_CONFIGS } from '../data/biomeConfigs';
import { getUsername, isAuthenticated } from '../api/ApiClient';
import { drawSkirmishMap } from './drawSkirmishMap';
import { generateMapAsync } from '../game/map/generateMapAsync';
import {
  createBrowserTextureWarmupService,
  describeTextureWarmupState,
  type TextureWarmupService,
  type TextureWarmupState,
} from '../game/textures/textureWarmup';
import { getPreferredTextureTier } from '../game/textures/textureSettings';
import { prepareMatchTextures } from '../game/textures/prepareMatchTextures';
import type { TextureTier } from '../game/textures/textureManifest';
import {
  createQuickStartDeck,
  getCachedFriendTestDeckId,
  loadFriendTestSavedDecks,
  resolveFriendTestDeck,
  setCachedFriendTestDeckId,
  FRIEND_TEST_DEFAULT_DECK_ID,
} from '../data/friendTestDecks';

type RandomSource = {
  next(): number;
};

export type SlotType = 'YOU' | 'CPU' | 'OPEN' | 'CLOSED';
export type CPUDifficulty = 'Easy' | 'Medium' | 'Hard';

export interface PlayerSlot {
  type: SlotType;
  difficulty: CPUDifficulty;
  deckId?: string;
}

export interface SkirmishConfig {
  deck: DeckData | null;
  mapSize: MapSize;
  mapSeed: number;
  biome?: BiomeType;  // Optional biome override (undefined = auto-select from seed)
  urbanCity?: UrbanCityId;
  team1: PlayerSlot[];
  team2: PlayerSlot[];
  existingMap?: GameMap;
  textureTier?: TextureTier;
}

export interface SkirmishSetupCallbacks {
  onBack: () => void;
  onStartBattle: (config: SkirmishConfig) => void;
  onHostOnline: (config: SkirmishConfig) => Promise<void>;
}

// Generate a stable guest name for unauthenticated players.
function getPlayerDisplayName(guestId: number): string {
  if (isAuthenticated()) {
    return getUsername() ?? `Guest-${guestId}`;
  }
  return `Guest-${guestId}`;
}

export function createSkirmishSetupScreen(
  callbacks: SkirmishSetupCallbacks,
  rng: RandomSource,
  textureWarmupService: Pick<TextureWarmupService, 'warmupTextureTier'> = createBrowserTextureWarmupService(),
): Screen {
  // Default to Quick Start deck
  const guestId = Math.floor(rng.next() * 900) + 100;
  let selectedDeck: DeckData | null = resolveFriendTestDeck(getCachedFriendTestDeckId()) ?? createQuickStartDeck();
  // Keep the timed multiplayer combat fixture out of normal builds and previews.
  const compactFixture = import.meta.env.MODE === 'e2e' && new URLSearchParams(location.search).get('fixture') === 'compact';
  let mapSize: MapSize = compactFixture ? 'small' : DEFAULT_MAP_SIZE;
  let mapSeed = Math.floor(rng.next() * 999999);
  let selectedBiome: BiomeType | undefined = undefined;  // undefined = auto-select from seed
  let selectedUrbanCity: UrbanCityId | undefined;
  let generatedMap: GameMap | null = null;
  let isGeneratingMap = false;
  let previewController: AbortController | undefined;
  let textureWarmupState: TextureWarmupState | undefined;
  let preparedTextureTier: TextureTier | undefined;
  let textureNotice: string | undefined;
  let textureWarmupRequest = 0;

  // Team configuration (5v5 format)
  // An empty slot can still become a CPU or an open seat.
  const roster = (first: SlotType): PlayerSlot[] => Array.from({length:5}, (_,i)=>({
    type: i === 0 ? first : 'CLOSED', difficulty:'Medium',
  }));
  const team1 = roster('YOU');
  const team2 = roster('CPU');
  if (STARTER_DECKS[0]) team2[0]!.deckId = STARTER_DECKS[0].id;

  const element = document.createElement('div');
  element.id = 'skirmish-setup-screen';
  element.replaceChildren(buildSkirmishSetupShell(mapSeed));

  function createDiv(className: string, id?: string) {
    return createEl('div', { className, ...(id && { id }) });
  }

  function createSpan(className: string, text = '') {
    return createEl('span', { className, text });
  }

  function createButton(className: string, id?: string, text = '') {
    return createEl('button', { className, ...(id && { id }), text, attrs: { type: 'button' } });
  }

  function buildSetupSection(title: string, content: HTMLElement, className: string) {
    return div('setup-section ' + className, createEl('h3', { text: title }), content);
  }

  function buildTextureWarmupStatus() {
    return createEl('div', {
      id: 'texture-warmup-status', className: 'texture-warmup-status', attrs: { 'aria-live': 'polite', role: 'status' },
    });
  }

  function buildSettingRow(labelText: string, content: HTMLElement): HTMLDivElement {
    const row = createDiv('setting-row');
    const label = document.createElement('label');
    label.textContent = labelText;
    const field = content.matches('select, input') ? content : content.querySelector('input');
    if (field?.id) label.htmlFor = field.id;
    else {
      content.setAttribute('role', 'group');
      content.setAttribute('aria-label', labelText);
    }
    row.append(label, content);
    return row;
  }

  function buildSizeButtons(): HTMLDivElement {
    const container = createDiv('size-buttons');
    const sizes: readonly MapSize[] = compactFixture ? ['small'] : PLAYABLE_MAP_SIZES;
    for (const size of sizes) {
      const button = createButton(`size-btn${size === mapSize ? ' active' : ''}`);
      button.dataset['size'] = size;
      button.setAttribute('aria-pressed', String(size === mapSize));
      button.textContent = mapSizeLabel(size);
      container.append(button);
    }

    return container;
  }

  function buildSeedInputRow(seedValue: number): HTMLDivElement {
    const row = createDiv('seed-input-row');
    const input = document.createElement('input');
    input.type = 'number';
    input.id = 'map-seed';
    input.className = 'seed-input';
    input.value = String(seedValue);
    const randomButton = createButton('random-btn', 'random-seed-btn', 'Random');
    row.append(input, randomButton);
    return row;
  }

  function buildBiomeSelect(): HTMLSelectElement {
    const select = document.createElement('select');
    select.id = 'biome-select';
    select.className = 'biome-select';
    const options: Array<[string, string]> = [
      ['', 'Auto (From Seed)'],
      ['rainforest', 'Rainforest'],
      ['tundra', 'Tundra'],
      ['mesa', 'Mesa'],
      ['mountains', 'Mountains'],
      ['plains', 'Plains'],
      ['cities', 'Urban'],
    ];
    select.append(...options.map(([value, label]) => new Option(label, value)));
    return select;
  }

  function buildUrbanCityRow(): HTMLDivElement {
    const select = document.createElement('select');
    select.id = 'urban-city-select';
    select.className = 'setup-select';
    select.disabled = true;
    select.append(new Option('Melbourne, Australia', ''));
    for (const { id, name, country } of WORLD_URBAN_CITIES) {
      select.append(new Option(`${name}, ${country}`, id));
    }

    const row = buildSettingRow('City', select);
    row.id = 'urban-city-row';
    row.hidden = true;
    return row;
  }

  function buildMapPreviewShell(): HTMLDivElement {
    const preview = createDiv('map-preview', 'map-preview');
    const canvas = document.createElement('canvas');
    canvas.id = 'preview-canvas';
    canvas.width = 840;
    canvas.height = 840;
    canvas.setAttribute('aria-label', 'Battlefield preview');
    const loading = createDiv('map-preview-loading hidden', 'map-loading');
    const spinner = createDiv('loading-spinner');
    spinner.setAttribute('aria-hidden', 'true');
    const label = document.createElement('span');
    label.setAttribute('role', 'status');
    loading.append(spinner, label);
    preview.append(canvas, loading);
    return preview;
  }

  function playerDeckSelect() {
    const select = createEl('select', {
      id: 'your-deck-select', className: 'deck-select', attrs: { 'aria-label': 'Your deck', 'aria-describedby': 'deck-preview' },
    });
    function group(label: string, decks: DeckData[]) {
      select.append(createEl('optgroup', { attrs: { label } }, decks.map(deck => new Option(deck.name, deck.id))));
    }
    select.append(new Option('-- Select a deck --', ''), new Option('Quick Start', FRIEND_TEST_DEFAULT_DECK_ID));
    group('SDF Starter Decks', STARTER_DECKS.filter(deck => deck.id.includes('sdf')));
    group('Vanguard Starter Decks', STARTER_DECKS.filter(deck => deck.id.includes('vanguard')));
    const saved = loadFriendTestSavedDecks();
    if (saved.length) group('My Decks', saved);
    select.value = selectedDeck?.id ?? '';
    select.onchange = () => {
      const id = select.value;
      selectedDeck = id === FRIEND_TEST_DEFAULT_DECK_ID ? createQuickStartDeck() : resolveFriendTestDeck(id);
      if (selectedDeck) setCachedFriendTestDeckId(selectedDeck.id);
      renderDeckPreview();
      updateStartButton();
    };
    return select;
  }

  function buildSlotRow(slot: PlayerSlot, index: number, teamNum: 1 | 2) {
    const slotClass = slot.type.toLowerCase();
    const seat = `Team ${teamNum} slot ${index + 1}`;
    const dataset = { team: String(teamNum), slot: String(index) };
    const controls = div('slot-controls');

    function seatButton(action: 'open' | 'cpu' | 'close', type: SlotType, text: string) {
      const active = slot.type === type;
      const button = createEl('button', {
        className: active ? 'slot-btn active' : 'slot-btn', text,
        dataset: { ...dataset, action },
        attrs: { type: 'button', 'aria-label': seat + ' ' + action, 'aria-pressed': String(active) },
      });
      button.onclick = () => {
        slot.type = type;
        renderTeamSlots();
      };
      controls.append(button);
    }

    if (slot.type === 'YOU') {
      controls.append(playerDeckSelect());
    } else {
      seatButton('open', 'OPEN', 'OPEN');
      seatButton('cpu', 'CPU', 'CPU');
      if (slot.type === 'CPU') {
        const difficulty = createEl('select', {
          className: 'difficulty-select', dataset, attrs: { 'aria-label': seat + ' CPU difficulty' },
        }, ['Easy', 'Medium', 'Hard'].map(level => new Option(level, level)));
        difficulty.value = slot.difficulty;
        difficulty.onchange = () => { slot.difficulty = difficulty.value as CPUDifficulty; };

        const deck = createEl('select', {
          className: 'deck-select', dataset, attrs: { 'aria-label': seat + ' CPU deck' },
        }, [
          new Option('Random Deck', ''),
          ...STARTER_DECKS.map(entry => new Option(entry.name.replace(/ Starter$/, ''), entry.id)),
        ]);
        deck.value = slot.deckId ?? '';
        deck.onchange = () => {
          if (deck.value) slot.deckId = deck.value;
          else delete slot.deckId;
        };
        controls.append(difficulty, deck);
      }
      if (slot.type !== 'CLOSED') seatButton('close', 'CLOSED', '×');
    }

    const label = slot.type === 'YOU' ? getPlayerDisplayName(guestId) : slot.type === 'OPEN' ? 'OPEN SLOT' : slot.type;
    return div('slot-row ' + slotClass,
      createSpan('slot-number', String(index + 1).padStart(2, '0')),
      createSpan('slot-type ' + slotClass, label), controls);
  }

  function buildDeckPreviewContent(): DocumentFragment {
    const fragment = document.createDocumentFragment();
    if (!selectedDeck) {
      const placeholder = document.createElement('p');
      placeholder.className = 'placeholder';
      placeholder.textContent = 'Select a deck to see details';
      fragment.append(placeholder);
      return fragment;
    }

    const deckInfo = createDiv('deck-info');
    const division = getDivisionById(selectedDeck.divisionId);
    const identity = createDiv('deck-identity');
    if (division) {
      const portrait = createDiv('deck-portrait');
      portrait.dataset.faction = division.factionId;
      portrait.setAttribute('aria-hidden', 'true');
      deckInfo.append(portrait);
      identity.append(createSpan('division-name', division.name));
    }
    const crest = selectedDeck.emblem?.split(' ')[0];
    identity.append(createSpan('deck-name', crest ? crest + ' ' + selectedDeck.name : selectedDeck.name));
    if (selectedDeck.description) identity.append(createEl('p', { text: selectedDeck.description }));
    const { squads, personnel, armed } = infantryStrength(selectedDeck.units);
    if (squads) {
      const infantry = createSpan('deck-motto', `${squads} squads · ${personnel} infantry · ${armed} armed carriers`);
      infantry.title = infantry.textContent + ' · ' + dismountHint;
      identity.append(infantry);
    }
    deckInfo.append(identity);
    const totalUnits = selectedDeck.units.reduce((sum, unit) => sum + (unit.quantity || 1), 0);
    const rows: Array<[string, string]> = [
      ['Units', String(totalUnits)],
      ['Activation Points', `${selectedDeck.activationPoints}/50`],
    ];

    for (const [labelText, valueText] of rows) {
      const row = document.createElement('div');
      row.append(
        createSpan('label', labelText),
        document.createTextNode(' '),
        createSpan('value', valueText),
      );
      deckInfo.append(row);
    }

    fragment.append(deckInfo);
    return fragment;
  }

  function setStartButtonState(button: HTMLButtonElement, isLoading: boolean): void {
    button.classList.toggle('loading', isLoading);
    button.disabled = !selectedDeck || isGeneratingMap || !generatedMap || !preparedTextureTier;

    if (isLoading) {
      const spinner = createDiv('button-spinner');
      button.replaceChildren(spinner, 'GENERATING MAP...');
    } else if (!preparedTextureTier) {
      const headline = textureWarmupState ? describeTextureWarmupState(textureWarmupState).headline : 'PREPARING TEXTURES';
      button.replaceChildren(headline);
    } else {
      button.replaceChildren('START BATTLE');
    }
  }

  function setHostButtonConnecting(button: HTMLButtonElement, connecting: boolean): void {
    button.disabled = connecting;
    if (connecting) {
      const spinner = createDiv('button-spinner');
      button.replaceChildren(spinner, 'CONNECTING...');
    } else {
      button.replaceChildren('HOST ONLINE');
    }
  }

  function buildSkirmishSetupShell(seedValue: number): DocumentFragment {
    const fragment = document.createDocumentFragment();
    const container = createDiv('skirmish-container');
    fragment.append(container);

    const header = createDiv('skirmish-header');
    const backButton = createButton('back-btn', 'skirmish-back-btn', '\u2190 Back');
    const title = document.createElement('h2');
    title.textContent = 'SKIRMISH SETUP';

    const strength = createSpan('team-strength');
    strength.setAttribute('aria-live', 'polite');
    strength.title = 'Team sizes including open seats';
    header.append(backButton, title, strength);

    const teamsRow = createDiv('teams-row');
    const team1Slots = createDiv('team-slots', 'team1-slots');
    const team2Slots = createDiv('team-slots', 'team2-slots');
    teamsRow.append(
      buildSetupSection('Defenders', team1Slots, 'team-section defenders'),
      buildSetupSection('Attackers', team2Slots, 'team-section attackers'),
    );

    const deckPreview = createDiv('deck-preview', 'deck-preview');
    deckPreview.append(buildDeckPreviewContent());

    const settings = createDiv('map-settings');
    settings.append(
      buildSettingRow('Map size', buildSizeButtons()),
      buildSettingRow('Map seed', buildSeedInputRow(seedValue)),
      buildSettingRow('Biome', buildBiomeSelect()),
      buildUrbanCityRow(),
    );

    const preview = buildSetupSection('Map Preview', buildMapPreviewShell(), 'map-preview-section');
    const summary = createDiv('map-summary', 'map-summary');
    summary.setAttribute('aria-live', 'polite');
    const key = createDiv('map-key');
    key.append(createSpan('defenders', 'Defenders'), createSpan('objective', 'VP'), createSpan('attackers', 'Attackers'));
    preview.append(key, summary);
    const content = createDiv('skirmish-content');
    content.append(teamsRow, deckPreview, buildSetupSection('Battlefield', settings, 'settings-section'), preview);

    const footer = createDiv('skirmish-footer');
    const hostButton = createButton('host-online-btn', 'skirmish-host-online-btn', 'HOST ONLINE');
    const startButton = createButton('start-btn', 'skirmish-start-btn', 'START BATTLE');
    startButton.disabled = true;
    footer.append(buildTextureWarmupStatus(), hostButton, startButton);
    container.append(header, content, footer);
    return fragment;
  }

  function renderTeamSlots(): void {
    const team1Container = element.querySelector('#team1-slots')!;
    const team2Container = element.querySelector('#team2-slots')!;

    team1Container.replaceChildren(...team1.map((slot, i) => buildSlotRow(slot, i, 1)));
    team2Container.replaceChildren(...team2.map((slot, i) => buildSlotRow(slot, i, 2)));
    const seats = (team: PlayerSlot[]) => team.filter(slot => slot.type !== 'CLOSED').length;
    element.querySelector('.team-strength')!.textContent = `${seats(team1)} vs ${seats(team2)}`;
  }

  function renderDeckPreview(): void {
    const preview = element.querySelector('#deck-preview')!;
    preview.replaceChildren(buildDeckPreviewContent());
  }

  function renderMapPreview(): void {
    const plains = element.querySelector<HTMLOptionElement>('#biome-select option[value="plains"]')!;
    plains.text = mapSize === 'large' ? 'River countryside' : 'Plains';
    const urban = selectedBiome === 'cities';
    element.querySelector<HTMLElement>('#urban-city-row')!.hidden = !urban;
    element.querySelector<HTMLSelectElement>('#urban-city-select')!.disabled = !urban;
    const city = urban && selectedUrbanCity ? getUrbanCityProfile(selectedUrbanCity) : undefined;

    const canvas = element.querySelector('#preview-canvas') as HTMLCanvasElement;
    if (!canvas) {
      console.error('Preview canvas not found');
      return;
    }
    const ctx = canvas.getContext('2d');
    if (!ctx) {
      console.error('Could not get 2D context for preview canvas');
      return;
    }

    const loadingOverlay = element.querySelector<HTMLElement>('#map-loading')!;
    const loadingSpinner = loadingOverlay.querySelector<HTMLElement>('.loading-spinner')!;
    const loadingStatus = loadingOverlay.querySelector('span')!;
    const summary = element.querySelector<HTMLElement>('#map-summary')!;
    summary.replaceChildren();
    loadingSpinner.hidden = false;
    loadingStatus.textContent = 'Generating...';
    loadingOverlay.classList.remove('hidden');
    ctx.clearRect(0, 0, canvas.width, canvas.height);

    generatedMap = null;
    isGeneratingMap = true;
    updateStartButton();

    previewController?.abort();
    previewController = new AbortController();
    const { signal } = previewController;
    generateMapAsync(mapSeed, mapSize, selectedBiome, city?.id, signal).then((map) => {
      if (signal.aborted) return;

      try {
        generatedMap = map;
        const rules = getMatchRules(mapSize, {}, map.captureZones);
        element.querySelector<HTMLElement>('.map-key .objective')!.textContent = `VP / ${rules.tickSeconds} s`;

        const biomeConfig = BIOME_CONFIGS[map.biome];
        drawSkirmishMap(ctx, map);

        // Keep labels outside the canvas so the southern deployment area stays visible.
        const name = city?.name ?? (urban ? 'Melbourne' : map.countryside ? 'River countryside' : biomeConfig.name);
        const count = map.captureZones.length;
        const zones = count === 1 ? '1 zone' : `${count} zones`;
        const duration = `${rules.durationSeconds / 60} min`;
        const winCondition = rules.victoryPoints === null
          ? `Highest score after ${duration} wins.`
          : `${rules.victoryPoints.toLocaleString('en-US')} points to win or lead after ${duration}.`;
        summary.append(
          createSpan('map-name', name),
          createSpan('zone-count', zones),
          createSpan('win-condition', winCondition),
          createSpan('match-timing', `${rules.captureSeconds} s capture · ${rules.overtimeSeconds} s possible overtime`),
        );
        const objectives = map.captureZones.map(zone => `${zone.name} (${zone.pointsPerTick} VP)`).join(', ');
        canvas.setAttribute('aria-label', `${name} battlefield, ${zones}. Victory points every ${rules.tickSeconds} seconds. ${objectives}`);
      } catch (error) {
        console.error('Map preview rendering failed:', error);
        ctx.fillStyle = '#572318';
        ctx.fillRect(0, 0, canvas.width, canvas.height);
        ctx.fillStyle = '#fff';
        ctx.font = '24px monospace';
        ctx.fillText('Preview Error', canvas.width / 3, canvas.height / 2);
      } finally {
        loadingOverlay.classList.add('hidden');
        loadingStatus.textContent = '';
        isGeneratingMap = false;
        updateStartButton();
      }
    }).catch((error) => {
      if (signal.aborted) return;

      console.error('Map generation worker failed:', error);
      loadingSpinner.hidden = true;
      loadingStatus.textContent = 'Map generation failed. Select a map size to retry.';
      isGeneratingMap = false;
      updateStartButton();
    });
  }

  function updateStartButton(): void {
    const btn = element.querySelector('#skirmish-start-btn') as HTMLButtonElement;
    setStartButtonState(btn, isGeneratingMap);
  }

  function updateTextureWarmupStatus(): void {
    const status = element.querySelector('#texture-warmup-status') as HTMLDivElement | null;
    if (!status) {
      return;
    }

    const viewModel = textureWarmupState && describeTextureWarmupState(textureWarmupState);
    status.dataset['state'] = textureWarmupState?.status ?? 'warming';
    status.replaceChildren();

    const headline = document.createElement('div');
    headline.className = `texture-warmup-headline ${viewModel?.stateClass ?? 'warming'}`;
    headline.textContent = viewModel?.headline ?? 'PREPARING TEXTURES';

    const detail = document.createElement('div');
    detail.className = 'texture-warmup-detail';
    detail.textContent = textureNotice ?? viewModel?.detail ?? '';
    detail.hidden = !textureNotice && textureWarmupState?.status === 'ready';

    status.append(headline, detail);
  }

  async function refreshTextureWarmup(): Promise<void> {
    const request = ++textureWarmupRequest;
    preparedTextureTier = undefined;
    textureWarmupState = undefined;
    textureNotice = undefined;
    updateTextureWarmupStatus();
    updateStartButton();

    const tier = await getPreferredTextureTier();
    if (request !== textureWarmupRequest) return;

    const result = await prepareMatchTextures(tier, textureWarmupService, (state) => {
      if (request !== textureWarmupRequest) return;
      textureWarmupState = state;
      updateTextureWarmupStatus();
      updateStartButton();
    });
    if (request !== textureWarmupRequest) return;

    textureWarmupState = result.state;
    preparedTextureTier = result.state.tier;
    textureNotice = result.notice;
    updateTextureWarmupStatus();
    updateStartButton();
  }

  function matchConfig(): SkirmishConfig {
    return {
      deck: selectedDeck, mapSize, mapSeed, team1, team2,
      ...(selectedBiome && { biome: selectedBiome }),
      ...(selectedBiome === 'cities' && selectedUrbanCity && { urbanCity: selectedUrbanCity }),
    };
  }

  function escHandler(event: KeyboardEvent) {
    if (event.key === 'Escape') callbacks.onBack();
  }

  const onEnter = () => {
    selectedDeck = resolveFriendTestDeck(getCachedFriendTestDeckId()) ?? createQuickStartDeck();
    setCachedFriendTestDeckId(selectedDeck.id);
    renderTeamSlots();
    renderDeckPreview();
    renderMapPreview();
    void refreshTextureWarmup();

    document.addEventListener('keydown', escHandler);

    element.querySelector<HTMLButtonElement>('#skirmish-back-btn')!.onclick = callbacks.onBack;
    const sizes = element.querySelectorAll<HTMLButtonElement>('.size-btn');
    sizes.forEach(button => {
      button.onclick = () => {
        mapSize = button.dataset['size'] as MapSize;
        sizes.forEach(option => {
          option.classList.toggle('active', option === button);
          option.setAttribute('aria-pressed', String(option === button));
        });
        renderMapPreview();
      };
    });

    const seed = element.querySelector<HTMLInputElement>('#map-seed')!;
    seed.onchange = () => {
      mapSeed = parseInt(seed.value) || 0;
      renderMapPreview();
    };
    element.querySelector<HTMLButtonElement>('#random-seed-btn')!.onclick = () => {
      mapSeed = Math.floor(rng.next() * 999999);
      seed.value = mapSeed.toString();
      renderMapPreview();
    };

    const biomeSelect = element.querySelector<HTMLSelectElement>('#biome-select')!;
    biomeSelect.onchange = () => {
      const value = biomeSelect.value;
      selectedBiome = value ? (value as BiomeType) : undefined;
      renderMapPreview();
    };
    const citySelect = element.querySelector<HTMLSelectElement>('#urban-city-select')!;
    citySelect.onchange = () => {
      selectedUrbanCity = getUrbanCityProfile(citySelect.value)?.id;
      renderMapPreview();
    };

    const startBtn = element.querySelector<HTMLButtonElement>('#skirmish-start-btn');
    if (startBtn) startBtn.onclick = () => {
      const textureTier = preparedTextureTier;
      if (selectedDeck && !isGeneratingMap && generatedMap && textureTier) {
        const config = { ...matchConfig(), existingMap: generatedMap, textureTier };
        // Show global loading screen for immediate feedback
        const loadingScreen = document.getElementById('loading-screen');
        const loadingText = document.getElementById('loading-text');

        if (loadingScreen && loadingText) {
          loadingScreen.classList.remove('hidden');
          loadingText.textContent = 'Preparing Battlefield...';

          // Small delay to allow loading screen to render before hanging the UI with scene construction
          requestAnimationFrame(() => requestAnimationFrame(() => callbacks.onStartBattle(config)));
        } else {
          // Fallback if loading screen not found
          callbacks.onStartBattle(config);
        }
      }
    };

    const hostBtn = element.querySelector<HTMLButtonElement>('#skirmish-host-online-btn');
    if (hostBtn) {
      hostBtn.onclick = async () => {
        setHostButtonConnecting(hostBtn, true);
        try {
          await callbacks.onHostOnline(matchConfig());
        } finally {
          setHostButtonConnecting(hostBtn, false);
        }
      };
    }
  };

  const onExit = () => {
    previewController?.abort();
    generatedMap = null;
    textureWarmupRequest++;
    document.removeEventListener('keydown', escHandler);
  };

  return {
    type: ScreenType.SkirmishSetup,
    element,
    onEnter,
    onExit,
  };
}
