import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { beforeEach, describe, expect, it, vi } from 'vitest';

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

  it('renders the skirmish setup shell and visible control states through DOM nodes', async () => {
    const onBack = vi.fn();
    const onStartBattle = vi.fn();
    const onHostOnline = vi.fn().mockResolvedValue('ABCD-1234');
    const onCancelHosting = vi.fn();

    const screen = createSkirmishSetupScreen({
      onBack,
      onStartBattle,
      onHostOnline,
      onCancelHosting,
    });

    screen.onEnter?.();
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

  it('does not use raw HTML assignment in the skirmish setup screen', () => {
    const sourcePath = resolve(TEST_DIR, SOURCE_FILE);
    const source = readFileSync(sourcePath, 'utf8');

    expect(source).not.toMatch(/\b(?:innerHTML|outerHTML|insertAdjacentHTML)\b/);
  });
});
