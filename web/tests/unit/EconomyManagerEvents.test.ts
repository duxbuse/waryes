import { describe, expect, it, vi, beforeEach } from 'vitest';
import type { Game } from '../../src/core/Game';
import { EconomyManager } from '../../src/game/managers/EconomyManager';
import { TypedEventBus } from '../../src/game/events/TypedEventBus';
import type { EconomyEventMap } from '../../src/game/events/EconomyEvents';

const createGame = (): Game =>
  ({
    getLocalPlayerId: vi.fn().mockReturnValue('player-1'),
    audioManager: {
      playSound: vi.fn(),
    },
    mapRenderer: {
      updateZoneFill: vi.fn(),
      getZoneFillState: vi.fn().mockReturnValue(undefined),
      updateCaptureZone: vi.fn(),
      updateAuthoritativeCaptureZone: vi.fn(),
    },
    fogOfWarRenderer: {
      updateCaptureZoneOwner: vi.fn(),
      setCaptureZones: vi.fn(),
    },
    unitManager: {
      getAllUnits: vi.fn().mockReturnValue([]),
    },
    economyEvents: new TypedEventBus<EconomyEventMap>(),
  }) as unknown as Game;

type SimSpies = {
  update: ReturnType<typeof vi.spyOn>;
  getTickProgress: ReturnType<typeof vi.spyOn>;
  wasTickProcessed: ReturnType<typeof vi.spyOn>;
  getVictoryWinner: ReturnType<typeof vi.spyOn>;
  getZoneUnitEntries: ReturnType<typeof vi.spyOn>;
  getCaptureEvents: ReturnType<typeof vi.spyOn>;
  getZonePresences: ReturnType<typeof vi.spyOn>;
  applyAuthoritativeState: ReturnType<typeof vi.spyOn>;
};

const primeSim = (
  manager: EconomyManager,
  captureZones: Array<{
  id: string;
  name: string;
  owner: 'neutral' | 'player' | 'enemy';
  captureProgress: number;
  pointsPerTick: number;
  x: number;
  z: number;
  width: number;
  height: number;
}>) => {
  return {
    update: vi.spyOn(manager.sim, 'update').mockImplementation(() => undefined),
    getTickProgress: vi.spyOn(manager.sim, 'getTickProgress').mockReturnValue(0),
    wasTickProcessed: vi.spyOn(manager.sim, 'wasTickProcessed').mockReturnValue(false),
    getVictoryWinner: vi.spyOn(manager.sim, 'getVictoryWinner').mockReturnValue(null),
    getZoneUnitEntries: vi.spyOn(manager.sim, 'getZoneUnitEntries').mockReturnValue([]),
    getCaptureEvents: vi.spyOn(manager.sim, 'getCaptureEvents').mockReturnValue([]),
    getZonePresences: vi.spyOn(manager.sim, 'getZonePresences').mockReturnValue([]),
    applyAuthoritativeState: vi.spyOn(manager.sim, 'applyAuthoritativeState'),
  };
};

let game: Game;
let manager: EconomyManager;
let simSpies: SimSpies;

beforeEach(() => {
  vi.clearAllMocks();
  document.body.innerHTML = `
    <div id="credits-value"></div>
    <div id="income-value"></div>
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
  simSpies = primeSim(manager, [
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

describe('EconomyManager event fan-out characterization', () => {
  it('emits a typed zoneCaptured event when a zone is captured', () => {
    const listener = vi.fn();

    game.economyEvents.on('zoneCaptured', listener);

    simSpies.getCaptureEvents.mockReturnValue([
      { zoneId: 'zone-1', capturedBy: 'player' },
    ]);

    manager.update(0.016);

    expect(listener).toHaveBeenCalledWith({
      zoneId: 'zone-1',
      capturedBy: 'player',
    });
  });

  it('routes a captured zone through audio and fog-of-war updates via the event bus', () => {
    game.economyEvents.on('zoneCaptured', ({ zoneId, capturedBy }) => {
      const zoneIndex = manager.getCaptureZones().findIndex(zone => zone.id === zoneId);
      if (zoneIndex < 0) return;

      game.audioManager.playSound('zone_capture');
      game.fogOfWarRenderer.updateCaptureZoneOwner(zoneIndex, capturedBy === 'player');
    });

    simSpies.getCaptureEvents.mockReturnValue([
      { zoneId: 'zone-1', capturedBy: 'player' },
    ]);

    manager.update(0.016);

    expect(game.audioManager.playSound).toHaveBeenCalledWith('zone_capture');
    expect(game.fogOfWarRenderer.updateCaptureZoneOwner).toHaveBeenCalledWith(0, true);
  });

  it('routes a newly contested zone through audio and map visuals on the game host', () => {
    simSpies.getZonePresences.mockReturnValue([
      {
        zoneId: 'zone-1',
        playerCount: 1,
        enemyCount: 1,
        isContested: true,
        becameContested: true,
      },
    ]);

    manager.update(0.016);

    expect(game.audioManager.playSound).toHaveBeenCalledWith('zone_contested');
    expect(game.mapRenderer.updateCaptureZone).toHaveBeenCalledWith(
      'zone-1',
      'neutral',
      0.35,
      true,
    );
  });

  it('applies authoritative score and capture-zone state from the server to the visible UI', () => {
    game.economyEvents.on('zoneCaptured', ({ zoneId, capturedBy }) => {
      const zoneIndex = manager.getCaptureZones().findIndex(zone => zone.id === zoneId);
      if (zoneIndex < 0) return;

      game.audioManager.playSound('zone_capture');
      game.fogOfWarRenderer.updateCaptureZoneOwner(zoneIndex, capturedBy === 'player');
    });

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

    expect(simSpies.applyAuthoritativeState).toHaveBeenCalledWith({
      score: { player: 9, enemy: 3 },
      captureZones: [
        expect.objectContaining({
          id: 'zone-1',
          owner: 'player',
          captureProgress: 100,
        }),
      ],
    });
    expect(game.audioManager.playSound).toHaveBeenCalledWith('zone_capture');
    expect(game.fogOfWarRenderer.updateCaptureZoneOwner).toHaveBeenCalledWith(0, true);
    expect(game.mapRenderer.updateAuthoritativeCaptureZone).toHaveBeenCalledWith('zone-1', 'player', 1, false);
    expect(document.getElementById('score-blue')?.textContent).toBe('9');
    expect(document.getElementById('score-red')?.textContent).toBe('3');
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
    expect(document.getElementById('bar-income-value')?.textContent).toBe('+12/tick');
    expect(document.getElementById('bar-credits-value')?.textContent).toBe('275');
    expect(game.fogOfWarRenderer.updateCaptureZoneOwner).toHaveBeenCalledWith(0, true);
  });
});
