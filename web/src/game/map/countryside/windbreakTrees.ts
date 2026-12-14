import * as THREE from 'three';
import type { Countryside, TerrainSampler } from './types';

const windbreakGreens = [0x405a42, 0x4a603f, 0x536447, 0x435a3a, 0x4d603f];
const trunkEmbed = 0.16;

function sample(x: number, z: number, salt: number) {
  const value = Math.sin(x * 13.721 + z * 78.233 + salt * 113.29) * 43758.5453;
  return value - Math.floor(value);
}

function createCrownGeometry() {
  const geometry = new THREE.IcosahedronGeometry(1, 1);
  const points = geometry.getAttribute('position');
  const tints = new Float32Array(points.count * 3);
  for (let i = 0; i < points.count; i++) {
    const x = points.getX(i);
    const y = points.getY(i);
    const z = points.getZ(i);
    const tint = 0.82 + 0.10 * y + 0.13 * sample(x, z, y);
    tints.fill(tint, i * 3, i * 3 + 3);
  }
  geometry.setAttribute('color', new THREE.BufferAttribute(tints, 3));
  return geometry;
}

export function renderWindbreakTrees(group: THREE.Group, windbreaks: Countryside['windbreaks'], groundAt: TerrainSampler, materials: Set<THREE.Material>): void {
  const treeCount = windbreaks.reduce((count, row) => count + row.trees.length, 0);
  if (!treeCount) return;

  const windbreakGroup = new THREE.Group();
  windbreakGroup.name = 'countryside-windbreaks';
  const barkMaterial = new THREE.MeshStandardMaterial({ roughness: 1 });
  const canopyMaterial = new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 1 });
  materials.add(barkMaterial).add(canopyMaterial);
  const trunks = new THREE.InstancedMesh(
    new THREE.CylinderGeometry(0.52, 1, 1, 7),
    barkMaterial, treeCount * 3,
  );
  const crowns = new THREE.InstancedMesh(
    createCrownGeometry(), canopyMaterial, treeCount * 4,
  );
  trunks.name = 'windbreak-trunks';
  crowns.name = 'windbreak-crowns';
  crowns.castShadow = true;
  crowns.receiveShadow = true;

  const instance = new THREE.Object3D();
  const axis = new THREE.Vector3();
  const vertical = new THREE.Vector3(0, 1, 0);
  const bark = new THREE.Color();
  const foliage = new THREE.Color();
  let trunkIndex = 0;
  let crownIndex = 0;

  function addWood(from: THREE.Vector3, to: THREE.Vector3, radius: number) {
    axis.subVectors(to, from);
    instance.position.copy(from).lerp(to, 0.5);
    instance.scale.set(radius, axis.length(), radius);
    instance.quaternion.setFromUnitVectors(vertical, axis.normalize());
    instance.updateMatrix();
    trunks.setMatrixAt(trunkIndex, instance.matrix);
    trunks.setColorAt(trunkIndex++, bark);
  }

  for (const row of windbreaks) {
    const paletteIndex = Math.floor(sample(row.start.x, row.start.z, 1) * windbreakGreens.length);
    for (const { x, z, height, radius } of row.trees) {
      const ground = groundAt(x, z);
      const yaw = sample(x, z, 2) * 2 * Math.PI;
      const dx = Math.cos(yaw);
      const dz = Math.sin(yaw);
      const branchRadius = Math.min(radius * 0.115, height * 0.024);
      bark.setHex(0x63503a).multiplyScalar(0.82 + 0.32 * sample(x, z, 3));

      const center = (along: number, aboveGround: number) => new THREE.Vector3(x + along * radius * dx,
        ground + aboveGround, z + along * radius * dz);
      const side = 0.37 + 0.04 * sample(x, z, 4);
      const lowerCrown = 0.50 + 0.09 * sample(x, z, 5);
      const upperCrown = 0.58 + 0.08 * sample(x, z, 6);
      const apex = 0.80 + 0.045 * sample(x, z, 7);

      addWood(center(0, -trunkEmbed), center(0.07, height * 0.68), branchRadius);
      addWood(center(0.03, height * 0.27), center(side, height * lowerCrown), branchRadius * 0.59);
      addWood(center(0.04, height * 0.33), center(-0.34, height * upperCrown), branchRadius * 0.51);

      const shade = 0.88 + 0.25 * sample(x, z, 8);
      const widthVariation = 0.76 + 0.24 * sample(x, z, 9);
      // A central crown, two forks, and a narrower top make layered silhouettes.
      // For each lobe the horizontal radius plus its offset stays inside the planting envelope.
      const lobes = [
        { offset: 0.03, y: 0.60, width: 0.84, rise: 0.29, shade: 1 },
        { offset: side, y: lowerCrown, width: 1 - side, rise: 0.23, shade: 0.90 },
        { offset: -0.34, y: upperCrown, width: 0.64, rise: 0.21, shade: 1.08 },
        { offset: 0.11, y: apex, width: 0.49, rise: 1 - apex, shade: 1.15 },
      ];
      for (const [index, lobe] of lobes.entries()) {
        instance.position.copy(center(lobe.offset, height * lobe.y));
        instance.scale.set(radius * lobe.width, height * lobe.rise, radius * lobe.width * widthVariation);
        instance.quaternion.setFromAxisAngle(vertical, yaw + index * 0.74);
        instance.updateMatrix();
        foliage.setHex(windbreakGreens[paletteIndex]!).multiplyScalar(shade * lobe.shade);
        crowns.setMatrixAt(crownIndex, instance.matrix);
        crowns.setColorAt(crownIndex++, foliage);
      }
    }
  }

  windbreakGroup.add(trunks, crowns);
  group.add(windbreakGroup);
}
