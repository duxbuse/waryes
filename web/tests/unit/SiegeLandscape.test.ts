import * as THREE from 'three';
import { describe, expect, it, vi } from 'vitest';
import { MapGenerator } from '@shared/maps/generation/MapGenerator';
import { MapRenderer } from '../../src/game/map/MapRenderer';
import { landscapeBackdrop } from '../../src/game/map/landscapeBackdrop';
import { TerrainZoneShader } from '../../src/game/map/TerrainZoneShader';

describe('siege landscape', () => {
  it('uses muted steel and red pigments for the two deployment hatches', () => {
    const shader = new TerrainZoneShader();
    const bounds = { minX: 1, minZ: 2, maxX: 3, maxZ: 4 };
    shader.setDeploymentZones([{ ...bounds, team: 'player' }, { ...bounds, team: 'enemy' }]);
    const material = new THREE.MeshStandardMaterial();
    shader.applyToMaterial(material);
    const uniforms: Record<string, THREE.IUniform> = {};
    material.onBeforeCompile({ uniforms, vertexShader: '', fragmentShader: '' } as never, {} as THREE.WebGLRenderer);
    const [r, g, b, enemyR, enemyG] = uniforms.deploymentZoneColors!.value;
    expect(r).toBeGreaterThan(0.25);
    expect(b).toBeGreaterThan(g);
    expect(b).toBeLessThan(0.96);
    expect(enemyR).toBeGreaterThan(enemyG);
    expect(enemyR).toBeLessThan(0.96);
    shader.dispose();
    material.dispose();
  });
  it('maintains a warm charcoal horizon even in a green biome', () => {
    const texture = landscapeBackdrop({ biome: 'rainforest', seed: 42 });
    const values = texture.image.data as Uint8Array;
    const mean = (channel: number) => values.filter((_, i) => i % 4 === channel)
      .reduce((sum, v) => sum + v, 0) / (values.length / 4);
    expect(mean(0)).toBeGreaterThan(mean(1) * 1.12);
    expect(mean(0)).toBeLessThan(70);
    texture.dispose();
  });
  it('places scorched ground outside objectives and deployment and animates all fires in one passive draw', () => {
    const map = new MapGenerator(42, 'small').generate();
    const renderer = new MapRenderer(new THREE.Scene(), map.biome);
    try {
      renderer.render(map);
      const group = renderer.getMapGroup();
      const fires = group.getObjectByName('burning-ground') as THREE.InstancedMesh<THREE.BufferGeometry, THREE.ShaderMaterial>;
      expect(fires).toBeInstanceOf(THREE.InstancedMesh);
      expect(fires.count).toBeGreaterThanOrEqual(3);
      expect(fires.count).toBeLessThanOrEqual(8);
      const matrix = new THREE.Matrix4();
      for (let i = 0; i < fires.count; i++) {
        fires.getMatrixAt(i, matrix);
        const { x, z } = new THREE.Vector3().setFromMatrixPosition(matrix);
        expect(map.captureZones.some(zone => Math.abs(x-zone.x) < zone.width/2 && Math.abs(z-zone.z) < zone.height/2)).toBe(false);
        expect(map.deploymentZones.some(zone => x > zone.minX && x < zone.maxX && z > zone.minZ && z < zone.maxZ)).toBe(false);
        expect(new THREE.Raycaster(new THREE.Vector3(x, 100, z), new THREE.Vector3(0, -1, 0)).intersectObject(fires)).toEqual([]);
      }
      const clock = fires.material.uniforms.time!;
      renderer.update(0.25);
      expect(clock.value).toBeCloseTo(0.25);
      const cleanup = vi.spyOn(fires.material, 'dispose');
      const noise = vi.spyOn(fires.material.uniforms.soot!.value, 'dispose');
      const placement = [...fires.instanceMatrix.array];
      renderer.render(map);
      expect(cleanup).toHaveBeenCalledOnce();
      expect(noise).toHaveBeenCalledOnce();
      const again = group.getObjectByName('burning-ground') as THREE.InstancedMesh;
      expect([...again.instanceMatrix.array]).toEqual(placement);
    } finally { renderer.dispose(); }
  });

  it('batches iron bridge spires and places them on railings with a clear central passage', () => {
    const map = new MapGenerator(42, 'small').generate();
    const renderer = new MapRenderer(new THREE.Scene(), map.biome);
    try {
      renderer.render(map);
      const spires = renderer.getMapGroup().getObjectByName('iron-bridge-spires') as THREE.InstancedMesh;
      expect(spires).toBeInstanceOf(THREE.InstancedMesh);
      expect(spires.count).toBeGreaterThan(1);
      const matrix = new THREE.Matrix4();
      for (let i = 0; i < spires.count; i++) {
        spires.getMatrixAt(i, matrix);
        const { x, z } = new THREE.Vector3().setFromMatrixPosition(matrix);
        expect(map.bridges.some(bridge => {
          const dx = x - bridge.x;
          const dz = z - bridge.z;
          const along = Math.cos(bridge.angle) * dx + Math.sin(bridge.angle) * dz;
          const side = Math.abs(Math.cos(bridge.angle) * dz - Math.sin(bridge.angle) * dx);
          return Math.abs(along) <= bridge.length / 2 && Math.abs(side - bridge.width / 2) < 0.25;
        })).toBe(true);
      }
    } finally { renderer.dispose(); }
  });

  it('keeps the nave, buttresses and towers inside the existing church footprint', () => {
    const map = new MapGenerator(42, 'small').generate();
    const renderer = new MapRenderer(new THREE.Scene(), map.biome);
    try {
      renderer.render(map);
      const nave = renderer.getMapGroup().getObjectByName('abbey-nave') as THREE.Mesh;
      expect(nave).toBeInstanceOf(THREE.Mesh);
      const building = nave.parent!.userData['building'];
      expect(building.type).toBe('church');
      nave.geometry.computeBoundingBox();
      const bounds = nave.geometry.boundingBox!;
      expect(bounds.max.y).toBeGreaterThan(building.height * 1.65);
      expect(Math.max(bounds.max.x, -bounds.min.x)).toBeLessThanOrEqual(building.width / 2 + 0.01);
      expect(Math.max(bounds.max.z, -bounds.min.z)).toBeLessThanOrEqual(building.depth / 2 + 0.01);
      const trees = renderer.getMapGroup().getObjectByName('charred-trees') as THREE.InstancedMesh;
      expect(trees).toBeInstanceOf(THREE.InstancedMesh);
      expect(trees.count).toBeGreaterThan(5);
      const ruins = renderer.getMapGroup().getObjectByName('ruined-arches') as THREE.InstancedMesh;
      expect(ruins).toBeInstanceOf(THREE.InstancedMesh);
      expect(ruins.count).toBeGreaterThan(3);
      const chimneys = renderer.getMapGroup().getObjectByName('objective-foundries') as THREE.InstancedMesh;
      expect(chimneys.count).toBe(3);
      const matrix = new THREE.Matrix4();
      map.captureZones.forEach((zone, index) => {
        chimneys.getMatrixAt(index, matrix);
        const { x, z } = new THREE.Vector3().setFromMatrixPosition(matrix);
        expect(Math.abs(x - zone.x)).toBeLessThan(zone.width / 2);
        expect(Math.abs(z - zone.z)).toBeLessThan(zone.height / 2);
        expect(new THREE.Raycaster(new THREE.Vector3(x, 100, z), new THREE.Vector3(0, -1, 0)).intersectObject(chimneys)).toEqual([]);
      });
      // The rendered arch can straddle an approach, but neither pier can be in a river.
      const middle = map.captureZones[1]!;
      map.waterBodies.push({
        id: 'flood', type: 'river', width: 50,
        points: [{ x: middle.x - 15, z: middle.z }, { x: middle.x + 15, z: middle.z }],
      });
      renderer.render(map);
      const dry = renderer.getMapGroup().getObjectByName('objective-foundries') as THREE.InstancedMesh;
      expect(dry.count).toBe(2);
    } finally { renderer.dispose(); }
  });
});
