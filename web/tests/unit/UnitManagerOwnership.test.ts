import { InstancedMesh, Matrix4, PerspectiveCamera, Scene, Vector3 } from 'three';
import { InstancedUnitRenderer } from '../../src/game/rendering/InstancedUnitRenderer';
import { expect, it, vi } from 'vitest';
import type { Game } from '../../src/core/Game';
import { UnitManager } from '../../src/game/managers/UnitManager';
import { BuildingManager } from '../../src/game/managers/BuildingManager';
import { VisualEffectsManager } from '../../src/game/effects/VisualEffects';
import { LAYERS } from '../../src/game/utils/LayerConstants';

const config = { team: 'player' as const, name: 'Pilot', unitType: 'sdf_trooper', position: new Vector3() };

function fixture() {
  const scene = new Scene();
  const removeFromSelection = vi.fn();
  const game = { scene, selectionManager: { removeFromSelection }, getElevationAt: () => 0 } as unknown as Game;
  const units = new UnitManager(game);
  const buildings = new BuildingManager(game);
  Object.assign(game, { unitManager: units, buildingManager: buildings });
  return { game, scene, units, buildings, removeFromSelection };
}

function battle(unitType: string) {
  const { game, units, scene } = fixture();
  const effects = new VisualEffectsManager(game);
  const cameraController = { isTacticalView: false };
  const playImpactSound = vi.fn();
  Object.assign(game, { visualEffectsManager: effects, cameraController, audioManager: { playImpactSound } });
  const state = { id: 'a', unitType, team: 'player' as const, ownerId: 'p',
    x: 5, y: 0, z: 2, rotationY: Math.PI / 2, morale: 100 };
  const show = (health: number, x = 5, y = 0) =>
    units.applyAuthoritativeUnits([{ ...state, health, x, y }], 'player', 'p');
  const hide = () => units.applyAuthoritativeUnits([], 'player', 'p');
  const destroy = (y = 0) => units.playDestruction('a', { ...state, y });
  return { scene, units, effects, playImpactSound, cameraController, show, hide, destroy };
}

it('adjusts the turn and recoil to edited roster values without changing the model', () => {
  const { units } = fixture();
  const state = { id: 'a', unitType: 'vanguard_hunter_tank_laser', team: 'player' as const, ownerId: 'p',
    x: 0, y: 0, z: 0, rotationY: 0, morale: 100, health: 32,
    aim: { yaw: Math.PI / 2, from: 0, pitch: 0, elapsed: 0.5 } };
  units.applyAuthoritativeUnits([state], 'player', 'p');
  const slot = units.getUnitById(state.id)!.firing!.slots[0]!;
  slot.weapon = { ...slot.weapon!, aimTime: 2, rateOfFire: 60 };
  units.update(0);
  expect(slot.yaw).toBeCloseTo(Math.PI / 8);
  slot.weapon.aimTime = 0.5;
  units.update(0);
  expect(slot.yaw).toBeCloseTo(Math.PI / 2);
  const fire = (tick: number) => {
    const shots = [{ tick, slot: 0, yaw: state.aim.yaw, pitch: 0 }];
    units.applyAuthoritativeUnits([{ ...state, shots, fireTick: tick }], 'player', 'p');
    units.update(0);
    units.update(0.05);
  };
  fire(30);
  expect(slot.kick).toBeGreaterThan(0);
  expect(slot.flash).toBeGreaterThan(0);
  slot.weapon.rateOfFire = 1200;
  fire(90);
  expect(slot.kick).toBe(0);
  expect(slot.flash).toBe(0);
  slot.weapon.rateOfFire = slot.weapon.reloadTime = 0;
  fire(150);
  expect(Number.isFinite(slot.flash)).toBe(true);
});

