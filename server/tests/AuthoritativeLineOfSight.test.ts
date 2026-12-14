import { describe, expect, it } from 'bun:test';
import { Vector3 } from 'three';
import type { GameMap } from '@shared/data/types';
import { createAttackCommand, createMoveCommand } from '@shared/multiplayer/CommandProtocol';
import { UnitCommand } from '@shared/simulation/SimUnit';
import { AuthoritativeGame } from '../game/AuthoritativeGame';
import { getUnitById, loadGameData } from '../game/ServerDataLoader';

function flatMap(): GameMap {
  return {
    seed: 7, size: 'small', biome: 'plains', width: 64, height: 64, cellSize: 4,
    terrain: Array.from({ length: 16 }, () => Array.from({ length: 16 }, () => ({
      type: 'field', elevation: 0, cover: 'none',
    }))),
    roads: [], intersections: [], buildings: [], settlements: [], captureZones: [],
    deploymentZones: [], entryPoints: [], resupplyPoints: [], waterBodies: [], bridges: [],
    terrainFeatures: [], baseElevation: 0, maxElevation: 8,
  };
}

function setup(map: GameMap) {
  const game = new AuthoritativeGame({ mapSeed: map.seed, mapSize: map.size, broadcast: () => {} });
  game.initialize(map);
  game.setPlayerTeam('host', 'player');
  game.setPlayerTeam('guest', 'enemy');
  return game;
}

function startBattle(game: AuthoritativeGame): void {
  game.finishDeployment();
  game.advanceTicks(1);
}

function spawn(game: AuthoritativeGame, id: string, team: 'player' | 'enemy', x: number, z: number, unitType = 'sdf_trooper') {
  const data = getUnitById(unitType)!;
  return game.spawnUnit({
    id, name: data.name, unitType: data.id, team, ownerId: team === 'player' ? 'host' : 'guest',
    position: new Vector3(x, game.getElevationAt(x, z), z),
    maxHealth: data.health, speed: data.speed.offRoad, rotationSpeed: data.speed.rotation, unitData: data,
  });
}

describe('live line of sight', () => {
  it('hides infantry behind a ridge until a spotter moves into view and stops tracking when it leaves', async () => {
    await loadGameData();
    const map = flatMap();
    for (let row = 7; row <= 9; row++) map.terrain[row]![8]!.elevation = 8;
    const game = setup(map);
    try {
      const attacker = spawn(game, 'attacker', 'player', -12, 0, 'sdf_hwt_heavy_bolter');
      const target = spawn(game, 'target', 'enemy', 12, 0);
      const attack = () => createAttackCommand(game.getTick(), 'host', [attacker.id], target.id);
      const move = (z: number) => createMoveCommand(game.getTick(), 'host', [attacker.id], -3, z);
      const visibleEnemyIds = () => game.getVisibleEnemyUnits('player').map(unit => unit.id);
      startBattle(game);

      expect(visibleEnemyIds()).not.toContain(target.id);
      expect(game.canAutoEngage(attacker, target)).toBe(false);
      expect(game.receiveCommand(attack())).toBe(false);

      expect(game.receiveCommand(move(20))).toBe(true);
      // Advance to first sight so the check is independent of the board travel speed.
      for (let i = 0; i < 900 && !visibleEnemyIds().includes(target.id); i++) game.advanceTicks(1);
      expect(visibleEnemyIds()).toContain(target.id);
      expect(game.canAutoEngage(attacker, target)).toBe(true);
      expect(game.receiveCommand(attack())).toBe(true);
      game.advanceTicks(1);
      expect(attacker.getCurrentCommand().type).toBe(UnitCommand.Attack);
      const previousHealth = target.health;
      attacker.simPosition.set(-12, 0, 0);
      game.advanceTicks(1);

      expect(visibleEnemyIds()).not.toContain(target.id);
      expect(attacker.getCurrentCommand().type).toBe(UnitCommand.None);
      expect(target.health).toBe(previousHealth);
    } finally {
      game.dispose();
    }
  });

  it('shows a target seen by a spotter but prevents shots through a building', async () => {
    await loadGameData();
    const map = flatMap();
    map.buildings.push({ x: 0, z: 0, width: 2, depth: 6, height: 5, type: 'house', garrisonCapacity: 1 });
    const game = setup(map);
    try {
      const attacker = spawn(game, 'attacker', 'player', -12, 0);
      // Isolate the sight check from automatic actions by the observer.
      spawn(game, 'spotter', 'player', -12, 18).setReturnFireOnly(true);
      const target = spawn(game, 'target', 'enemy', 12, 0);
      target.setReturnFireOnly(true);
      startBattle(game);

      expect(game.getVisibleEnemyUnits('player').map(unit => unit.id)).toContain(target.id);
      expect(game.canAutoEngage(attacker, target)).toBe(false);
      expect(game.receiveCommand(createAttackCommand(game.getTick(), 'host', [attacker.id], target.id))).toBe(true);
      game.advanceTicks(120);
      expect(target.health).toBe(target.maxHealth);
      expect(attacker.getCurrentCommand().type).toBe(UnitCommand.Attack);

      // The same pending attack can fire once the infantry steps out from the building.
      target.simPosition.set(12, 0, 14);
      expect(game.canAutoEngage(attacker, target)).toBe(true);
      game.advanceTicks(120);
      expect(target.health).toBeLessThan(target.maxHealth);
    } finally {
      game.dispose();
    }
  });
});

describe('local match feedback', () => {
  it('emits health actually lost once, including the last point, for an idle unit in a local match', async () => {
    await loadGameData();
    const map = flatMap();
    const impacts: import('@shared/simulation/AuthoritativeGame').SimulationImpact[] = [];
    const game = new AuthoritativeGame({
      mapSeed: map.seed,
      mapSize: map.size,
      emitImpacts: true,
      broadcast: message => {
        if (message.type === 'tick_update' && message.impacts) impacts.push(...message.impacts);
      },
    });
    game.initialize(map);
    try {
      const source = spawn(game, 'a', 'player', -6, 0);
      const target = spawn(game, 'b', 'enemy', 6, 0);
      target.applyAuthoritativeVitals(1, 100);
      source.setReturnFireOnly(true);
      target.setReturnFireOnly(true);
      startBattle(game);
      game.advanceTicks(120);
      expect(impacts).toHaveLength(0);
      source.setReturnFireOnly(false);
      game.rng.next = () => 0.01;
      game.advanceTicks(300);
      expect(impacts).toEqual([{ sourceId: 'a', targetId: 'b', x: 6, y: 0, z: 0, damage: 1, destroyed: true }]);
      expect(source.kills).toBe(1);
    } finally {
      game.dispose();
    }
  });
});
