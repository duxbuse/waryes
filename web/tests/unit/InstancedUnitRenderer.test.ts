import * as THREE from 'three';
import { describe, expect, it, vi } from 'vitest';
import type { Game } from '../../src/core/Game';
import { InstancedUnitRenderer } from '../../src/game/rendering/InstancedUnitRenderer';
import { tacticalInks } from '../../src/game/rendering/tacticalPalette';
import { getUnitMaterial } from '../../src/game/units/SharedMaterials';
import type { Unit } from '../../src/game/units/Unit';
import { TEXTURE_MANIFEST_FIXTURE, type TextureManifest } from '../../src/game/textures/textureManifest';

function createScene(manifest: TextureManifest = { version: 'test', tiers: { low: [], high: [] } }) {
  const scene = new THREE.Scene();
  const units = new Map<string, Unit>();
  const camera = new THREE.PerspectiveCamera();
  camera.position.y = 58;
  const hiddenByFog = new Set<string>();
  const game = {
    camera,
    cameraController: { get isTacticalView() { return camera.position.y > 60; } },
    unitManager: { getUnitById: (id: string) => units.get(id) },
    fogOfWarManager: { isUnitVisible: (unit: Unit) => !hiddenByFog.has(unit.id) },
  } as unknown as Game;
  const renderer = new InstancedUnitRenderer(game, scene, manifest);

  function addUnit(unitDataId: string, category = 'INF', team = 'player', ownerId = 'player') {
    const mesh = new THREE.Group();
    mesh.position.set(4, 7, -3);
    mesh.rotation.y = 1.2;
    const unit = { id: String(units.size), unitDataId, category, team, ownerId, health: 100, mesh } as Unit;
    units.set(unit.id, unit);
    renderer.registerUnit(unit);
    return unit;
  }

  return { scene, renderer, camera, hiddenByFog, addUnit, game };
}

