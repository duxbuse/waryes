import { describe, expect, it, vi, beforeEach } from 'vitest';
import type { Game } from '../../src/core/Game';
import { EconomyManager } from '../../src/game/managers/EconomyManager';
import { TypedEventBus } from '../../src/game/events/TypedEventBus';
import type { EconomyEventMap } from '../../src/game/events/EconomyEvents';

const { simMock, simCtor } = vi.hoisted(() => {
  const simMock = {
    initialize: vi.fn(),
    registerPlayer: vi.fn(),
    update: vi.fn(),
    getTickProgress: vi.fn(),
    wasTickProcessed: vi.fn(),
    getVictoryWinner: vi.fn(),
    getCaptureZones: vi.fn(),
    getZoneUnitEntries: vi.fn(),
    getCaptureEvents: vi.fn(),
    getZonePresences: vi.fn(),
    applyZoneCapture: vi.fn(),
    setZoneCaptureProgress: vi.fn(),
    getCredits: vi.fn(),
    getScore: vi.fn(),
  };

  const simCtor = vi.fn(() => simMock);

  return { simMock, simCtor };
});

vi.mock('@shared/simulation/SimEconomyManager', () => ({
  SimEconomyManager: simCtor,
}));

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

const primeSim = (captureZones: Array<{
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
  simMock.getTickProgress.mockReturnValue(0);
  simMock.wasTickProcessed.mockReturnValue(false);
  simMock.getVictoryWinner.mockReturnValue(null);
  simMock.getCaptureZones.mockReturnValue(captureZones);
  simMock.getZoneUnitEntries.mockReturnValue([]);
  simMock.getCaptureEvents.mockReturnValue([]);
  simMock.getZonePresences.mockReturnValue([]);
  simMock.getCredits.mockReturnValue(100);
  simMock.getScore.mockReturnValue({ player: 0, enemy: 0 });
};

beforeEach(() => {
  vi.clearAllMocks();
  primeSim([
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
    const game = createGame();
    const manager = new EconomyManager(game);
    const listener = vi.fn();

    game.economyEvents.on('zoneCaptured', listener);

    simMock.getCaptureEvents.mockReturnValue([
      { zoneId: 'zone-1', capturedBy: 'player' },
    ]);

    manager.update(0.016);

    expect(listener).toHaveBeenCalledWith({
      zoneId: 'zone-1',
      capturedBy: 'player',
    });
  });

  it('routes a captured zone through audio and fog-of-war updates via the event bus', () => {
    const game = createGame();
    const manager = new EconomyManager(game);

    game.economyEvents.on('zoneCaptured', ({ zoneId, capturedBy }) => {
      const zoneIndex = manager.getCaptureZones().findIndex(zone => zone.id === zoneId);
      if (zoneIndex < 0) return;

      game.audioManager.playSound('zone_capture');
      game.fogOfWarRenderer.updateCaptureZoneOwner(zoneIndex, capturedBy === 'player');
    });

    simMock.getCaptureEvents.mockReturnValue([
      { zoneId: 'zone-1', capturedBy: 'player' },
    ]);

    manager.update(0.016);

    expect(game.audioManager.playSound).toHaveBeenCalledWith('zone_capture');
    expect(game.fogOfWarRenderer.updateCaptureZoneOwner).toHaveBeenCalledWith(0, true);
  });

  it('routes a newly contested zone through audio and map visuals on the game host', () => {
    const game = createGame();
    const manager = new EconomyManager(game);

    simMock.getZonePresences.mockReturnValue([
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
});
