import { beforeAll, describe, expect, it } from 'bun:test';
import { Vector3 } from 'three';
import type { Building, GameMap } from '@shared/data/types';
import { CommandType } from '@shared/multiplayer/CommandProtocol';
import { getGroundNavigation } from '@shared/simulation/GroundNavigation';
import { SimBuildingManager } from '@shared/simulation/SimBuildingManager';
import { AuthoritativeGame } from '../game/AuthoritativeGame';
import { getUnitById, loadGameData } from '../game/ServerDataLoader';

beforeAll(loadGameData);

function warehouse(): Building {
  return {
    x: 0, z: 0, width: 8, depth: 20, height: 6, rotation: Math.PI / 2,
    type: 'factory', subtype: 'warehouse', garrisonCapacity: 8, urbanBlockId: 'block-0',
  };
}

function battle() {
  const building = warehouse();
  const map: GameMap = {
    seed: 1, size: 'small', biome: 'cities', width: 80, height: 80, cellSize: 4,
    terrain: Array.from({ length: 20 }, () => Array.from({ length: 20 }, () => ({
      type: 'road', cover: 'none', elevation: 0,
    }))),
    buildings: [building], urban: { blocks: [] }, settlements: [],
    bridges: [], roads: [], intersections: [], waterBodies: [], terrainFeatures: [],
    captureZones: [], deploymentZones: [], entryPoints: [], resupplyPoints: [],
    baseElevation: 0, maxElevation: 0,
  };
  const game = new AuthoritativeGame({ mapSeed: 1, mapSize: 'small', broadcast: () => {} });
  game.initialize(map);
  game.finishDeployment();
  game.advanceTicks(1);
  const spawn = (id: string, unitType: string, z: number, team: 'player' | 'enemy' = 'player') => {
    const unitData = getUnitById(unitType)!;
    const unit = game.spawnUnit({
      id, name: unitData.name, unitType, unitData, team, ownerId: team === 'player' ? 'host' : 'guest',
      position: new Vector3(0, 0, z), maxHealth: unitData.health, speed: 20, rotationSpeed: 10,
    });
    unit.setFrozen(false);
    return unit;
  };
  return { game, map, building, spawn };
}

describe('Urban building lifecycle', () => {
  it('allows the advertised specialist transport pair alongside infantry', () => {
    const { game, spawn } = battle();
    const transport = spawn('carrier', 'sdf_transport_truck', -12);
    expect(game.tryMount(spawn('passenger', 'sdf_sniper_team', -12), transport)).toBe(true);
    game.dispose();
  });

  it('reserves a garrison for the side that arrives first, including on rural maps', () => {
    const { game, map, building, spawn } = battle();
    delete map.urban;
    delete building.urbanBlockId;
    const first = spawn('one', 'sdf_trooper', -6);
    const second = spawn('two', 'sdf_trooper', -6, 'enemy');
    expect(game.tryGarrison(first, building)).toBe(true);
    expect(game.tryGarrison(second, building)).toBe(false);
    expect(game.receiveCommand({
      type: CommandType.Garrison, playerId: 'guest', tick: 2, unitIds: [second.id], buildingId: '0',
    })).toBe(false);
    game.damageBuilding(building, 10_000);
    expect(first.isGarrisoned).toBe(false);
    expect(building.destroyed).toBe(true);
    game.dispose();
  });

  it('uses the rotated footprint for targeting and excludes a destroyed building from hit tests', () => {
    const manager = new SimBuildingManager(() => 0);
    const building = warehouse();
    manager.initialize([building]);
    expect(manager.getBuildingAt(new Vector3(9, 0, 0))).toBe(building);
    expect(manager.getBuildingAt(new Vector3(0, 0, 9))).toBeNull();
    manager.damageBuilding(building, 10_000);
    expect(manager.getBuildingAt(new Vector3(9, 0, 0))).toBeNull();
    expect(manager.hasCapacity(building)).toBe(false);
  });

  it('garrisons infantry by building ID and removes the footprint immediately when the building collapses', () => {
    const { game, map, building, spawn } = battle();
    const squad = spawn('squad', 'sdf_trooper', -10);
    const tank = spawn('tank', 'vanguard_hunter_tank', 18);
    const navigation = getGroundNavigation(map);
    const from = new Vector3(0, 0, -18);
    const to = new Vector3(0, 0, 18);
    expect(navigation.canMoveDirectly(from, to)).toBe(false);

    const garrison = {
      type: CommandType.Garrison, playerId: 'host', tick: game.getTick() + 1, buildingId: '0',
    };
    expect(game.receiveCommand({ ...garrison, unitIds: [tank.id] })).toBe(false);
    expect(game.receiveCommand({ ...garrison, unitIds: [squad.id] })).toBe(true);
    for (let tick = 0; tick < 30 * 60 && !squad.isGarrisoned; tick++) game.advanceTicks(1);
    expect(squad.garrisonedBuilding).toBe(building);
    expect(game.serializeUnitState(squad).garrisonedBuildingId).toBe('0');

    game.damageBuilding(building, 1);
    expect(game.serializeUnitState(squad).garrisonIntegrity).toBeLessThan(100);
    expect(building.destroyed).toBeFalsy();
    expect(navigation.canMoveDirectly(from, to)).toBe(false);
    game.damageBuilding(building, 10_000);
    game.damageBuilding(building, 10_000);
    expect(game.getDestroyedBuildingIds()).toEqual(['0']);
    expect(squad.isGarrisoned).toBe(false);
    expect(game.isPositionOnNavMesh(squad.simPosition.x, squad.simPosition.z)).toBe(true);
    expect(navigation.canMoveDirectly(from, to)).toBe(true);
    expect(game.receiveCommand({ ...garrison, tick: game.getTick() + 1, unitIds: [squad.id] })).toBe(false);
  });

  it('can destroy an empty building with a normal unit attack order', () => {
    const { game, building, spawn } = battle();
    const tank = spawn('tank', 'vanguard_hunter_tank', -18);
    expect(game.receiveCommand({
      type: CommandType.Attack, playerId: 'host', tick: game.getTick() + 1,
      unitIds: [tank.id], buildingId: '0',
    })).toBe(true);
    game.advanceTicks(6000);
    expect(building.destroyed).toBe(true);
  });
});
