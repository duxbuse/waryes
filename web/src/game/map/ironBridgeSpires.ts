import * as THREE from 'three';
import { masonry } from './masonry';
import type { Bridge } from '../../data/types';
import type { SurfaceResources } from './countryside/types';

/** Faceted masonry, iron ribs, bronze caps and recessed amber vents on one shared pier. */
function pierGeometry() {
  const { place, merge } = masonry();
  function tint(part: THREE.BufferGeometry, hex: number, light = 1) {
    place(part, 0, 0, 0, hex, light);
  }
  function tier(base: number, top: number, bottom: number, height: number, hex: number, light = 1) {
    tint(new THREE.CylinderGeometry(top, base, height, 6).translate(0, bottom + height / 2, 0), hex, light);
  }
  tier(1.86, 1.38, -2.2, 3.6, 0x544d47);
  tier(1.49, 1.49, 1.4, 0.42, 0xa38656);
  tier(1.32, 1.0, 1.82, 4.46, 0x383533);
  tier(1.28, 1.48, 6.28, 0.48, 0x9b7746);
  tier(0.84, 0.84, 6.76, 2.1, 0xff7629, 11);
  for (let side = 0; side < 6; side++) {
    const angle = side * Math.PI / 3;
    tint(new THREE.BoxGeometry(0.38, 7.1, 0.54).translate(0, 5.37, 1.07).rotateY(angle), 0x242121);
    tint(new THREE.ConeGeometry(0.32, 2.4, 4).translate(0, 10.12, 1.07).rotateY(angle), 0x44372c);
  }
  tier(1.52, 1.52, 8.86, 0.34, 0x9e8052);
  tier(1.39, 0.29, 9.2, 3.3, 0x3b3432);
  tier(0.38, 0, 12.5, 2.6, 0xba8b4e);
  return merge();
}

export function addBridgeSpires(
  group: THREE.Group, bridges: Bridge[], elevations: (bridge: Bridge) => readonly [number, number],
  resources: SurfaceResources,
) {
  const spans = bridges.filter(bridge => bridge.length >= 26 && bridge.width >= 7);
  if (!spans.length) return;
  const material = new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.85 });
  resources.materials.add(material);
  const spires = new THREE.InstancedMesh(pierGeometry(), material, spans.length * 4);
  spires.name = 'iron-bridge-spires';
  spires.castShadow = true;
  spires.receiveShadow = true;
  spires.raycast = () => {};
  const matrix = new THREE.Matrix4();
  let i = 0;
  for (const bridge of spans) {
    const { x, z, width, length, angle } = bridge;
    const dx = Math.cos(angle);
    const dz = Math.sin(angle);
    const [start, end] = elevations(bridge);
    const scale = THREE.MathUtils.clamp(width / 11, 0.58, 1.25);
    matrix.makeScale(scale, scale * 1.35, scale);
    for (const k of [-1, 1]) {
      const along = k * (length / 2 - 3);
      const y = THREE.MathUtils.lerp(start, end, 0.5 + along / length);
      for (const side of [-width / 2, width / 2]) {
        matrix.setPosition(x + dx * along - dz * side, y, z + dz * along + dx * side);
        spires.setMatrixAt(i++, matrix);
      }
    }
  }
  group.add(spires);
}
