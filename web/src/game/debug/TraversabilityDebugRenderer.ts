import * as THREE from 'three';
import { getGroundNavigation } from '@shared/simulation/GroundNavigation';
import type { ClientGameContext } from '../../core/ClientGameContext';

const passable = new THREE.Color(0.1, 0.8, 0.2);
const blocked = new THREE.Color(0.9, 0.1, 0.1);

/** Sample the same positions as the shared route search, only when the overlay is requested. */
export class TraversabilityDebugRenderer {
  private mesh: THREE.Mesh<THREE.BufferGeometry, THREE.MeshBasicMaterial> | null = null;

  constructor(
    private readonly game: Pick<ClientGameContext, 'currentMap' | 'getElevationAt'>,
    private readonly scene: THREE.Scene,
  ) {}

  build(): void {
    this.dispose();
    const map = this.game.currentMap;
    const columns = map?.terrain[0]?.length;
    if (!map || !columns) return;

    const navigation = getGroundNavigation(map);
    const cells = columns * map.terrain.length;
    const positions = new THREE.BufferAttribute(new Float32Array(cells * 4 * 3), 3);
    const colors = new THREE.BufferAttribute(new Uint8Array(cells * 4 * 3), 3, true);
    const indices = new Uint32Array(cells * 6);

    const halfWidth = map.width / 2;
    const halfHeight = map.height / 2;
    const vertex = (i: number, x: number, z: number, color: THREE.Color) => {
      positions.setXYZ(i, x, this.game.getElevationAt(x, z) + 0.3, z);
      colors.setXYZ(i, color.r, color.g, color.b);
    };

    for (let row = 0; row < map.terrain.length; row++) {
      const z0 = row * map.cellSize - halfHeight;
      const z1 = Math.min(halfHeight, z0 + map.cellSize);
      for (let column = 0; column < columns; column++) {
        const x0 = column * map.cellSize - halfWidth;
        const x1 = Math.min(halfWidth, x0 + map.cellSize);
        const color = navigation.contains({ x: (x0 + x1) / 2, z: (z0 + z1) / 2 }) ? passable : blocked;
        const cell = row * columns + column;
        const base = cell * 4;
        vertex(base, x0, z0, color);
        vertex(base + 1, x1, z0, color);
        vertex(base + 2, x0, z1, color);
        vertex(base + 3, x1, z1, color);
        indices.set([base, base + 2, base + 1, base + 1, base + 2, base + 3], cell * 6);
      }
    }

    const geometry = new THREE.BufferGeometry();
    geometry.setAttribute('position', positions);
    geometry.setAttribute('color', colors);
    geometry.setIndex(new THREE.BufferAttribute(indices, 1));
    const material = new THREE.MeshBasicMaterial({
      vertexColors: true, transparent: true, opacity: 0.4, depthWrite: false, side: THREE.DoubleSide,
    });
    this.mesh = new THREE.Mesh(geometry, material);
    this.mesh.name = 'traversability-debug';
    this.mesh.renderOrder = 999;
    this.scene.add(this.mesh);
  }

  dispose(): void {
    if (!this.mesh) return;
    this.scene.remove(this.mesh);
    this.mesh.geometry.dispose();
    this.mesh.material.dispose();
    this.mesh = null;
  }
}
