import { describe, expect, it } from 'bun:test';
import { Vector3 } from 'three';
import type { Building, GameMap, UnitData } from '@shared/data/types';
import trooper from '@shared/data/units/sdf/sdf_trooper.json';
import { WORLD_URBAN_CITIES } from '@shared/maps/urban/urbanCityProfiles';
import { getBuildingAccessPoints } from '@shared/simulation/BuildingAccess';
import { getGroundNavigation } from '@shared/simulation/GroundNavigation';
import { UnitCommand } from '@shared/simulation/SimUnit';
import { generateUrbanMap } from '@shared/maps/generation/generateUrbanMap';
import { AuthoritativeGame } from '../game/AuthoritativeGame';

const warehouse: Building = {
  x: 12, z: 0, width: 11, depth: 24, height: 12, rotation: Math.PI / 2,
  type: 'factory', garrisonCapacity: 1, urbanBlockId: 'block',
};
const neighbor: Building = {
  x: -7, z: 0, width: 7, depth: 16, height: 5, rotation: 0.3,
  type: 'house', garrisonCapacity: 1, urbanBlockId: 'block',
};

function spawnInfantry(game: AuthoritativeGame, id: string, x: number, z: number) {
  return game.spawnUnit({
    id, unitType: trooper.id, unitData: trooper as UnitData, name: 'Infantry', team: 'player', ownerId: 'pilot',
    position: new Vector3(x, 0, z), maxHealth: 10, speed: 16, rotationSpeed: 10,
  });
}

function createBattle(target = warehouse) {
  const map: GameMap = {
    seed: 46, size: 'small', biome: 'cities', width: 80, height: 64, cellSize: 4,
    terrain: Array.from({ length: 16 }, () => Array.from({ length: 20 }, () => ({
      type: 'road', cover: 'none', elevation: 0,
    }))),
    buildings: [target, neighbor], urban: { blocks: [] }, baseElevation: 0, maxElevation: 0,
    roads: [], intersections: [], waterBodies: [], settlements: [], captureZones: [],
    deploymentZones: [], entryPoints: [], resupplyPoints: [], bridges: [], terrainFeatures: [],
  };
  const game = new AuthoritativeGame({ mapSeed: map.seed, mapSize: map.size, broadcast: () => undefined });
  game.initialize(map);
  const infantry = spawnInfantry(game, 'runner', -32, 0);
  game.finishDeployment();
  game.advanceTicks(1);
  return { game, infantry, nav: getGroundNavigation(map) };
}

describe('Urban garrison access', () => {
  it('routes infantry around other buildings to the requested warehouse and back to its entrance', () => {
    const { game, infantry, nav } = createBattle();
    infantry.setGarrisonCommand(warehouse);

    for (let tick = 0; tick < 30 * 60 && !infantry.isGarrisoned; tick++) {
      game.advanceTicks(1);
      if (!infantry.isGarrisoned) expect(nav.contains(infantry.simPosition)).toBe(true);
    }
    expect(infantry.garrisonedBuilding).toBe(warehouse);
    expect(infantry.simPosition).toEqual(new Vector3(warehouse.x, 0, warehouse.z));
    const arrival = infantry.garrisonAccessPoint;
    if (!arrival) throw new Error('Garrison did not record its entrance');
    expect(nav.contains(arrival)).toBe(true);

    infantry.setUngarrisonCommand();
    game.advanceTicks(330);
    expect(infantry.garrisonedBuilding).toBeNull();
    expect(infantry.simPosition.toArray()).toEqual(arrival.toArray());
  });

  it('leaves another building vacant if the requested warehouse fills during the approach', () => {
    const { game, infantry } = createBattle();
    infantry.setGarrisonCommand(warehouse);
    game.advanceTicks(15);
    const occupant = spawnInfantry(game, 'occupant', 26, 0);
    expect(game.tryGarrison(occupant, warehouse)).toBe(true);
    game.advanceTicks(480);

    expect(infantry.garrisonedBuilding).toBeNull();
    expect(infantry.getCurrentCommand().type).toBe(UnitCommand.None);
  });

  it('admits an infantry group sharing the same building entrance', () => {
    const target = { ...warehouse, garrisonCapacity: 6 };
    const { game, infantry } = createBattle(target);
    const units = [infantry, ...[-5, 5, 10].map((z, i) => spawnInfantry(game, `extra-${i}`, -30, z))];
    for (const unit of units) {
      unit.setFrozen(false);
      unit.setGarrisonCommand(target);
    }
    for (let tick = 0; tick < 30 * 60 && units.some(u => !u.isGarrisoned); tick++) game.advanceTicks(1);

    expect(units.map(unit => unit.garrisonedBuilding)).toEqual(units.map(() => target));
  });

  it.each([...WORLD_URBAN_CITIES])('gives every generated building capacity and ground access in $name', (city) => {
    for (const size of ['small', 'medium', 'large'] as const) {
      const map = generateUrbanMap(46, size, city);
      const nav = getGroundNavigation(map);
      expect(map.buildings.length).toBeGreaterThan(0);
      for (const building of map.buildings) {
        if (building.garrisonCapacity <= 0 || !getBuildingAccessPoints(building).some(point => nav.contains(point))) {
          throw new Error(`Building at (${building.x}, ${building.z}) has no garrison access on the ${size} map`);
        }
      }
    }
  });
});
