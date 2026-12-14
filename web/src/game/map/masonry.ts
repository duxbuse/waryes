import * as THREE from 'three';
import { mergeGeometries } from 'three/examples/jsm/utils/BufferGeometryUtils.js';

/** Merge a structure's coloured pieces before placing or instancing it. All pieces are indexed. */
export function masonry() {
  const parts: THREE.BufferGeometry[] = [];
  function place(geometry: THREE.BufferGeometry, x: number, y: number, z: number, hex: number, gain = 1) {
    const color = new THREE.Color(hex).multiplyScalar(gain);
    const colors = new Float32Array(geometry.getAttribute('position').count * 3);
    for (let i = 0; i < colors.length; i += 3) color.toArray(colors, i);
    geometry.setAttribute('color', new THREE.BufferAttribute(colors, 3));
    parts.push(geometry.translate(x, y, z));
  }
  function block(x: number, y: number, z: number, w: number, h: number, d: number, hex: number, gain = 1) {
    place(new THREE.BoxGeometry(w, h, d), x, y, z, hex, gain);
  }
  function merge() {
    const geometry = mergeGeometries(parts)!;
    parts.forEach(part => part.dispose());
    return geometry;
  }
  return { place, block, merge };
}
