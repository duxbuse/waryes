import { describe, it, expect, vi } from 'vitest';
import * as THREE from 'three';
import { FogOfWarManager, VisibilityState } from '../../src/game/managers/FogOfWarManager';
import type { Game } from '../../src/core/Game';
import type { Unit } from '../../src/game/units/Unit';
import type { UnitData } from '../../src/data/types';

let nextId = 0;
function createMockUnit(position: THREE.Vector3, team: Unit['team'] = 'player', optics: UnitData['optics'] = 'Normal') {
  return { id: String(nextId++), position, team, health: 100, data: { optics }, mesh: { visible: true } } as Unit;
}

function createMockGame() {
  const units: Unit[] = [];
  const game = {
    currentMap: { size: 'medium', width: 1000, height: 1000 },
    unitManager: { getAllUnits: (team?: Unit['team']) => team ? units.filter(unit => unit.team === team) : units },
  } as unknown as Game;
  return Object.assign(game, { units });
}

describe('Fog of war', () => {
  it('moves vision between coarse cells when a unit crosses an edge by a few metres', () => {
    const game = createMockGame();
    Object.assign(game.currentMap!, { width: 125_000, height: 125_000 });
    const manager = new FogOfWarManager(game);
    const unit = createMockUnit(new THREE.Vector3(123, 0, 0), 'player', 'Poor');
    game.units.push(unit);
    manager.initialize();
    manager.forceImmediateUpdate();
    unit.position.x = 127;
    manager.update(0);
    expect(manager.isVisible(127, 0)).toBe(true);
    expect(manager.getVisibilityState(0, 0)).toBe(VisibilityState.Explored);
  });

  it.each([10_000, 12_500, 15_000, 100_000, 125_000])('aligns both edges of the %i m board with a bounded fog texture', width => {
    const game = createMockGame();
    Object.assign(game.currentMap!, { width, height: width });
    const manager = new FogOfWarManager(game);
    manager.initialize();
    expect(manager.gridWidth * manager.gridCellSize).toBe(width);
    expect(manager.fogState!.length).toBeLessThanOrEqual(1_000_000);
  });

  it('hides the enemy deployment while waiting for the worker’s first filtered snapshot', () => {
    const game = createMockGame();
    const manager = new FogOfWarManager(game);
    const enemy = createMockUnit(new THREE.Vector3(400, 0, 400), 'enemy');
    game.units.push(enemy);
    const snapshot = vi.fn(() => null as object | null);
    Object.assign(game, { multiplayerBattleSync: { isUsingAuthoritativeSync: () => true, getLatestStateSnapshot: snapshot } });
    manager.initialize();
    manager.forceImmediateUpdate();
    expect(manager.isUnitVisible(enemy)).toBe(false);
    expect(enemy.mesh.visible).toBe(false);
    snapshot.mockReturnValue({ visibleUnits: [enemy] });
    manager.forceImmediateUpdate();
    expect(manager.isVisible(enemy.position.x, enemy.position.z)).toBe(false);
    expect(manager.isUnitVisible(enemy)).toBe(true);
    expect(enemy.mesh.visible).toBe(true);
  });

  it('keeps garrisoned unit meshes hidden when fog visibility changes', () => {
    const game = createMockGame();
    const manager = new FogOfWarManager(game);
    const friendly = createMockUnit(new THREE.Vector3());
    const enemy = createMockUnit(new THREE.Vector3(10, 0, 0), 'enemy');
    Object.assign(friendly, { isGarrisoned: true });
    Object.assign(enemy, { isGarrisoned: true });
    game.units.push(friendly);
    game.units.push(enemy);
    manager.initialize();
    manager.forceImmediateUpdate();

    expect(manager.isVisible(10, 0)).toBe(true);
    expect(manager.isUnitVisible(friendly)).toBe(true);
    expect(friendly.mesh.visible).toBe(false);
    expect(enemy.mesh.visible).toBe(false);

    manager.setEnabled(false);
    expect(friendly.mesh.visible).toBe(false);
    expect(enemy.mesh.visible).toBe(false);

    Object.assign(friendly, { isGarrisoned: false });
    manager.setEnabled(true);
    manager.update(0);
    expect(friendly.mesh.visible).toBe(true);
    expect(enemy.mesh.visible).toBe(false);
  });

  it('fits 10 km visibility into a bounded grid and restores close resolution on small maps', () => {
    const game = createMockGame();
    const manager = new FogOfWarManager(game);
    Object.assign(game.currentMap!, { width: 10_000, height: 10_000 });
    manager.initialize();

    expect(manager.gridCellSize).toBe(10);
    expect(manager.fogState).toHaveLength(1_000_000);

    Object.assign(game.currentMap!, { width: 300, height: 300 });
    manager.initialize();
    expect(manager.gridCellSize).toBe(2);
    expect(manager.fogState).toHaveLength(22_500);
  });

  it('bounds changed fog bytes across movement, spawn and removal at a map edge', () => {
    const game = createMockGame();
    const manager = new FogOfWarManager(game);
    const moving = createMockUnit(new THREE.Vector3(478, 0, 498));
    game.units.push(moving);
    manager.initialize();
    manager.forceImmediateUpdate();
    manager.clearFogDirty();
    const before = manager.fogState!.slice();

    moving.position.x += 4;
    manager.update(0);
    game.units.push(createMockUnit(new THREE.Vector3(215, 0, 470)));
    manager.update(0);
    moving.health = 0;
    manager.update(0);

    const bounds = manager.fogDirtyBounds!;
    const after = manager.fogState!;
    expect(manager.fogDirty).toBe(true);
    expect(bounds).toMatchObject({ maxX: manager.gridWidth, maxZ: manager.gridHeight });
    expect(bounds.minX).toBeGreaterThan(0);
    expect(bounds.minZ).toBeGreaterThan(0);
    let changed = 0;
    for (let z = 0; z < manager.gridHeight; z++) {
      for (let x = 0; x < manager.gridWidth; x++) {
        const index = z * manager.gridWidth + x;
        if (before[index] === after[index]) continue;
        changed++;
        if (x < bounds.minX || x >= bounds.maxX || z < bounds.minZ || z >= bounds.maxZ) {
          throw new Error(`Changed fog at ${x},${z} outside ${JSON.stringify(bounds)}`);
        }
      }
    }
    expect(changed).toBeGreaterThan(0);
    manager.clearFogDirty();
    expect(manager.fogDirtyBounds).toBeNull();
  });

  it.each([
    ['Poor', 100], ['Normal', 150], ['Good', 200],
  ] as const)('uses %s optics to set the visibility radius to %im', (optics, radius) => {
    const game = createMockGame();
    const fog = new FogOfWarManager(game);
    game.units.push(createMockUnit(new THREE.Vector3(), 'player', optics));
    fog.forceImmediateUpdate();
    expect(fog.isVisible(radius - 5, 0)).toBe(true);
    expect(fog.isVisible(radius + 10, 0)).toBe(false);
  });

  it('retains exploration and updates enemy visibility when a friendly moves away', () => {
    const game = createMockGame();
    const fog = new FogOfWarManager(game);
    const player = createMockUnit(new THREE.Vector3());
    const enemy = createMockUnit(new THREE.Vector3(50, 0, 0), 'enemy');
    game.units.push(player, enemy);
    fog.forceImmediateUpdate();
    expect(fog.getVisibilityState(450, 450)).toBe(VisibilityState.Unexplored);
    expect(fog.getVisibilityState(50, 0)).toBe(VisibilityState.Visible);
    expect(fog.isUnitVisible(enemy)).toBe(true);
    expect(enemy.mesh.visible).toBe(true);
    player.position.set(450, 0, 450);
    fog.forceImmediateUpdate();
    expect(fog.getVisibilityState(50, 0)).toBe(VisibilityState.Explored);
    expect(fog.isUnitVisible(enemy)).toBe(false);
    expect(enemy.mesh.visible).toBe(false);
    expect(fog.isUnitVisible(player)).toBe(true);
    expect(player.mesh.visible).toBe(true);
    fog.setEnabled(false);
    expect(fog.getVisibilityState(0, 0)).toBe(VisibilityState.Visible);
    expect(fog.getVisibilityState(500, 500)).toBe(VisibilityState.Visible);
    expect(fog.isUnitVisible(enemy)).toBe(true);
    expect(enemy.mesh.visible).toBe(true);
  });
});

it('matches the small-board simulation radius in the displayed fog', () => {
  const game = createMockGame();
  Object.assign(game.currentMap!, {size:'small'});
  const fog = new FogOfWarManager(game);
  const unit = createMockUnit(new THREE.Vector3(0, 0, 0));
  game.units.push(unit);
  fog.forceImmediateUpdate();
  expect(fog.isVisible(30, 0)).toBe(true);
  expect(fog.isVisible(32, 0)).toBe(false);
});

it('processes stationary arrivals beyond the vision budget on the next frame', () => {
  const game = createMockGame();
  const fog = new FogOfWarManager(game);
  fog.initialize();
  for (let i = 0; i < 8; i++) game.units.push(createMockUnit(new THREE.Vector3()));
  game.units.push(createMockUnit(new THREE.Vector3(330, 0, 0)));
  fog.update(0);
  expect(fog.isVisible(330, 0)).toBe(false);
  fog.update(0);
  expect(fog.isVisible(330, 0)).toBe(true);
});
