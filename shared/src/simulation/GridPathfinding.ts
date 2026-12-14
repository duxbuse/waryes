/**
 * GridPathfinding - Shared deterministic A* path search.
 *
 * The managers keep ownership of map building and caching, while this module
 * owns the pure grid search and world/grid conversion helpers.
 */

export interface GridCoordinate {
  x: number;
  z: number;
}

export interface GridPathSearchOptions {
  navGrid: readonly (readonly number[])[];
  start: GridCoordinate;
  goal: GridCoordinate;
  maxIterations?: number;
  straightLineDistanceLimit?: number;
  heuristicWeight?: number;
  canTraverse?(from: GridCoordinate, to: GridCoordinate): boolean;
}

interface PathNode {
  x: number;
  z: number;
  g: number;
  h: number;
  f: number;
  parent: PathNode | null;
  heapIndex: number;
}

class BinaryHeap {
  private data: PathNode[] = [];

  get length(): number {
    return this.data.length;
  }

  push(node: PathNode): void {
    node.heapIndex = this.data.length;
    this.data.push(node);
    this.bubbleUp(this.data.length - 1);
  }

  pop(): PathNode | undefined {
    const data = this.data;
    if (data.length === 0) return undefined;

    const top = data[0]!;
    const last = data.pop()!;
    if (data.length > 0) {
      data[0] = last;
      last.heapIndex = 0;
      this.sinkDown(0);
    }

    return top;
  }

  decreaseKey(node: PathNode): void {
    this.bubbleUp(node.heapIndex);
  }

  private bubbleUp(idx: number): void {
    const data = this.data;
    const node = data[idx]!;

    while (idx > 0) {
      const parentIdx = (idx - 1) >> 1;
      const parent = data[parentIdx]!;
      if (node.f >= parent.f) break;
      data[idx] = parent;
      parent.heapIndex = idx;
      idx = parentIdx;
    }

    data[idx] = node;
    node.heapIndex = idx;
  }

  private sinkDown(idx: number): void {
    const data = this.data;
    const length = data.length;
    const node = data[idx]!;

    while (true) {
      const left = 2 * idx + 1;
      const right = 2 * idx + 2;
      let smallest = idx;

      if (left < length && data[left]!.f < data[smallest]!.f) {
        smallest = left;
      }
      if (right < length && data[right]!.f < data[smallest]!.f) {
        smallest = right;
      }
      if (smallest === idx) break;

      const swap = data[smallest]!;
      data[idx] = swap;
      swap.heapIndex = idx;
      idx = smallest;
    }

    data[idx] = node;
    node.heapIndex = idx;
  }
}

const NEIGHBORS: GridCoordinate[] = [
  { x: 0, z: -1 },
  { x: 1, z: -1 },
  { x: 1, z: 0 },
  { x: 1, z: 1 },
  { x: 0, z: 1 },
  { x: -1, z: 1 },
  { x: -1, z: 0 },
  { x: -1, z: -1 },
];

export function worldToGrid(
  worldX: number,
  worldZ: number,
  mapWidth: number,
  mapHeight: number,
  gridSize: number
): GridCoordinate {
  return {
    x: Math.floor((worldX + mapWidth / 2) / gridSize),
    z: Math.floor((worldZ + mapHeight / 2) / gridSize),
  };
}

export function gridToWorld(
  gridX: number,
  gridZ: number,
  mapWidth: number,
  mapHeight: number,
  gridSize: number
): { x: number; z: number } {
  return {
    x: (gridX * gridSize) - mapWidth / 2 + gridSize / 2,
    z: (gridZ * gridSize) - mapHeight / 2 + gridSize / 2,
  };
}

