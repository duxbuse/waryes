import type * as THREE from 'three';

type CellKey = number | string;

// Pack two signed 16-bit cell indices. Keep exceptional coordinates distinct instead of wrapping.
function cellKey(x: number, z: number): CellKey {
  return x >= -32768 && x < 32768 && z >= -32768 && z < 32768
    ? (x << 16) | (z & 0xffff)
    : `${x},${z}`;
}

export class SpatialHashGrid<T extends { position: THREE.Vector3; id: string }> {
  private readonly cells = new Map<CellKey, Set<T>>();
  private readonly entityCells = new Map<string, CellKey>();

  constructor(private readonly cellSize = 50) {}

  private vacate(entity: T, key: CellKey): void {
    const cell = this.cells.get(key);
    if (cell?.delete(entity) && !cell.size) this.cells.delete(key);
  }

  insert(entity: T): void {
    this.update(entity);
  }

  remove(entity: T): void {
    const key = this.entityCells.get(entity.id);
    if (key !== undefined) {
      this.vacate(entity, key);
      this.entityCells.delete(entity.id);
    }
  }

  update(entity: T): void {
    const oldKey = this.entityCells.get(entity.id);
    const { x, z } = entity.position;
    const newKey = cellKey(Math.floor(x / this.cellSize), Math.floor(z / this.cellSize));
    if (oldKey === newKey) return;
    if (oldKey !== undefined) this.vacate(entity, oldKey);
    let cell = this.cells.get(newKey);
    if (!cell) {
      cell = new Set();
      this.cells.set(newKey, cell);
    }
    cell.add(entity);
    this.entityCells.set(entity.id, newKey);
  }

  queryRadius(center: THREE.Vector3, radius: number): T[] {
    const results: T[] = [];
    const radiusSq = radius * radius;

    const minCellX = Math.floor((center.x - radius) / this.cellSize);
    const maxCellX = Math.floor((center.x + radius) / this.cellSize);
    const minCellZ = Math.floor((center.z - radius) / this.cellSize);
    const maxCellZ = Math.floor((center.z + radius) / this.cellSize);

    for (let cx = minCellX; cx <= maxCellX; cx++) {
      for (let cz = minCellZ; cz <= maxCellZ; cz++) {
        const cell = this.cells.get(cellKey(cx, cz));
        if (cell) {
          for (const entity of cell) {
            const dx = entity.position.x - center.x;
            const dz = entity.position.z - center.z;
            if (dx * dx + dz * dz <= radiusSq) {
              results.push(entity);
            }
          }
        }
      }
    }

    return results;
  }

  clear(): void {
    this.cells.clear();
    this.entityCells.clear();
  }
}
