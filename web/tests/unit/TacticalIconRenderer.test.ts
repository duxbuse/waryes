import * as THREE from 'three';
import { describe, expect, it } from 'vitest';
import type { Game } from '../../src/core/Game';
import { TacticalIconRenderer } from '../../src/game/rendering/TacticalIconRenderer';
import type { Unit } from '../../src/game/units/Unit';

function createTacticalView() {
  const scene = new THREE.Scene();
  const camera = new THREE.PerspectiveCamera(60, 16 / 9);
  const units = new Map<string, {
    id: string; category: string; unitDataId: string; team: string; ownerId: string;
    health: number; mesh: THREE.Group;
  }>();
  const hiddenByFog = new Set<string>();
  const viewport = { clientHeight: 720 };
  const game = {
    camera,
    inputManager: {mousePosition:{x:-1000,y:-1000}},
    renderer: { domElement: viewport },
    cameraController: { get isTacticalView() { return camera.position.y > 60; } },
    unitManager: { getUnitById: (id: string) => units.get(id) },
    fogOfWarManager: { isUnitVisible: (unit: Unit) => !hiddenByFog.has(unit.id) },
  } as unknown as Game;
  const renderer = new TacticalIconRenderer(game, scene);

  function addUnit(unitDataId: string, category: string, team = 'player', ownerId = 'player') {
    const unit = {
      id: String(units.size), unitDataId, category, team, ownerId, health: 100, mesh: new THREE.Group(),
    };
    units.set(unit.id, unit);
    renderer.registerUnit(unit as Unit);
    return { unit, sprite: scene.children.at(-1) as THREE.Sprite };
  }

  return { game, scene, renderer, camera, hiddenByFog, viewport, addUnit };
}

describe('TacticalIconRenderer', () => {
  it('keeps the recon badge attached without shifting the main pictogram', () => {
    const { scene, camera, renderer, addUnit } = createTacticalView();
    camera.position.y = 70;
    const rifle = addUnit('sdf_trooper', 'INF').sprite;
    const recon = addUnit('vanguard_infantry_recon', 'INF').sprite;
    const scout = addUnit('sdf_sniper_team', 'REC').sprite;
    const apc = addUnit('sdf_centurion_apc', 'INF').sprite;
    renderer.update();

    expect(scene.children).toHaveLength(4);
    expect(rifle.userData['tacticalIcon']).toEqual({ pictogram: 'person' });
    expect(recon.userData['tacticalIcon']).toEqual({ pictogram: 'person', badge: 'recon' });
    expect(apc.userData['tacticalIcon']).toEqual({ pictogram: 'armoredVehicle' });
    expect(rifle.material.map).toBeInstanceOf(THREE.CanvasTexture);
    expect(recon.material.map).toBe(scout.material.map);
    expect(recon.material.map).not.toBe(rifle.material.map);
    expect(recon.scale.x * recon.center.x).toBeCloseTo(rifle.scale.x * rifle.center.x);
    expect(recon.scale.y).toBeCloseTo(rifle.scale.y);
    expect(recon.scale.x / rifle.scale.x).toBeLessThanOrEqual(1.15);
    renderer.dispose();
    expect(scene.children).toHaveLength(0);
  });

  it('keeps the primary icon readable at every tactical zoom and viewport size', () => {
    const { camera, viewport, renderer, addUnit } = createTacticalView();
    const { sprite } = addUnit('sdf_bastion_mbt', 'TNK');
    camera.position.y = 61;
    renderer.update();

    expect(sprite.visible).toBe(true);
    expect(sprite.material.sizeAttenuation).toBe(false);
    expect(sprite.material.fog).toBe(false);
    const projectedHeight = () => sprite.scale.y * camera.projectionMatrix.elements[5]! * viewport.clientHeight / 2;
    expect(projectedHeight()).toBeCloseTo(32);

    camera.position.y = 1_600;
    camera.zoom = 1.25;
    camera.updateProjectionMatrix();
    viewport.clientHeight = 960;
    renderer.update();
    expect(projectedHeight()).toBeCloseTo(32);
    renderer.dispose();
  });

  it('shows markers only for living, visible units in tactical view', () => {
    const { camera, hiddenByFog, renderer, addUnit } = createTacticalView();
    const { unit, sprite } = addUnit('sdf_nova_fighter_asf', 'AIR', 'enemy', 'enemy');
    camera.position.y = 60;
    renderer.update();
    expect(sprite.visible).toBe(false);

    unit.mesh.position.set(8, 20, -6);
    camera.position.y = 61;
    renderer.update();
    expect(sprite.visible).toBe(true);
    expect(sprite.position.toArray()).toEqual([8, 22, -6]);
    hiddenByFog.add(unit.id);
    renderer.update();
    expect(sprite.visible).toBe(false);
    hiddenByFog.clear();
    unit.mesh.visible = false;
    renderer.update();
    expect(sprite.visible).toBe(false);
    unit.mesh.visible = true;
    unit.health = 0;
    renderer.update();
    expect(sprite.visible).toBe(false);
    renderer.unregisterUnit(unit as Unit);
    expect(sprite.parent).toBeNull();
    renderer.dispose();
  });
});

it('counts overlapping allied icons, expands on hover and leaves player units independent', () => {
  const {game,camera,renderer,addUnit}=createTacticalView();
  camera.position.y=80;
  camera.lookAt(0,0,0);
  camera.updateMatrixWorld();
  const a = addUnit('sdf_trooper','INF','player','ally1');
  const b = addUnit('sdf_trooper','INF','player','ally1');
  const own = addUnit('sdf_trooper','INF');
  renderer.update();
  expect(a.sprite.userData.count).toBe(2);
  expect(b.sprite.visible).toBe(false);
  expect(own.sprite.visible).toBe(true);
  Object.assign(game.inputManager.mousePosition,{x:640,y:360});
  renderer.update();
  expect(b.sprite.visible).toBe(true);
  expect(a.sprite.position.distanceTo(b.sprite.position)).toBeGreaterThan(0);
  renderer.dispose();
});

it('spreads a crowded platoon into individual selectable shields without moving units', () => {
  const {camera,renderer,addUnit,hiddenByFog,scene} = createTacticalView();
  camera.position.y = 160;
  camera.lookAt(0,0,0);
  camera.updateMatrixWorld();
  const group = Array.from({length: 8}, () => addUnit('sdf_trooper','INF'));
  renderer.update();
  for (const {unit, sprite} of group) {
    expect(unit.mesh.position.toArray()).toEqual([0, 0, 0]);
    const projected = sprite.position.clone().project(camera);
    expect(renderer.pickAt((1 + projected.x)*640, (1 - projected.y)*360)).toBe(unit.mesh);
  }
  hiddenByFog.add(group[0]!.unit.id);
  expect(renderer.pickAt(640, 360)).toBeUndefined();
  camera.position.y = 35;
  renderer.update();
  expect(renderer.pickAt(640, 360)).toBeUndefined();
  renderer.dispose();
  expect(scene.children).toHaveLength(0);
});

it('keeps tactical selection targets out of right-click orders', async () => {
  const { Game } = await import('../../src/core/Game');
  const game = Object.create(Game.prototype) as Game;
  const transport = new THREE.Group();
  Object.assign(game, {
    camera: new THREE.PerspectiveCamera(),
    tacticalIconRenderer: {pickAt: () => transport},
    unitManager: {getAllUnitMeshes: () => []},
  });
  expect(game.getUnitsAtScreen(14, 12, 'selection')).toEqual([transport]);
  expect(game.getUnitsAtScreen(14, 12)).toEqual([]);
});