export function findGridPath(options: GridPathSearchOptions): GridCoordinate[] | null {
  const navGrid = options.navGrid;
  const gridHeight = navGrid.length;
  const gridWidth = navGrid[0]?.length ?? 0;

  if (gridWidth === 0 || gridHeight === 0) {
    return null;
  }

  const straightLineLimit = options.straightLineDistanceLimit ?? 125;
  const deltaX = options.goal.x - options.start.x;
  const deltaZ = options.goal.z - options.start.z;
  const straightLineDistance = Math.sqrt(deltaX * deltaX + deltaZ * deltaZ);
  if (straightLineDistance > straightLineLimit) {
    return null;
  }

  if (!isPassable(navGrid, options.start.x, options.start.z, gridWidth, gridHeight)) {
    return null;
  }
  if (!isPassable(navGrid, options.goal.x, options.goal.z, gridWidth, gridHeight)) {
    return null;
  }

  const totalCells = gridWidth * gridHeight;
  const openHeap = new BinaryHeap();
  const gScoreGrid = new Float32Array(totalCells);
  const closedBitmap = new Uint32Array(Math.ceil(totalCells / 32));
  const nodeGrid = new Array<PathNode | null>(totalCells).fill(null);

  gScoreGrid.fill(Infinity);

  const startIdx = options.start.z * gridWidth + options.start.x;
  const weight = options.heuristicWeight ?? 1;
  const estimate = (x: number, z: number) => {
    const dx = Math.abs(x - options.goal.x);
    const dz = Math.abs(z - options.goal.z);
    return weight === 1 ? Math.sqrt(dx * dx + dz * dz) : weight * (Math.max(dx, dz) + 0.414 * Math.min(dx, dz));
  };
  const startNode: PathNode = {
    x: options.start.x,
    z: options.start.z,
    g: 0,
    h: estimate(options.start.x, options.start.z),
    f: 0,
    parent: null,
    heapIndex: 0,
  };
  startNode.f = startNode.g + startNode.h;
  gScoreGrid[startIdx] = 0;
  nodeGrid[startIdx] = startNode;
  openHeap.push(startNode);

  const maxIterations = options.maxIterations ?? 2000;
  let iterations = 0;

  while (openHeap.length > 0 && iterations < maxIterations) {
    iterations++;

    const current = openHeap.pop()!;
    const currentIdx = current.z * gridWidth + current.x;

    if (current.x === options.goal.x && current.z === options.goal.z) {
      return reconstructPath(current);
    }

    closedBitmap[currentIdx >> 5] = closedBitmap[currentIdx >> 5]! | (1 << (currentIdx & 31));

    for (const offset of NEIGHBORS) {
      const nx = current.x + offset.x;
      const nz = current.z + offset.z;

      if (nx < 0 || nx >= gridWidth || nz < 0 || nz >= gridHeight) continue;

      const nIdx = nz * gridWidth + nx;
      if (closedBitmap[nIdx >> 5]! & (1 << (nIdx & 31))) continue;

      const terrainCost = navGrid[nz]?.[nx] ?? Infinity;
      if (terrainCost === Infinity) continue;
      if (options.canTraverse && !options.canTraverse(current, { x: nx, z: nz })) continue;

      const isDiagonal = offset.x !== 0 && offset.z !== 0;
      const moveCost = (isDiagonal ? 1.414 : 1.0) * terrainCost;
      const g = current.g + moveCost;

      if (g >= gScoreGrid[nIdx]!) continue;

      const h = estimate(nx, nz);
      const f = g + h;

      let neighborNode = nodeGrid[nIdx];
      if (neighborNode && gScoreGrid[nIdx]! < Infinity) {
        neighborNode.g = g;
        neighborNode.h = h;
        neighborNode.f = f;
        neighborNode.parent = current;
        gScoreGrid[nIdx] = g;
        openHeap.decreaseKey(neighborNode);
      } else {
        neighborNode = { x: nx, z: nz, g, h, f, parent: current, heapIndex: 0 };
        nodeGrid[nIdx] = neighborNode;
        gScoreGrid[nIdx] = g;
        openHeap.push(neighborNode);
      }
    }
  }

  return null;
}

function reconstructPath(goalNode: PathNode): GridCoordinate[] {
  const path: GridCoordinate[] = [];
  let current: PathNode | null = goalNode;

  while (current) {
    path.unshift({ x: current.x, z: current.z });
    current = current.parent;
  }

  return path;
}

function isPassable(
  navGrid: readonly (readonly number[])[],
  gridX: number,
  gridZ: number,
  gridWidth: number,
  gridHeight: number
): boolean {
  if (gridX < 0 || gridX >= gridWidth || gridZ < 0 || gridZ >= gridHeight) {
    return false;
  }

  const cost = navGrid[gridZ]?.[gridX] ?? Infinity;
  return cost < Infinity;
}
