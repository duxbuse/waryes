import { SimEconomyManager } from '@shared/simulation/SimEconomyManager';
import { describe, expect, it, vi, beforeEach } from 'vitest';
import type { Game } from '../../src/core/Game';
import { EconomyManager } from '../../src/game/managers/EconomyManager';

const createGame = (): Game =>
  ({
    getLocalPlayerId: vi.fn().mockReturnValue('player-1'),
    audioManager: {
      playSound: vi.fn(),
    },
    mapRenderer: {
      updateAuthoritativeCaptureZone: vi.fn(),
    },
    fogOfWarRenderer: {
      updateCaptureZoneOwner: vi.fn(),
    },
  }) as unknown as Game;

let game: Game;
let manager: EconomyManager;
beforeEach(() => {
  vi.clearAllMocks();
  document.body.innerHTML = `
    <div id="score-blue"></div>
    <div id="score-red"></div>
    <div id="bar-credits-value"></div>
    <div id="bar-income-value"></div>
    <div id="battle-info-panel"></div>
  `;
  game = createGame();
  manager = new EconomyManager(game);
  manager.initialize([
    {
      id: 'zone-1',
      name: 'Harbor',
      owner: 'neutral',
      captureProgress: 35,
      pointsPerTick: 2,
      x: 0,
      z: 0,
      width: 20,
      height: 20,
    },
  ]);
});

describe('Economy snapshots', () => {
  it('offers every minute of reinforcements before the 100 km deadline', () => {
    Object.assign(game, { currentMap: { size: 'xl' } });
    manager.initialize([]);
    expect(manager.wavesRemaining).toBe(99);
  });

  it('applies authoritative score and capture-zone state from the server to the visible UI', () => {
    manager.applyAuthoritativeState({
      score: { player: 9, enemy: 3 },
      captureZones: [
        {
          id: 'zone-1',
          name: 'Harbor',
          owner: 'player',
          captureProgress: 100,
          pointsPerTick: 2,
          x: 0,
          z: 0,
          width: 20,
          height: 20,
          isContested: false,
        },
      ],
    });

    expect(game.audioManager.playSound).toHaveBeenCalledWith('zone_capture');
    expect(game.fogOfWarRenderer.updateCaptureZoneOwner).toHaveBeenCalledWith(0, true);
    expect(game.mapRenderer.updateAuthoritativeCaptureZone).toHaveBeenCalledWith('zone-1', 'player', 1, false);
    expect(document.getElementById('score-blue')?.textContent).toBe('9');
    expect(document.getElementById('score-red')?.textContent).toBe('3');
  });

  it('shows the independent relay, countdown and result without changing zone ownership', () => {
    const state = { score: {player:80,enemy:50}, captureZones: [] };
    const relay = { x:10,z:1,width:20,height:20,phase:'warning' as const,seconds:20,held:0,contested:false,recovered:0 };
    manager.applyAuthoritativeState({ ...state,relay });
    expect(document.getElementById('relay-call')?.textContent).toContain('20s');
    manager.applyAuthoritativeState({ ...state,relay:{...relay,phase:'resolved',side:'enemy',recovered:30} });
    expect(document.getElementById('relay-call')?.textContent).toContain('Red recovered 30');
    manager.applyAuthoritativeState(state);
    expect(document.getElementById('relay-call')?.hidden).toBe(true);
    expect(manager.getCaptureZones()).toHaveLength(1);
  });

  it('keeps Team 2 capture red and shows the receiving player’s income and credits', () => {
    manager.applyAuthoritativeState({
      score: { player: 2, enemy: 7 },
      captureZones: [{ id: 'zone-1', owner: 'enemy', captureProgress: 100, isContested: false }],
    }, 'enemy', 275);

    expect(manager.getCaptureZones()[0]).toMatchObject({ owner: 'enemy', captureProgress: 100 });
    expect(game.mapRenderer.updateAuthoritativeCaptureZone).toHaveBeenCalledWith('zone-1', 'enemy', 1, false);
    expect(document.getElementById('score-blue')?.textContent).toBe('2');
    expect(document.getElementById('score-red')?.textContent).toBe('7');
    expect(document.getElementById('bar-income-value')?.textContent).toBe('+200 in 60s');
    expect(document.getElementById('bar-credits-value')?.textContent).toBe('275');
    expect(game.fogOfWarRenderer.updateCaptureZoneOwner).toHaveBeenCalledWith(0, true);
  });
});

it('captures on the simulation clock independently of the renderer', () => {
  const economy = new SimEconomyManager();
  const zone = { id: 'a', name: 'A', owner: 'neutral', captureProgress: 0, pointsPerTick: 2,
    x: 0, z: 0, width: 30, height: 30 } as const;
  economy.initialize([zone], (_, team) => team === 'player' ? 1 : 0);
  economy.update(1);
  expect(zone.captureProgress).toBeCloseTo(100 / 3);
  economy.update(2);
  expect(zone.owner).toBe('player');
});