it('animates two shot ticks in one network frame once each, leaving the hull and other mount alone', () => {
  const { game, units, scene } = fixture();
  const renderer = new InstancedUnitRenderer(game, scene);
  const playWeaponSound = vi.fn();
  Object.assign(game, { instancedUnitRenderer: renderer, camera: new PerspectiveCamera(), fogOfWarManager: { isUnitVisible: () => true },
    audioManager: { playWeaponSound } });
  const snapshot = { id: 'test', unitType: 'sdf_bastion_mbt_rotary', team: 'player' as const, ownerId: 'p',
    health: 32, morale: 100, x: 0, y: 0, z: 0, rotationY: 0 };
  const aim = { yaw: Math.PI / 2, from: 0, elapsed: 0.5, pitch: 0 };
  const shots = [30, 33].map(tick => ({ tick, slot: 0, yaw: aim.yaw, pitch: 0 }));
  units.applyAuthoritativeUnits([snapshot], 'player', 'p');
  renderer.update(0.01);
  const frame = () => units.applyAuthoritativeUnits([{ ...snapshot, aim, shots, fireTick: 34 }], 'player', 'p', 0.1);
  const draw = (dt: number) => { units.update(dt); renderer.update(dt); };
  frame();
  draw(0.04);
  expect(playWeaponSound).toHaveBeenCalledOnce();
  expect(units.getUnitById(snapshot.id)?.mesh.rotation.y).toBe(0);
  const flashes = scene.getObjectByName('Muzzle flashes') as InstancedMesh;
  expect(flashes.count).toBe(2);
  const matrix = new Matrix4();
  flashes.getMatrixAt(0, matrix);
  expect(matrix.elements[12]).toBeGreaterThan(0.5);
  frame();
  draw(0.05);
  expect(playWeaponSound).toHaveBeenCalledTimes(2);
  draw(0.3);
  expect(flashes.count).toBe(0);
  renderer.dispose();
  expect(scene.getObjectByName('Muzzle flashes')).toBeUndefined();
});

it('only animates newly lost figures, keeping falling soldiers separate from the moving squad', () => {
  const { show, hide, scene, effects, destroy } = battle('sdf_trooper');
  const bodies = () => scene.getObjectsByProperty('name', 'Fallen soldier');
  show(12);
  expect(bodies()).toHaveLength(0);
  show(8);
  show(8);
  expect(bodies()).toHaveLength(2);
  const body = bodies()[0]!;
  const torso = body.children[1]!;
  const start = torso.quaternion.clone();
  const location = body.position.clone();
  show(8, 30);
  effects.update(0.3);
  expect(torso.quaternion.angleTo(start)).toBeGreaterThan(0.1);
  expect(body.position.x).toBe(location.x);
  effects.update(0.7);
  expect(torso.quaternion.angleTo(start)).toBeGreaterThan(1.3);
  hide();
  show(8);
  expect(bodies()).toHaveLength(2);
  show(16);
  expect(bodies()).toHaveLength(0);
  destroy();
  hide();
  expect(bodies()).toHaveLength(8);
  effects.update(10);
  expect(bodies()).toHaveLength(0);
  effects.dispose();
});

it('explodes at the lost hull, keeps a non-interactive wreck and clears it on same-spot repair', () => {
  const { show, hide, scene, effects, destroy, cameraController, playImpactSound } = battle('sdf_bastion_mbt');
  const wreck = () => scene.getObjectByName('Wreck') as InstancedMesh;
  show(32);
  show(16);
  effects.update(0.12);
  expect(wreck().count).toBe(1);
  expect(wreck().layers.mask).toBe(1 << LAYERS.RENDER_ONLY);
  expect(playImpactSound).toHaveBeenCalledWith('vehicle_explosion', expect.objectContaining({
    x: expect.closeTo(4.53), z: expect.closeTo(0.925),
  }));
  const flames = scene.getObjectByName('Fire and smoke') as InstancedMesh;
  expect(flames.count).toBeGreaterThan(0);
  effects.update(30);
  expect(flames.count).toBe(0);
  expect(wreck().count).toBe(1);
  show(32);
  effects.update(0.1);
  expect(wreck().count).toBe(0);
  destroy();
  hide();
  effects.update(1);
  expect(wreck().count).toBe(2);
  cameraController.isTacticalView = true;
  effects.update(1);
  expect(wreck().parent!.visible).toBe(false);
  effects.clear();
  expect(wreck()).toBeUndefined();
});

