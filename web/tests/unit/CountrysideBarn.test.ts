import * as THREE from 'three';
import { describe, expect, it } from 'vitest';
import type { Building } from '../../src/data/types';
import { createCountrysideBarnRenderer } from '../../src/game/map/countryside/barn';

describe('countryside barn', () => {
  it('keeps the surveyed footprint and builds a pitched equipment barn facing the yard', () => {
    const resources = { materials: new Set<THREE.Material>(), textures: new Set<THREE.Texture>() };
    const renderBarn = createCountrysideBarnRenderer(resources);
    const barn: Building = {
      x: 15, z: -10, width: 15, depth: 19, height: 7, type: 'factory', subtype: 'barn',
      garrisonCapacity: 8, rotation: 0.75,
    };

    const mesh = renderBarn(barn, () => 3.5);
    expect(mesh.userData.building).toBe(barn);
    expect(mesh.position.toArray()).toEqual([barn.x, 3.5, barn.z]);
    expect(mesh.rotation.y).toBe(barn.rotation);
    const walls = mesh.getObjectByName('barn-walls') as THREE.Mesh<THREE.BoxGeometry>;
    expect(walls.geometry.parameters.width).toBe(barn.width);
    expect(walls.geometry.parameters.depth).toBe(barn.depth);
    const westRoof = mesh.getObjectByName('barn-roof-west') as THREE.Mesh;
    const eastRoof = mesh.getObjectByName('barn-roof-east') as THREE.Mesh;
    expect(westRoof.rotation.z).toBeGreaterThan(0.15);
    expect(eastRoof.rotation.z).toBeCloseTo(-westRoof.rotation.z);
    expect(mesh.getObjectByName('barn-equipment-door-front')).toBeInstanceOf(THREE.Mesh);
    expect(mesh.getObjectByName('barn-equipment-door-back')).toBeInstanceOf(THREE.Mesh);
    expect(resources.materials.has(westRoof.material as THREE.Material)).toBe(true);
    const second = renderBarn({ ...barn, type: 'house' }, () => 0);
    expect((second.getObjectByName('barn-roof-west') as THREE.Mesh).material).toBe(westRoof.material);
    expect(resources.textures.size).toBe(1);
  });
});
