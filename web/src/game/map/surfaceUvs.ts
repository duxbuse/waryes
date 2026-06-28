import * as THREE from 'three';

/** World meters covered by one texture tile repeat. */
export const SURFACE_TEXTURE_TILE_SIZE = 8;

/**
 * UVs for strip geometry laid out as consecutive rows of vertices
 * (e.g. road left/right pairs or river width subdivisions).
 */
export function appendMultiRowStripUvs(
  geometry: THREE.BufferGeometry,
  vertsPerRow: number,
  tileSize: number = SURFACE_TEXTURE_TILE_SIZE
): void {
  const positionAttr = geometry.getAttribute('position') as THREE.BufferAttribute | undefined;
  if (!positionAttr || positionAttr.count < vertsPerRow || positionAttr.count % vertsPerRow !== 0) {
    return;
  }

  const rows = positionAttr.count / vertsPerRow;
  const uvs = new Float32Array(positionAttr.count * 2);
  let distance = 0;

  for (let row = 0; row < rows; row++) {
    if (row > 0) {
      let centerX = 0;
      let centerZ = 0;
      let prevCenterX = 0;
      let prevCenterZ = 0;

      for (let w = 0; w < vertsPerRow; w++) {
        const idx = row * vertsPerRow + w;
        const prevIdx = (row - 1) * vertsPerRow + w;
        centerX += positionAttr.getX(idx);
        centerZ += positionAttr.getZ(idx);
        prevCenterX += positionAttr.getX(prevIdx);
        prevCenterZ += positionAttr.getZ(prevIdx);
      }

      centerX /= vertsPerRow;
      centerZ /= vertsPerRow;
      prevCenterX /= vertsPerRow;
      prevCenterZ /= vertsPerRow;
      distance += Math.hypot(centerX - prevCenterX, centerZ - prevCenterZ);
    }

    const u = distance / tileSize;
    for (let w = 0; w < vertsPerRow; w++) {
      const idx = row * vertsPerRow + w;
      const v = vertsPerRow === 1 ? 0.5 : w / (vertsPerRow - 1);
      uvs[idx * 2] = u;
      uvs[idx * 2 + 1] = v;
    }
  }

  geometry.setAttribute('uv', new THREE.BufferAttribute(uvs, 2));
}

/** World-space planar UVs from mesh positions (for terrain chunks and intersection patches). */
export function appendWorldSpaceUvs(
  geometry: THREE.BufferGeometry,
  tileSize: number = SURFACE_TEXTURE_TILE_SIZE,
  offsetX = 0,
  offsetZ = 0
): void {
  const positionAttr = geometry.getAttribute('position') as THREE.BufferAttribute | undefined;
  if (!positionAttr) {
    return;
  }

  const uvs = new Float32Array(positionAttr.count * 2);
  for (let i = 0; i < positionAttr.count; i++) {
    uvs[i * 2] = (positionAttr.getX(i) + offsetX) / tileSize;
    uvs[i * 2 + 1] = (positionAttr.getZ(i) + offsetZ) / tileSize;
  }

  geometry.setAttribute('uv', new THREE.BufferAttribute(uvs, 2));
}