it('brings destroyed aircraft down to the terrain and keeps old wrecks when replacements arrive elsewhere', () => {
  const { show, hide, scene, effects, destroy } = battle('sdf_nova_fighter_strike');
  show(100, 5, 20);
  show(1, 5, 20);
  effects.update(0.5);
  const batch = scene.getObjectByName('Wreck') as InstancedMesh;
  const matrix = new Matrix4();
  batch.getMatrixAt(0, matrix);
  expect(matrix.elements[13]).toBeCloseTo(17);
  effects.update(2);
  batch.getMatrixAt(0, matrix);
  expect(matrix.elements[13]).toBeCloseTo(0, 0);
  expect((scene.getObjectByName('Scorch marks') as InstancedMesh).count).toBe(1);
  show(100, 55, 20);
  effects.update(3);
  expect(batch.count).toBe(1);
  hide();
  destroy();
  effects.update(1);
  expect(batch.count).toBe(1);
  effects.dispose();
});

it('moves only the damaged unit to a smaller batch and rejoins it after recovery', () => {
  const { game, scene, units } = fixture();
  const renderer = new InstancedUnitRenderer(game, scene);
  Object.assign(game, { instancedUnitRenderer: renderer, fogOfWarManager: { isUnitVisible: () => true } });
  const state = { id: 'a', unitType: config.unitType, team: 'player' as const, ownerId: 'p',
    x: 0, y: 0, z: 0, rotationY: 0, health: 16, morale: 100 };
  const update = (health: number) => {
    units.applyAuthoritativeUnits([state, { ...state, id: 'b', health }], 'player', 'p');
    renderer.update();
    return scene.children.filter((m): m is InstancedMesh => m instanceof InstancedMesh);
  };
  const [full] = update(16);
  expect(full!.count).toBe(2);
  const [original, reduced] = update(8);
  expect(original).toBe(full);
  expect(original!.count).toBe(1);
  expect(reduced!.geometry.getAttribute('position').count).toBe(full!.geometry.getAttribute('position').count / 2);
  expect(update(16)).toEqual([full]);
  expect(full!.count).toBe(2);
  renderer.dispose();
});

it('renders incoming units without a simulation context and disposes hidden units', () => {
  const { scene, units, removeFromSelection } = fixture();
  const state = { id: 'pilot', unitType: config.unitType, team: 'enemy' as const, ownerId: 'guest',
    x: 5, y: 4, z: 2, rotationY: 1, health: 12, morale: 22, returnFireOnly: true };
  units.applyAuthoritativeUnits([state], 'enemy', 'guest');
  const unit = units.getUnitById('pilot')!;
  expect(units.getAllUnits('player')).toEqual([unit]);
  expect(unit).toMatchObject({ ownerId: 'player', health: 12, morale: 22, returnFireOnly: true });
  expect(unit.mesh.position).toEqual(new Vector3(5, 4, 2));
  expect(unit.mesh.rotation.y).toBe(1);
  const dispose = vi.spyOn(unit, 'dispose');
  units.applyAuthoritativeUnits([], 'enemy', 'guest');
  expect(removeFromSelection).toHaveBeenCalledWith(unit);
  expect(scene.children).toHaveLength(0);
  expect(dispose).toHaveBeenCalledOnce();
});

it('tracks garrisons and releases occupants when the building is destroyed', () => {
  const { units, buildings } = fixture();
  const unit = units.spawnUnit(config);
  const building = { x: 1, z: 1, width: 3, depth: 3, height: 3, garrisonCapacity: 1, type: 'shop' as const };
  buildings.initialize([building]);
  buildings.updateAuthoritativeGarrison(unit, '0');
  expect(buildings.getOccupants(building)).toEqual([unit]);
  expect(unit.mesh.visible).toBe(false);
  buildings.applyDestroyedBuildings(['0']);
  expect(buildings.getOccupants(building)).toHaveLength(0);
  expect(unit.isGarrisoned).toBe(false);
  expect(unit.mesh.visible).toBe(true);
});

it('keeps local awards after a lost unit without counting allies', () => {
  const { units } = fixture();
  units.recordLocalKill(units.spawnUnit({ ...config, ownerId: 'player' }));
  units.recordLocalKill(units.spawnUnit({ ...config, name: 'Ally', ownerId: 'ally1' }));
  units.applyAuthoritativeUnits([], 'player', 'player');
  expect(units.getKillStats().topKillers).toEqual([{ name: 'Pilot', kills: 1 }]);
});
