import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import * as THREE from 'three';
import { Game, GamePhase } from '../../src/core/Game';
import { Unit, type UnitConfig } from '../../src/game/units/Unit';
import { gameRNG, getGameRNGState, setGameSeed } from '../../src/game/utils/DeterministicRNG';
import { STARTER_DECKS } from '@shared/data/starterDecks';
import type { GameMap, TerrainCell, UnitData } from '@shared/data/types';
import type { SimUnit } from '@shared/simulation/SimUnit';

const createTerrainCell = (elevation: number): TerrainCell => ({
  type: 'field',
  elevation,
  cover: 'none',
});

const createMap = (id: string): GameMap =>
  ({
    id,
    seed: 1,
    size: 'small',
    biome: 'plains',
    width: 8,
    height: 8,
    cellSize: 4,
    terrain: [[createTerrainCell(0)]],
    roads: [],
    intersections: [],
    buildings: [],
    settlements: [],
    captureZones: [],
    deploymentZones: [],
    entryPoints: [],
    resupplyPoints: [],
    waterBodies: [],
    bridges: [],
    terrainFeatures: [],
    baseElevation: 0,
    maxElevation: 0,
  }) as GameMap;

const createUnitData = (id: string, category: UnitData['category'] = 'INF'): UnitData =>
  ({
    id,
    name: id,
    cost: 100,
    category,
    tags: [],
    health: 100,
    speed: {
      road: 6,
      offRoad: 4,
      rotation: 3,
    },
    armor: {
      front: 1,
      side: 1,
      rear: 1,
      top: 0,
    },
    optics: 'Normal',
    stealth: 'None',
    isCommander: false,
    commanderAuraRadius: 0,
    transportCapacity: 0,
    canBeTransported: false,
    transportSize: 1,
    weapons: [],
    veterancyBonus: 0,
  }) as UnitData;

const createUnitConfig = (id: string, overrides: Partial<UnitConfig> = {}): UnitConfig => ({
  id,
  name: id,
  unitType: 'test_infantry',
  team: 'player',
  ownerId: 'player',
  position: new THREE.Vector3(0, 0, 0),
  maxHealth: 100,
  speed: 5,
  rotationSpeed: 3,
  unitData: createUnitData(id),
  ...overrides,
});