describe('InstancedUnitRenderer', () => {
  it('animates only moving members in a shared batch and settles back to rest', () => {
    const { scene, renderer, addUnit } = createScene();
    const unit = addUnit('sdf_trooper');
    addUnit('sdf_trooper');
    renderer.update(0.05);
    const mesh = scene.children[0] as THREE.InstancedMesh<THREE.BufferGeometry, THREE.MeshLambertMaterial>;
    const shader = { ...THREE.ShaderLib.lambert, uniforms: {} } as THREE.WebGLProgramParametersWithUniforms;
    mesh.material.onBeforeCompile(shader, {} as THREE.WebGLRenderer);
    const poses = shader.uniforms.gaitPoses!.value as THREE.DataTexture;
    const stride = poses.image.width * 4;
    const data = poses.image.data!;
    const idle = data.slice(0, stride);
    for (let i = 0; i < 6; i++) {
      unit.mesh.position.z += 0.18;
      renderer.update(0.05);
    }
    expect(data.slice(0, stride)).not.toEqual(idle);
    expect(data.slice(stride, 2 * stride)).toEqual(idle);
    expect(mesh.customDepthMaterial).toBeDefined();
    expect(mesh.count).toBe(2);
    for (let i = 0; i < 8; i++) renderer.update(0.05);
    expect(data.slice(0, stride)).toEqual(idle);
    renderer.dispose();
  });

  it('trails dust from visible ground vehicles only, without trails from jumps or water', () => {
    const { scene, renderer, addUnit, camera, hiddenByFog, game } = createScene();
    const units = ['sdf_trooper', 'sdf_nova_fighter_asf', 'sdf_centurion_apc'].map(id => addUnit(id));
    const truck = units[2]!;
    let surface = 'water';
    Object.assign(game, { getTerrainAt: () => ({ type: surface }) });
    const move = (dz = 0.7) => {
      for (const unit of units) unit.mesh.position.z += dz;
      renderer.update(0.05);
    };
    const dust = () => scene.getObjectByName('Vehicle dust') as THREE.InstancedMesh | undefined;
    renderer.update(0.05);
    for (let i = 0; i < 4; i++) move();
    surface = 'field';
    move(200);
    hiddenByFog.add(truck.id);
    move();
    hiddenByFog.clear();
    move();
    expect(dust()?.count ?? 0).toBe(0);
    for (let i = 0; i < 4; i++) move();
    expect(dust()!.count).toBeGreaterThan(1);
    camera.position.y = 70;
    move();
    expect(dust()!.visible).toBe(false);
    camera.position.y = 50;
    for (let i = 0; i < 40; i++) move(0);
    expect(dust()!.count).toBe(0);
    renderer.dispose();
    expect(scene.children).toHaveLength(0);
  });

  it('updates existing material maps when the texture tier changes between matches', () => {
    const { scene, renderer, addUnit } = createScene(TEXTURE_MANIFEST_FIXTURE);
    addUnit('sdf_trooper');
    const mesh = scene.children[0] as THREE.InstancedMesh<THREE.BufferGeometry, THREE.MeshLambertMaterial>;
    const oldTexture = mesh.material.map!;
    const dispose = vi.spyOn(oldTexture, 'dispose');

    renderer.setTextureTier('high');

    expect(mesh.material.map?.userData).toMatchObject({ resolvedTier: 'high' });
    expect(dispose).toHaveBeenCalledTimes(1);
    renderer.dispose();
  });

  it('batches matching models across teams and gives infantry transports a different silhouette', () => {
    const { scene, renderer, addUnit } = createScene();
    addUnit('sdf_trooper');
    addUnit('sdf_trooper_mech', 'INF', 'enemy', 'enemy');
    addUnit('sdf_centurion_apc');
    renderer.update();

    expect(renderer.getStats()).toMatchObject({ groupCount: 2, totalUnits: 3 });
    const meshes = scene.children as THREE.InstancedMesh[];
    expect(meshes.map(mesh => mesh.count)).toEqual([2, 1]);
    expect(meshes[0]!.geometry).not.toBe(meshes[1]!.geometry);
    const friendly = new THREE.Color();
    const enemy = new THREE.Color();
    meshes[0]!.getColorAt(0, friendly);
    meshes[0]!.getColorAt(1, enemy);
    expect(friendly.getHexString()).toBe(tacticalInks.player.slice(1));
    expect(enemy.getHexString()).toBe(tacticalInks.enemy.slice(1));
    expect(friendly.equals(enemy)).toBe(false);
    expect(getUnitMaterial('player', 'player').color.getHex()).toBe(friendly.getHex());
    expect(getUnitMaterial('player', 'cpu').color.getHexString()).toBe(tacticalInks.ally.slice(1));
    expect(getUnitMaterial('enemy', 'enemy').color.getHex()).toBe(enemy.getHex());
    renderer.dispose();
  });

  it('keeps the detailed model at the unit transform until tactical view takes over', () => {
    const { scene, renderer, camera, hiddenByFog, addUnit } = createScene();
    const unit = addUnit('sdf_scout_walker', 'REC');
    renderer.update();

    const body = scene.children[0] as THREE.InstancedMesh;
    const transform = new THREE.Matrix4();
    body.getMatrixAt(0, transform);
    unit.mesh.updateMatrix();
    expect(body.visible).toBe(true);
    expect(body.count).toBe(1);
    expect(body.castShadow && body.receiveShadow).toBe(true);
    expect(transform.elements).toEqual(unit.mesh.matrix.elements.map(Math.fround));
    unit.mesh.position.x += 250;
    renderer.update();
    expect(body.boundingSphere?.center.x).toBe(unit.mesh.position.x);
    hiddenByFog.add(unit.id);
    renderer.update();
    expect(body.count).toBe(0);
    hiddenByFog.delete(unit.id);
    unit.mesh.visible = false;
    renderer.update();
    expect(body.count).toBe(0);
    unit.mesh.visible = true;
    camera.position.y = 61;
    renderer.update();
    expect(body.visible).toBe(false);
    renderer.unregisterUnit(unit);
    expect(scene.children).toHaveLength(0);
    renderer.dispose();
  });

  it('grows a shared batch to fit every unit and keeps instances after removals', () => {
    const { scene, renderer, addUnit } = createScene();
    const first = addUnit('sdf_trooper');
    for (let index = 0; index < 205; index++) addUnit('sdf_trooper');
    renderer.unregisterUnit(first);
    renderer.update();

    expect(scene.children).toHaveLength(1);
    const body = scene.children[0] as THREE.InstancedMesh;
    expect(body.count).toBe(205);
    expect(body.instanceMatrix.count).toBeGreaterThanOrEqual(body.count);
    renderer.dispose();
    expect(scene.children).toHaveLength(0);
  });
});
