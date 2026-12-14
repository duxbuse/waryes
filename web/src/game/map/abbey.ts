import * as THREE from 'three';
import { masonry } from './masonry';
import type { Building } from '../../data/types';
import type { SurfaceResources } from './countryside/types';

/** Gothic masonry is combined in building space so the existing building LOD and picking stay intact. */
export function addAbbey(group: THREE.Group, building: Building, resources: SurfaceResources) {
  const { place, block, merge } = masonry();
  const stone = 0x51463e, slate = 0x241f1d, lead = 0x302c2b, brass = 0xb88d50;
  function pinnacle(x: number, z: number, base: number, height: number, radius: number) {
    place(new THREE.CylinderGeometry(radius, radius, 0.45, 6), x, base, z, brass);
    place(new THREE.ConeGeometry(radius, height, 6), x, base + height / 2, z, slate);
    place(new THREE.ConeGeometry(radius * 0.23, height * 0.42, 4), x, base + height, z, brass);
  }

  // Work in a reference footprint of 16 by 24 metres. Collapse one end of the roof to expose its ribs.
  block(0, 13.1, 0, 15.9, 0.4, 24, slate);
  for (const side of [-1, 1]) {
    block(side * 7.35, 13.45, 0, 1.3, 0.68, 24, stone);
    for (let bay = 0; bay < 6; bay++) {
      const z = -10 + 4 * bay;
      if (bay > 0 && !(side > 0 && bay === 1)) {
        place(new THREE.BoxGeometry(8.6, 0.5, 3.95).rotateZ(-side * 0.65), side * 3.5, 16.02, z, lead);
      } else {
        block(side * 2.7, 13.5, z, 4.9, 0.4, 3.4, 0xff5307, 2);
      }
      place(new THREE.BoxGeometry(8.7, 0.6, 0.43).rotateZ(-side * 0.65), side * 3.5, 16.22, z - 1.74, stone);
      const broken = bay === 0 || (side > 0 && bay === 2);
      const h = broken ? 10.8 : 14.7;
      block(side * 7.22, h / 2, z - 1.17, 1.53, h, 1.35, stone);
      block(side * 7.22, h * 0.55, z - 1.17, 1.56, 0.45, 1.52, brass);
      if (!broken) pinnacle(side * 7.22, z - 1.17, h, 5.3, 0.76);
      // Recessed, warm lancets in black reveals.
      block(side * 6.81, 7, z + 0.78, 0.15, 9, 1.8, slate);
      for (const offset of [0.45, 1.12]) {
        block(side * 6.92, 7.4, z + offset, 0.14, 6.4, 0.4, 0xff8d26, bay % 3 ? 3.6 : 0.33);
      }
    }
    // Unequal surviving west towers frame the entrance.
    const h = side > 0 ? 22 : 17;
    block(side * 4.7, h / 2, 9.5, 4.55, h, 4.93, stone);
    for (const elevation of [4, 13, h]) block(side * 4.7, elevation, 9.5, 4.75, 0.63, 4.98, brass);
    for (const dx of [-1.4, 0, 1.4]) {
      block(side * 4.7 + dx, 9.2, 11.97, 0.62, 6.4, 0.06, 0xff791d, 2.2);
    }
    pinnacle(side * 4.7, 9.5, h, side > 0 ? 10 : 5, 2.22);
  }
  block(0, 5.6, 11.78, 4.66, 11.2, 0.4, 0x181513);
  for (let i = -2; i <= 2; i++) block(i * 0.91, 5.5, 11.96, 0.23, 11, 0.08, brass);
  pinnacle(0, 0, 18.9, 9.8, 1.8);

  const geometry = merge();
  geometry.scale(building.width / 16, Math.max(building.height / 13, Math.min(building.width, building.depth) / 20), building.depth / 24);
  const material = new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.93 });
  resources.materials.add(material);
  const model = new THREE.Mesh(geometry, material);
  model.name = 'abbey-nave';
  model.castShadow = model.receiveShadow = true;
  group.add(model);
}
