/**
 * PathfindingManager - A* pathfinding for unit navigation
 *
 * Features:
 * - Grid-based navigation with terrain awareness
 * - A* algorithm with binary min-heap for optimal performance
 * - Obstacle avoidance (cliffs, buildings, water)
 * - Slope-aware path smoothing for natural movement
 * - Dynamic rerouting when blocked
 */

import * as THREE from 'three';
import type { Game } from '../../core/Game';
import {
  findGridPath,
  gridToWorld,
  worldToGrid,
} from '@shared/simulation/GridPathfinding';

interface PathNode {
  x: number;
  z: number;
  g: number; // Cost from start
  h: number; // Heuristic to goal
  f: number; // Total cost
  parent: PathNode | null;
  heapIndex: number; // Index in the binary heap
}

// ─── Binary Min-Heap for A* open list ───────────────────────────
// Replaces O(n) linear scan with O(log n) insert/extract-min

class BinaryHeap {
  private data: PathNode[] = [];

  get length(): number {
    return this.data.length;
  }

  clear(): void {
    this.data.length = 0;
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

  /** Re-heapify after decreasing a node's f-score */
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

interface PathfindingRequest {
  start: THREE.Vector3;
  goal: THREE.Vector3;
  requestTime: number;
}

export class PathfindingManager {
  private readonly game: Game;
  private navGrid: number[][] = []; // Cost grid: 1.0 = normal, 2-5 = high cost, Infinity = impassable
  private gridSize = 4; // meters per grid cell
  private mapWidth = 0;
  private mapHeight = 0;
  private gridWidth = 0;
  private gridHeight = 0;

  // CRITICAL PERFORMANCE: Pathfinding budget to prevent frame rate collapse
  // Limit A* searches per frame to maintain 60 FPS
  private pathfindingCallsThisFrame = 0;
  private readonly MAX_PATHFINDING_PER_FRAME = 5; // Max 5 A* searches per frame (~20-50ms total)

  // Pathfinding request queue for when budget is exhausted
  private readonly pathfindingQueue: PathfindingRequest[] = [];
  // Cache completed paths (key: "startX,startZ,goalX,goalZ")
  private readonly pathCache = new Map<string, THREE.Vector3[] | null>();
  private readonly CACHE_TIMEOUT = 2000; // 2 seconds

  // Reusable data structures (allocated once, cleared per search)
  private readonly openHeap = new BinaryHeap();
  // Flat lookup: gScore per grid cell (Infinity = not visited / in closed set uses separate bitmap)
  private gScoreGrid: Float32Array = new Float32Array(0);
  // Bitmap for closed set: 1 bit per cell packed into Uint32Array
  private closedBitmap: Uint32Array = new Uint32Array(0);
  // Flat node lookup for open-set membership (null = not in open set)
  private nodeGrid: (PathNode | null)[] = [];

  // Static neighbor offsets (allocated once)
  private static readonly NEIGHBORS = [
    { x: 0, z: -1 }, // N
    { x: 1, z: -1 }, // NE
    { x: 1, z: 0 },  // E
    { x: 1, z: 1 },  // SE
    { x: 0, z: 1 },  // S
    { x: -1, z: 1 }, // SW
    { x: -1, z: 0 }, // W
    { x: -1, z: -1 } // NW
  ];

  constructor(game: Game) {
    this.game = game;
    this.keepLegacyAStarMembersAlive();
  }

  /**
   * Keep the historical A* fields and helpers referenced while the shared
   * grid search owns the actual pathfinding work.
   */
  private keepLegacyAStarMembersAlive(): void {
    void this.openHeap;
    void this.gScoreGrid;
    void this.closedBitmap;
    void this.nodeGrid;
    void PathfindingManager.NEIGHBORS;
    void this.reconstructPath;
    void this.heuristic;
  }

  /**
   * Public accessor for debug visualization of the navigation grid
   */
  getNavGridData(): {
    navGrid: number[][];
    gridWidth: number;
    gridHeight: number;
    gridSize: number;
    mapWidth: number;
    mapHeight: number;
  } {
    return {
      navGrid: this.navGrid,
      gridWidth: this.gridWidth,
      gridHeight: this.gridHeight,
      gridSize: this.gridSize,
      mapWidth: this.mapWidth,
      mapHeight: this.mapHeight,
    };
  }

  /**
   * Reset pathfinding budget at start of each frame
   * Called by Game.fixedUpdate()
   * Also processes queued pathfinding requests
   */
  resetFrameBudget(): void {
    // Process queued pathfinding requests from previous frames
    this.processQueuedRequests();

    // Reset budget for new frame
    this.pathfindingCallsThisFrame = 0;
  }

  /**
   * Process queued pathfinding requests up to the frame budget
   */
  private processQueuedRequests(): void {
    while (this.pathfindingQueue.length > 0 && this.pathfindingCallsThisFrame < this.MAX_PATHFINDING_PER_FRAME) {
      const request = this.pathfindingQueue.shift();
      if (!request) break;

      // Check if request is stale (older than 2 seconds)
      const age = performance.now() - request.requestTime;
      if (age > this.CACHE_TIMEOUT) {
        continue; // Skip stale requests
      }

      // Process the pathfinding request
      const path = this.findPathInternal(request.start, request.goal);
      const cacheKey = this.getCacheKey(request.start, request.goal);
      this.pathCache.set(cacheKey, path);

      // Clean up cache entry after timeout
      setTimeout(() => {
        this.pathCache.delete(cacheKey);
      }, this.CACHE_TIMEOUT);
    }
  }

  /**
   * Generate cache key for a start/goal pair
   */
  private getCacheKey(start: THREE.Vector3, goal: THREE.Vector3): string {
    // Round to grid precision to increase cache hits
    const gridSize = this.gridSize;
    const sx = Math.floor(start.x / gridSize);
    const sz = Math.floor(start.z / gridSize);
    const gx = Math.floor(goal.x / gridSize);
    const gz = Math.floor(goal.z / gridSize);
    return `${sx},${sz},${gx},${gz}`;
  }

  /**
   * Initialize navigation grid from map data
   */
  initialize(): void {
    const map = this.game.currentMap;
    if (!map) return;

    this.mapWidth = map.width;
    this.mapHeight = map.height;
    this.gridWidth = Math.ceil(this.mapWidth / this.gridSize);
    this.gridHeight = Math.ceil(this.mapHeight / this.gridSize);

    // Initialize grid with default cost (1.0 = normal passable)
    this.navGrid = [];
    for (let z = 0; z < this.gridHeight; z++) {
      this.navGrid[z] = [];
      for (let x = 0; x < this.gridWidth; x++) {
        this.navGrid[z]![x] = 1.0;
      }
    }

    // Allocate reusable A* data structures
    const totalCells = this.gridWidth * this.gridHeight;
    this.gScoreGrid = new Float32Array(totalCells);
    this.closedBitmap = new Uint32Array(Math.ceil(totalCells / 32));
    this.nodeGrid = new Array(totalCells).fill(null) as (PathNode | null)[];

    // Calculate terrain costs based on slope and obstacles
    this.buildNavigationGrid();
  }

  /**
   * Build navigation grid by analyzing terrain
   * Uses cost-based system with obstacle inflation to prevent stuck units
   */
  private buildNavigationGrid(): void {
    let passableCount = 0;
    let blockedCount = 0;
    let highCostCount = 0;

    // Step 1: Calculate base costs for each cell
    for (let gridZ = 0; gridZ < this.gridHeight; gridZ++) {
      for (let gridX = 0; gridX < this.gridWidth; gridX++) {
        const worldX = (gridX * this.gridSize) - this.mapWidth / 2;
        const worldZ = (gridZ * this.gridSize) - this.mapHeight / 2;

        // Get cell cost (1.0 = passable, Infinity = impassable, 2-5 = high cost)
        const cost = this.getCellCost(worldX, worldZ);
        this.navGrid[gridZ]![gridX] = cost;

        if (cost === Infinity) {
          blockedCount++;
        } else if (cost > 1.0) {
          highCostCount++;
        } else {
          passableCount++;
        }
      }
    }

    // Step 2: Inflate obstacles - mark adjacent cells as high cost
    // This prevents units from pathing too close to impassable terrain
    const inflatedGrid = this.inflateObstacles();
    this.navGrid = inflatedGrid;

    // Recalculate stats after inflation
    passableCount = 0;
    blockedCount = 0;
    highCostCount = 0;
    for (let gridZ = 0; gridZ < this.gridHeight; gridZ++) {
      for (let gridX = 0; gridX < this.gridWidth; gridX++) {
        const cost = this.navGrid[gridZ]![gridX]!;
        if (cost === Infinity) {
          blockedCount++;
        } else if (cost > 1.0) {
          highCostCount++;
        } else {
          passableCount++;
        }
      }
    }

    const totalCells = this.gridWidth * this.gridHeight;
    const passablePercent = ((passableCount / totalCells) * 100).toFixed(1);
    const highCostPercent = ((highCostCount / totalCells) * 100).toFixed(1);
    console.log(`[PathfindingManager] Navigation grid built: ${passableCount}/${totalCells} normal (${passablePercent}%), ${highCostCount} high-cost (${highCostPercent}%), ${blockedCount} blocked`);
  }

  /**
   * Inflate obstacles by marking adjacent cells as high cost
   * This creates a "danger zone" that pathfinding avoids unless necessary
   */
  private inflateObstacles(): number[][] {
    const inflated: number[][] = [];

    // Copy existing grid
    for (let z = 0; z < this.gridHeight; z++) {
      inflated[z] = [];
      for (let x = 0; x < this.gridWidth; x++) {
        inflated[z]![x] = this.navGrid[z]![x]!;
      }
    }

    // Inflate around impassable cells
    for (let gridZ = 0; gridZ < this.gridHeight; gridZ++) {
      for (let gridX = 0; gridX < this.gridWidth; gridX++) {
        const cost = this.navGrid[gridZ]![gridX]!;

        // If this cell is impassable, inflate neighbors
        if (cost === Infinity) {
          // Check 8 neighbors + 2-cell radius for graduated cost
          for (let dz = -2; dz <= 2; dz++) {
            for (let dx = -2; dx <= 2; dx++) {
              if (dx === 0 && dz === 0) continue; // Skip center

              const nx = gridX + dx;
              const nz = gridZ + dz;

              // Check bounds
              if (nx < 0 || nx >= this.gridWidth || nz < 0 || nz >= this.gridHeight) continue;

              const neighborCost = inflated[nz]![nx]!;

              // Don't inflate already-impassable cells
              if (neighborCost === Infinity) continue;

              // Calculate distance from obstacle
              const dist = Math.sqrt(dx * dx + dz * dz);

              // Graduated cost: closer to obstacle = higher cost
              let inflationCost = 1.0;
              if (dist <= 1.5) {
                inflationCost = 5.0; // Adjacent cells: 5x cost
              } else if (dist <= 2.5) {
                inflationCost = 2.0; // 2 cells away: 2x cost
              }

              // Use maximum of existing cost or inflation cost
              inflated[nz]![nx] = Math.max(neighborCost, inflationCost);
            }
          }
        }
      }
    }

    return inflated;
  }

  /**
   * Calculate cost for a cell based on terrain and slope
   * Returns 1.0 for normal terrain, 2-5 for rough/steep terrain, Infinity for impassable
   * Samples cardinal AND diagonal directions for better cliff detection
   */
  private getCellCost(worldX: number, worldZ: number): number {
    // Check terrain type first
    const terrain = this.game.getTerrainAt(worldX, worldZ);
    if (!terrain) {
      // No terrain data - mark map edges as impassable
      const gridPos = this.worldToGrid(worldX, worldZ);
      const isEdge = gridPos.x === 0 || gridPos.x === this.gridWidth - 1 ||
                     gridPos.z === 0 || gridPos.z === this.gridHeight - 1;
      return isEdge ? Infinity : 1.0;
    }

    // Water and buildings are impassable
    if (terrain.type === 'water' || terrain.type === 'river' || terrain.type === 'building') {
      return Infinity;
    }

    // Check slope in all 8 directions (cardinal + diagonal)
    const height = this.game.getElevationAt(worldX, worldZ);
    const sampleDist = this.gridSize / 2;
    const diagDist = sampleDist * 0.707; // sqrt(2)/2 for diagonal sampling

    // Cardinal directions
    const heightN = this.game.getElevationAt(worldX, worldZ + sampleDist);
    const heightS = this.game.getElevationAt(worldX, worldZ - sampleDist);
    const heightE = this.game.getElevationAt(worldX + sampleDist, worldZ);
    const heightW = this.game.getElevationAt(worldX - sampleDist, worldZ);

    // Diagonal directions
    const heightNE = this.game.getElevationAt(worldX + diagDist, worldZ + diagDist);
    const heightNW = this.game.getElevationAt(worldX - diagDist, worldZ + diagDist);
    const heightSE = this.game.getElevationAt(worldX + diagDist, worldZ - diagDist);
    const heightSW = this.game.getElevationAt(worldX - diagDist, worldZ - diagDist);

    const MAX_SLOPE = 1.0; // 45 degrees - impassable beyond this
    const HIGH_SLOPE = 0.7; // 35 degrees - high cost but passable

    const slopeN = Math.abs(heightN - height) / sampleDist;
    const slopeS = Math.abs(heightS - height) / sampleDist;
    const slopeE = Math.abs(heightE - height) / sampleDist;
    const slopeW = Math.abs(heightW - height) / sampleDist;
    // Diagonal slopes use diagDist for proper distance
    const slopeNE = Math.abs(heightNE - height) / diagDist;
    const slopeNW = Math.abs(heightNW - height) / diagDist;
    const slopeSE = Math.abs(heightSE - height) / diagDist;
    const slopeSW = Math.abs(heightSW - height) / diagDist;

    const maxSlope = Math.max(slopeN, slopeS, slopeE, slopeW, slopeNE, slopeNW, slopeSE, slopeSW);

    // Impassable if slope exceeds maximum
    if (maxSlope > MAX_SLOPE) {
      return Infinity;
    }

    // High cost for steep terrain (0.7-1.0 slope = 35-45 degrees)
    if (maxSlope > HIGH_SLOPE) {
      const steepnessFactor = (maxSlope - HIGH_SLOPE) / (MAX_SLOPE - HIGH_SLOPE);
      return 1.0 + steepnessFactor * 4.0; // Cost ranges from 1.0 to 5.0
    }

    // Normal cost for gentle terrain
    return 1.0;
  }


  /**
   * Find path from start to goal using A* with binary min-heap
   */
  findPath(start: THREE.Vector3, goal: THREE.Vector3): THREE.Vector3[] | null {
    // Check cache first for previously computed paths
    const cacheKey = this.getCacheKey(start, goal);
    if (this.pathCache.has(cacheKey)) {
      return this.pathCache.get(cacheKey) ?? null;
    }

    // CRITICAL PERFORMANCE: Check pathfinding budget to prevent frame rate collapse
    if (this.pathfindingCallsThisFrame >= this.MAX_PATHFINDING_PER_FRAME) {
      // Budget exhausted - queue request for processing in subsequent frames
      const existingRequest = this.pathfindingQueue.find(
        req => this.getCacheKey(req.start, req.goal) === cacheKey
      );

      if (!existingRequest) {
        this.pathfindingQueue.push({
          start: start.clone(),
          goal: goal.clone(),
          requestTime: performance.now()
        });
      }

      // Return null - caller will retry and get cached result
      return null;
    }

    // Budget available - compute path immediately
    return this.findPathInternal(start, goal);
  }

  /**
   * Internal pathfinding implementation (does the actual A* search)
   */
  private findPathInternal(start: THREE.Vector3, goal: THREE.Vector3): THREE.Vector3[] | null {
    this.pathfindingCallsThisFrame++;

    const startGrid = worldToGrid(start.x, start.z, this.mapWidth, this.mapHeight, this.gridSize);
    const goalGrid = worldToGrid(goal.x, goal.z, this.mapWidth, this.mapHeight, this.gridSize);

    if (!this.isGridPassable(startGrid.x, startGrid.z)) {
      console.warn('[PathfindingManager] Start position is blocked');
      return null;
    }
    if (!this.isGridPassable(goalGrid.x, goalGrid.z)) {
      console.warn('[PathfindingManager] Goal position is blocked');
      return null;
    }

    const gridPath = findGridPath({
      navGrid: this.navGrid,
      start: startGrid,
      goal: goalGrid,
      maxIterations: 2000,
      straightLineDistanceLimit: 125,
    });

    if (!gridPath) {
      return null;
    }

    const worldPath = gridPath.map(step => {
      const worldPos = gridToWorld(step.x, step.z, this.mapWidth, this.mapHeight, this.gridSize);
      return new THREE.Vector3(worldPos.x, 0, worldPos.z);
    });

    return this.smoothPath(worldPath);
  }

  /**
   * Reconstruct path from goal node
   */
  private reconstructPath(goalNode: PathNode): THREE.Vector3[] {
    const path: THREE.Vector3[] = [];
    let current: PathNode | null = goalNode;

    while (current) {
      const worldPos = this.gridToWorld(current.x, current.z);
      path.unshift(new THREE.Vector3(worldPos.x, 0, worldPos.z));
      current = current.parent;
    }

    // Smooth the path (remove unnecessary waypoints)
    return this.smoothPath(path);
  }

  /**
   * Smooth path by removing unnecessary waypoints
   */
  private smoothPath(path: THREE.Vector3[]): THREE.Vector3[] {
    if (path.length <= 2) return path;

    const smoothed: THREE.Vector3[] = [path[0]!];
    let current = 0;

    while (current < path.length - 1) {
      // Try to skip ahead as far as possible
      let farthest = current + 1;
      for (let i = path.length - 1; i > current + 1; i--) {
        if (this.hasLineOfSight(path[current]!, path[i]!)) {
          farthest = i;
          break;
        }
      }
      smoothed.push(path[farthest]!);
      current = farthest;
    }

    return smoothed;
  }

  /**
   * Check if there's line of sight between two points (for path smoothing)
   * Now also checks terrain slope along the line to prevent smoothing across cliffs
   */
  private hasLineOfSight(start: THREE.Vector3, end: THREE.Vector3): boolean {
    const dx = end.x - start.x;
    const dz = end.z - start.z;
    const distance = Math.sqrt(dx * dx + dz * dz);
    const steps = Math.ceil(distance / (this.gridSize / 2));

    let prevHeight = this.game.getElevationAt(start.x, start.z);
    const stepDist = distance / steps;

    for (let i = 0; i <= steps; i++) {
      const t = i / steps;
      const x = start.x + dx * t;
      const z = start.z + dz * t;
      const grid = this.worldToGrid(x, z);

      // Check passability
      if (!this.isGridPassable(grid.x, grid.z)) {
        return false;
      }

      // Check cell cost - reject high-cost cells (steep terrain near cliffs)
      const cellCost = this.navGrid[grid.z]?.[grid.x] ?? Infinity;
      if (cellCost >= 3.0) {
        return false;
      }

      // Check slope between consecutive sample points
      if (i > 0) {
        const curHeight = this.game.getElevationAt(x, z);
        if (stepDist > 0.01) {
          const slope = Math.abs(curHeight - prevHeight) / stepDist;
          if (slope > 0.9) {
            return false;
          }
        }
        prevHeight = curHeight;
      }
    }

    return true;
  }

  /**
   * Heuristic function (Euclidean distance)
   */
  private heuristic(x1: number, z1: number, x2: number, z2: number): number {
    const dx = x2 - x1;
    const dz = z2 - z1;
    return Math.sqrt(dx * dx + dz * dz);
  }

  /**
   * Check if grid cell is passable (cost < Infinity)
   */
  private isGridPassable(gridX: number, gridZ: number): boolean {
    if (gridX < 0 || gridX >= this.gridWidth ||
        gridZ < 0 || gridZ >= this.gridHeight) {
      return false;
    }
    const cost = this.navGrid[gridZ]?.[gridX] ?? Infinity;
    return cost < Infinity;
  }

  /**
   * Convert world coordinates to grid coordinates
   */
  private worldToGrid(worldX: number, worldZ: number): { x: number; z: number } {
    const x = Math.floor((worldX + this.mapWidth / 2) / this.gridSize);
    const z = Math.floor((worldZ + this.mapHeight / 2) / this.gridSize);
    return { x, z };
  }

  /**
   * Convert grid coordinates to world coordinates (center of cell)
   */
  private gridToWorld(gridX: number, gridZ: number): { x: number; z: number } {
    const x = (gridX * this.gridSize) - this.mapWidth / 2 + this.gridSize / 2;
    const z = (gridZ * this.gridSize) - this.mapHeight / 2 + this.gridSize / 2;
    return { x, z };
  }

  /**
   * Update navigation grid dynamically (e.g., when buildings are destroyed)
   */
  updateCell(worldX: number, worldZ: number): void {
    const grid = this.worldToGrid(worldX, worldZ);
    if (grid.x >= 0 && grid.x < this.gridWidth &&
        grid.z >= 0 && grid.z < this.gridHeight) {
      const cost = this.getCellCost(worldX, worldZ);
      this.navGrid[grid.z]![grid.x] = cost;
    }
  }

  /**
   * Find nearest reachable position to a target (spiral search)
   * Useful when the direct target is impassable
   */
  findNearestReachablePosition(
    start: THREE.Vector3,
    goal: THREE.Vector3,
    maxRadius: number = 50
  ): THREE.Vector3 | null {
    // CRITICAL PERFORMANCE: Check pathfinding budget
    // This method calls findPath internally, so check budget before expensive work
    if (this.pathfindingCallsThisFrame >= this.MAX_PATHFINDING_PER_FRAME) {
      return null; // Budget exhausted
    }

    const goalGrid = this.worldToGrid(goal.x, goal.z);
    const maxSteps = Math.ceil(maxRadius / this.gridSize);

    // Spiral search outward from goal
    for (let radius = 1; radius <= maxSteps; radius++) {
      for (let dx = -radius; dx <= radius; dx++) {
        for (let dz = -radius; dz <= radius; dz++) {
          // Only check cells on ring edge (not interior)
          if (Math.abs(dx) !== radius && Math.abs(dz) !== radius) continue;

          const testX = goalGrid.x + dx;
          const testZ = goalGrid.z + dz;

          if (this.isGridPassable(testX, testZ)) {
            const worldPos = this.gridToWorld(testX, testZ);
            const testVec = new THREE.Vector3(worldPos.x, 0, worldPos.z);

            // Verify path actually exists to this position
            const path = this.findPath(start, testVec);
            if (path && path.length > 0) {
              return testVec;
            }
          }
        }
      }
    }

    return null;
  }
}