describe('Game simulation boundary characterization', () => {
  let rngStateBeforeTest: number;

  beforeEach(() => {
    rngStateBeforeTest = getGameRNGState();
    setGameSeed(12345);
  });

  afterEach(() => {
    gameRNG.setState(rngStateBeforeTest);
  });

  it('exposes a live shared simulation context from the host', () => {
    const initialMap = createMap('initial');
    const replacementMap = createMap('replacement');

    const game = Object.create(Game.prototype) as Game;
    const getElevationAt = vi.fn(() => 42);
    const getTerrainAt = vi.fn(() => createTerrainCell(42));

    game.currentMap = initialMap;
    (game as unknown as { _phase: GamePhase })._phase = GamePhase.Setup;
    game.getElevationAt = getElevationAt;
    game.getTerrainAt = getTerrainAt;
    game.unitManager = {
      getAllSimUnits: vi.fn(),
      getUnitsInRadiusSim: vi.fn(),
      destroyUnit: vi.fn(),
      findUnitBySim: vi.fn(),
      destroyUnitBySim: vi.fn(),
    } as unknown as Game['unitManager'];

    const context = game.getSimContext();

    expect(game.getSimContext()).toBe(context);
    expect(context.rng).toBe(gameRNG);
    expect(context.currentMap).toBe(initialMap);
    expect(context.phase).toBe(GamePhase.Setup);
    expect(context.getElevationAt(3, 4)).toBe(42);
    expect(getElevationAt).toHaveBeenCalledWith(3, 4);
    expect(context.getTerrainAt(5, 6)).toEqual(createTerrainCell(42));
    expect(getTerrainAt).toHaveBeenCalledWith(5, 6);

    game.currentMap = replacementMap;
    context.phase = GamePhase.Battle;

    expect(context.currentMap).toBe(replacementMap);
    expect(game.phase).toBe(GamePhase.Battle);
  });

  it('routes unit ownership queries and destruction through the wrapped simulation units', () => {
    const game = Object.create(Game.prototype) as Game;
    (game as unknown as { _phase: GamePhase })._phase = GamePhase.Setup;
    game.currentMap = createMap('ownership');

    let playerUnit!: Unit;
    let enemyUnit!: Unit;

    const unitManager = {
      getAllSimUnits: vi.fn((team?: 'player' | 'enemy') => {
        if (!playerUnit || !enemyUnit) {
          return [];
        }

        if (team === 'player') {
          return [playerUnit.sim];
        }

        if (team === 'enemy') {
          return [enemyUnit.sim];
        }

        return [playerUnit.sim, enemyUnit.sim];
      }),
      getUnitsInRadiusSim: vi.fn((_position: THREE.Vector3, _radius: number, team?: 'player' | 'enemy') => {
        if (!playerUnit || !enemyUnit) {
          return [];
        }

        if (team === 'player') {
          return [playerUnit.sim];
        }

        if (team === 'enemy') {
          return [enemyUnit.sim];
        }

        return [playerUnit.sim, enemyUnit.sim];
      }),
      destroyUnit: vi.fn(),
      findUnitBySim: vi.fn((simUnit: SimUnit) => {
        if (playerUnit && simUnit === playerUnit.sim) {
          return playerUnit;
        }

        if (enemyUnit && simUnit === enemyUnit.sim) {
          return enemyUnit;
        }

        return null;
      }),
      destroyUnitBySim: vi.fn(),
    };

    game.unitManager = unitManager as unknown as Game['unitManager'];
    game.getElevationAt = vi.fn().mockReturnValue(0);
    game.getTerrainAt = vi.fn().mockReturnValue(null);

    playerUnit = new Unit(
      createUnitConfig('player_unit', {
        team: 'player',
        ownerId: 'player',
        position: new THREE.Vector3(-5, 0, 0),
      }),
      game
    );
    enemyUnit = new Unit(
      createUnitConfig('enemy_unit', {
        team: 'enemy',
        ownerId: 'enemy',
        position: new THREE.Vector3(5, 0, 0),
      }),
      game
    );

    const context = game.getSimContext();

    expect(context.getAllUnits('player')).toEqual([playerUnit.sim]);
    expect(context.getAllUnits('enemy')).toEqual([enemyUnit.sim]);
    expect(context.getUnitsInRadius(new THREE.Vector3(0, 0, 0), 50, 'player')).toEqual([playerUnit.sim]);
    expect(context.getUnitsInRadius(new THREE.Vector3(0, 0, 0), 50, 'enemy')).toEqual([enemyUnit.sim]);
    expect(unitManager.getAllSimUnits).toHaveBeenCalledWith('player');
    expect(unitManager.getAllSimUnits).toHaveBeenCalledWith('enemy');
    expect(unitManager.getUnitsInRadiusSim).toHaveBeenCalledWith(new THREE.Vector3(0, 0, 0), 50, 'player');
    expect(unitManager.getUnitsInRadiusSim).toHaveBeenCalledWith(new THREE.Vector3(0, 0, 0), 50, 'enemy');

    context.destroyUnit(playerUnit.sim);

    expect(unitManager.destroyUnitBySim).toHaveBeenCalledWith(playerUnit.sim);
  });

  it('initializes unit randomness deterministically through the shared RNG', () => {
    const game = Object.create(Game.prototype) as Game;
    (game as unknown as { _phase: GamePhase })._phase = GamePhase.Setup;
    game.currentMap = createMap('rng');
    game.unitManager = {
      getAllSimUnits: vi.fn(),
      getUnitsInRadiusSim: vi.fn(),
      destroyUnit: vi.fn(),
      findUnitBySim: vi.fn(),
      destroyUnitBySim: vi.fn(),
    } as unknown as Game['unitManager'];
    game.getElevationAt = vi.fn().mockReturnValue(0);
    game.getTerrainAt = vi.fn().mockReturnValue(null);

    setGameSeed(8675309);
    const firstUnit = new Unit(
      createUnitConfig('rng_unit', {
        position: new THREE.Vector3(0, 0, 0),
      }),
      game
    );
    const firstScanTimer = firstUnit.targetScanTimer;

    setGameSeed(8675309);
    const secondUnit = new Unit(
      createUnitConfig('rng_unit', {
        position: new THREE.Vector3(0, 0, 0),
      }),
      game
    );

    expect(secondUnit.targetScanTimer).toBeCloseTo(firstScanTimer, 12);
  });

  it('selects the same fallback AI deck from the shared RNG seed', () => {
    const game = Object.create(Game.prototype) as Game;
    (game as unknown as { _phase: GamePhase })._phase = GamePhase.Setup;
    game.currentMap = createMap('ai-deck');
    game.unitManager = {
      getAllSimUnits: vi.fn(),
      getUnitsInRadiusSim: vi.fn(),
      destroyUnit: vi.fn(),
      findUnitBySim: vi.fn(),
      destroyUnitBySim: vi.fn(),
    } as unknown as Game['unitManager'];
    game.getElevationAt = vi.fn().mockReturnValue(0);
    game.getTerrainAt = vi.fn().mockReturnValue(null);

    const getAIDeck = (game as unknown as { getAIDeck: (deckId?: string) => typeof STARTER_DECKS[number] }).getAIDeck.bind(game);

    setGameSeed(13579);
    const firstDeck = getAIDeck();

    setGameSeed(13579);
    const secondDeck = getAIDeck();

    expect(secondDeck.id).toBe(firstDeck.id);
  });

  it('deploys AI units deterministically from the shared RNG seed', () => {
    const game = Object.create(Game.prototype) as Game;
    (game as unknown as { _phase: GamePhase })._phase = GamePhase.Setup;
    game.currentMap = createMap('ai-deploy');
    game.getElevationAt = vi.fn().mockReturnValue(0);
    game.getTerrainAt = vi.fn().mockReturnValue(null);

    const spawnRecords: { unitType: string; x: number; y: number; z: number }[] = [];
    game.unitManager = {
      getAllSimUnits: vi.fn(),
      getUnitsInRadiusSim: vi.fn(),
      destroyUnit: vi.fn(),
      findUnitBySim: vi.fn(),
      destroyUnitBySim: vi.fn(),
      spawnUnit: vi.fn(({ position, unitType }) => {
        spawnRecords.push({
          unitType,
          x: position.x,
          y: position.y,
          z: position.z,
        });
      }),
    } as unknown as Game['unitManager'];

    const deployAIUnits = (game as unknown as {
      deployAIUnits: (
        deck: typeof STARTER_DECKS[number],
        budget: number,
        zone: { minX: number; maxX: number; minZ: number; maxZ: number },
        team: 'player' | 'enemy',
        ownerId: string,
        slotIndex: number,
        totalSlots: number
      ) => void;
    }).deployAIUnits.bind(game);

    const deck = STARTER_DECKS[0]!;
    const zone = {
      minX: 0,
      maxX: 120,
      minZ: 0,
      maxZ: 120,
    };

    setGameSeed(24680);
    deployAIUnits(deck, 800, zone, 'enemy', 'enemy1', 0, 1);
    const firstRun = spawnRecords.slice();

    spawnRecords.length = 0;
    setGameSeed(24680);
    deployAIUnits(deck, 800, zone, 'enemy', 'enemy1', 0, 1);
    const secondRun = spawnRecords.slice();

    expect(secondRun).toEqual(firstRun);
  });
});
