import { describe, expect, it } from 'bun:test';
import * as THREE from 'three';
import { GamePhase } from '@shared/core/GamePhase';
import { CommandType } from '@shared/multiplayer/CommandProtocol';
import { UnitCommand } from '@shared/simulation/SimUnit';
import type { DeckData, GameMap } from '@shared/data/types';
import { AuthoritativeGame } from '../game/AuthoritativeGame.ts';
import { GameSession } from '../game/GameSession.ts';
import { getUnitById, loadGameData } from '../game/ServerDataLoader.ts';

function createMinimalMap(): GameMap {
  return {
    seed: 42,
    size: 'small',
    biome: 'plains',
    width: 10,
    height: 10,
    cellSize: 10,
    terrain: [[{ type: 'field', elevation: 0, cover: 'none' }]],
    roads: [],
    intersections: [],
    buildings: [],
    settlements: [],
    captureZones: [],
    deploymentZones: [],
    entryPoints: [],
    resupplyPoints: [
      {
        id: 'player-resupply',
        x: 0,
        z: 0,
        team: 'player',
        radius: 10,
        capacity: 1,
        isActive: true,
        direction: 0,
      },
    ],
    waterBodies: [],
    bridges: [],
    terrainFeatures: [],
    baseElevation: 0,
    maxElevation: 0,
  };
}

function createDeck(id: string): DeckData {
  return {
    id,
    name: `${id} deck`,
    divisionId: 'division-alpha',
    activationPoints: 0,
    units: [],
  };
}

function createSession() {
  return new GameSession({
    lobbyCode: 'json-mode-seam',
    mapSeed: 42,
    mapSize: 'small',
    players: [
      {
        id: 'agent-1',
        name: 'Agent One',
        team: 'player',
        deckId: 'agent-deck',
        deck: createDeck('agent-deck'),
        ws: null,
        connected: true,
        lastSeen: Date.now(),
      },
      {
        id: 'ai-1',
        name: 'AI One',
        team: 'enemy',
        deckId: 'ai-deck',
        deck: createDeck('ai-deck'),
        ws: null,
        connected: true,
        lastSeen: Date.now(),
      },
    ],
  });
}

describe('JSON mode authoritative seams', () => {
  it('initializes headless authoritative gameplay without browser dependencies', async () => {
    await loadGameData();

    const broadcasts: object[] = [];
    const game = new AuthoritativeGame({
      mapSeed: 42,
      mapSize: 'small',
      broadcast: (message) => broadcasts.push(message),
    });

    expect(() => game.initialize(createMinimalMap())).not.toThrow();
    expect(game.getPhase()).toBe(GamePhase.Setup);
    expect(game.currentMap).not.toBeNull();
    expect(broadcasts[0]).toMatchObject({
      type: 'phase_change',
      phase: 'deployment',
      deploymentDuration: 60,
    });
  });

  it('uses processTick as the smallest safe manual-step seam instead of setInterval', async () => {
    await loadGameData();

    const broadcasts: object[] = [];
    const game = new AuthoritativeGame({
      mapSeed: 42,
      mapSize: 'small',
      broadcast: (message) => broadcasts.push(message),
    });

    game.initialize(createMinimalMap());

    const startingTick = game.getTick();
    (game as any).processTick();

    expect(game.getTick()).toBe(startingTick + 1);
    expect(broadcasts.some((message) => (message as any).type === 'tick_update')).toBe(true);
    expect((broadcasts.find((message) => (message as any).type === 'tick_update') as any)?.publicState?.tick).toBe(game.getTick());
  });

  it('routes move, attack, and queue reinforcement commands through the authoritative session', async () => {
    await loadGameData();

    const session = createSession();
    session.game.initialize(createMinimalMap());

    const movedUnitData = getUnitById('sdf_bastion_mbt');
    const enemyUnitData = getUnitById('sdf_bastion_mbt');
    const reinforcementUnitData = getUnitById('sdf_trooper');

    expect(movedUnitData).toBeDefined();
    expect(enemyUnitData).toBeDefined();
    expect(reinforcementUnitData).toBeDefined();

    const moveUnit = session.game.spawnUnit({
      id: 'agent-move-unit',
      name: movedUnitData!.name,
      unitType: movedUnitData!.id,
      team: 'player',
      ownerId: 'agent-1',
      position: new THREE.Vector3(0, 0, 0),
      maxHealth: movedUnitData!.health,
      speed: movedUnitData!.speed.offRoad,
      rotationSpeed: movedUnitData!.speed.rotation,
      unitData: movedUnitData!,
    });
    const attackUnit = session.game.spawnUnit({
      id: 'agent-attack-unit',
      name: movedUnitData!.name,
      unitType: movedUnitData!.id,
      team: 'player',
      ownerId: 'agent-1',
      position: new THREE.Vector3(0, 0, 12),
      maxHealth: movedUnitData!.health,
      speed: movedUnitData!.speed.offRoad,
      rotationSpeed: movedUnitData!.speed.rotation,
      unitData: movedUnitData!,
    });
    const enemyUnit = session.game.spawnUnit({
      id: 'enemy-target-unit',
      name: enemyUnitData!.name,
      unitType: enemyUnitData!.id,
      team: 'enemy',
      ownerId: 'ai-1',
      position: new THREE.Vector3(24, 0, 0),
      maxHealth: enemyUnitData!.health,
      speed: enemyUnitData!.speed.offRoad,
      rotationSpeed: enemyUnitData!.speed.rotation,
      unitData: enemyUnitData!,
    });

    const moveAccepted = session.handleCommand('agent-1', {
      type: CommandType.Move,
      tick: 1,
      playerId: 'agent-1',
      unitIds: [moveUnit.id],
      targetX: 20,
      targetZ: 0,
    });
    const attackAccepted = session.handleCommand('agent-1', {
      type: CommandType.Attack,
      tick: 1,
      playerId: 'agent-1',
      unitIds: [attackUnit.id],
      targetUnitId: enemyUnit.id,
    });
    const queueReinforcementAccepted = session.handleCommand('agent-1', {
      type: CommandType.QueueReinforcement,
      tick: 1,
      playerId: 'agent-1',
      unitIds: ['player-resupply'],
      unitType: reinforcementUnitData!.id,
      targetX: 10,
      targetZ: 10,
      moveType: 'fast',
    });

    expect(moveAccepted).toBe(true);
    expect(attackAccepted).toBe(true);
    expect(queueReinforcementAccepted).toBe(true);

    const unitsBeforeTick = session.game.getUnitCount();
    (session.game as any).processTick();

    expect(moveUnit.getCurrentCommand().type).toBe(UnitCommand.Move);
    expect(attackUnit.getCurrentCommand().type).toBe(UnitCommand.Attack);
    expect(session.game.getUnitCount()).toBe(unitsBeforeTick + 1);
    const spawnedUnit = session.game.getAllUnits('player').find((unit) => unit.id !== moveUnit.id && unit.id !== attackUnit.id);
    expect(spawnedUnit?.unitType).toBe(reinforcementUnitData!.id);
    expect(spawnedUnit?.getCurrentCommand().type).toBe(UnitCommand.FastMove);
  });
});
