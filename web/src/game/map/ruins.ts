import * as THREE from 'three';
import { masonry } from './masonry';
import type { GameMap } from '../../data/types';
import { sampleBiomeMeshElevation } from './biomes/biomeGround';
import type { createClearanceGrid } from './biomes/surveyBiomePlanting';
import type { SurfaceResources } from './countryside/types';
import { landscapeRandom } from './countryside/landscape';

interface Foundation { x: number; z: number; radius: number }

/** The surviving arch and its fractured twin share the same masonry and 10-metre opening. */
function arcade(foundry: boolean) {
  const { place, block, merge } = masonry();
  const stone = 0x716054, coal = 0x292420, bronze = 0xb78546;
  for (const side of [-1, 1]) {
    const x = side * 5.4;
    const h = side > 0 ? 10 : 14;
    block(x, h / 2 - 1, 0, 2.3, h + 2, 2.4, stone);
    block(x, 0.6, 0, 3.5, 2, 3.3, coal);
    block(x, 2.1, 0, 3, 1, 3, stone);
    for (const edge of [-1, 1]) {
      block(x + edge * 0.94, h / 2, 0, 0.61, h + 0.5, 2.9, coal);
      place(new THREE.ConeGeometry(0.46, 3.5, 5), x + edge * 0.94, h + 1.75, 1.1, bronze);
    }
    block(x, 8.25, 0, 2.92, 0.54, 3, bronze);
    block(x, h + 0.12, 0, 2.9, 0.32, 2.9, coal);
    place(new THREE.BoxGeometry(0.66, 4.7, 0.14), x, 5.2, 1.24, foundry ? 0xff9129 : 0x201b17, foundry ? 6 : 1);
    // Paired pointed ribs. One is sheared off above the spring line in the ruins.
    const broken = !foundry && side > 0;
    const rib = (reach: number, rise: number, baseX: number, baseY: number) => {
      const geometry = new THREE.BoxGeometry(Math.hypot(reach, rise) + 0.35, 1.35, 1.7);
      geometry.rotateZ(-side * Math.atan2(rise, reach));
      place(geometry, side * (baseX - reach / 2), baseY + rise / 2, 0, stone);
    };
    rib(1.4, 3.25, 5.1, 8.35);
    if (!broken) rib(3.7, 3.25, 3.7, 11.6);
    if (foundry) {
      const stack = side > 0 ? 13.5 : 15.3;
      place(new THREE.CylinderGeometry(0.95, 1.48, stack, 8), x, h + stack / 2, 0, coal);
      for (const t of [0.06, 0.28, 0.85, 1]) {
        const r = 1.62 - t * 0.49;
        place(new THREE.CylinderGeometry(r, r, 0.5, 8), x, h + stack * t, 0, bronze);
      }
      place(new THREE.CylinderGeometry(1, 1, 0.42, 8), x, h + stack - 1.3, 0, 0xff8d23, 5.5);
      place(new THREE.CylinderGeometry(0.8, 0.8, 0.11, 8), x, h + stack + 0.25, 0, 0xff6408, 4.5);
    } else {
      place(new THREE.ConeGeometry(1.42, side > 0 ? 3.8 : 8, 4), x, h + (side > 0 ? 2 : 4), 0, coal);
    }
  }
  if (foundry) {
    block(0, 14.46, 0, 11.5, 1, 1.75, bronze);
    for (const side of [-1, 1]) {
      block(side * 3.1, 15.9, 0, 2.6, 2.4, 1.58, coal);
      block(side * 3.1, 16.8, 0, 2.75, 0.25, 1.9, bronze);
    }
  } else {
    for (let i = 0; i < 11; i++) {
      const side = i % 2 ? 1 : -1;
      const rubble = new THREE.BoxGeometry(1.4 + (i % 4) * 0.33, 0.9, 1.35).rotateZ(i * 1.64);
      place(rubble, side * (3 + Math.sin(i * 1.7) * 1.35), 0.26, Math.cos(i * 2.4) * 3.5, i % 3 ? stone : coal);
    }
  }
  return merge();
}

export function addRuins(
  group: THREE.Group, map: GameMap, sites: Foundation[], resources: SurfaceResources,
  clear: ReturnType<typeof createClearanceGrid>,
) {
  const foundries = map.captureZones.flatMap(zone => {
    if (!zone.objectiveType || zone.width < 28 || zone.height < 28) return [];
    // The arch spans the approach. The centre and flag stay clear.
    const radius = zone.objectiveType === 'radio_tower' ? 10 : 8;
    const offset = Math.min(zone.height * 0.31, 12);
    for (const dz of [offset, -offset]) {
      const z = zone.z + dz;
      for (const dx of [0, 4, -4]) {
        const x = zone.x + dx;
        const span = 5.4 * radius / 8;
        if (!clear(x - span, z, 1.6, false) || !clear(x + span, z, 1.6, false)) continue;
        const grade = Math.abs(sampleBiomeMeshElevation(map, x - span, z) - sampleBiomeMeshElevation(map, x + span, z));
        if (grade < 2.8) return [{ x, z, radius }];
      }
    }
    return [];
  });
  function batch(places: Foundation[], foundry: boolean) {
    if (!places.length) return;
    const stone = new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.94 });
    const mesh = new THREE.InstancedMesh(arcade(foundry), stone, places.length);
    resources.materials.add(stone);
    mesh.name = foundry ? 'objective-foundries' : 'ruined-arches';
    mesh.raycast = () => {};
    mesh.castShadow = mesh.receiveShadow = true;
    const transform = new THREE.Object3D();
    places.forEach(({ x, z, radius }, i) => {
      const yaw = landscapeRandom(map.seed, i, 692);
      transform.position.set(x, sampleBiomeMeshElevation(map, x, z), z);
      transform.rotation.y = foundry ? 0 : (yaw - 0.5) * 2.2;
      transform.scale.set(radius / 8, foundry ? radius / 9 : 0.55 + yaw * 0.84, radius / 8);
      transform.updateMatrix();
      mesh.setMatrixAt(i, transform.matrix);
    });
    group.add(mesh);
  }
  batch(sites, false);
  batch(foundries, true);
}
