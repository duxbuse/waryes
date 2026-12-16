/**
 * FogOfWarManager - Manages vision and fog of war
 *
 * Features:
 * - Three visibility states: Visible, Explored, Unexplored
 * - Vision radius based on unit Optics stat
 * - Team vision sharing
 * - Real-time fog updates as units move
 * - Hides enemy units outside vision
 *
 * Performance optimizations:
 * - Single Uint8Array fogState grid with O(1) indexed access
 * - Conservative dirty bounds per unit keep texture uploads local
 * - Only processes player units (enemy vision irrelevant for fog overlay)
 * - Differential/crescent updates: only modifies changed cells when units move
 * - Reference counting for shared vision cells (no per-unit Set tracking)
 * - Geometric circle recomputation instead of per-unit index Sets
 */

import type { Game } from '../../core/Game';
import type { Unit } from '../units/Unit';
import * as THREE from 'three';

import { getVisionRadiusForOptics } from '../../data/types';


export enum VisibilityState {
  Unexplored = 0,  // Never seen (black)
  Explored = 1,    // Previously seen (grayed)
  Visible = 2,     // Currently visible (full color)
}

interface FogDirtyBounds {
  minX: number;
  minZ: number;
  maxX: number;
  maxZ: number;
}

export class FogOfWarManager {
  private readonly game: Game;
  private enabled = true;

  // Vision grid dimensions (computed from map in initializeGrids)
  private cellSize = 2; // Resolution of vision grid (meters per cell)
  private _gridWidth = 0;
  private _gridHeight = 0;
  private _gridOffsetX = 0;
  private _gridOffsetZ = 0;

  // Continuous fog state: 0=unexplored, 128=explored, 129-255=visible (smooth edge fade)
  // Renderer copies this directly to its R8 texture (bilinear filtering smooths further)
  private _fogState: Uint8Array | null = null;
  private refCountGrid: Uint8Array | null = null; // How many player units see each cell

  // Smooth edge fade measured in meters so it stays consistent at any grid resolution.
  private readonly FADE_DISTANCE = 16;
  private _fogDirty = true; // Whether renderer needs to re-upload texture
  private _fogDirtyBounds: FogDirtyBounds | null = null;

  // Position + radius tracking for incremental updates (geometric recomputation, no per-unit Sets)
  private lastUnitPositions = new Map<string, THREE.Vector3>();
  private lastUnitRadii = new Map<string, number>(); // cached vision radius per unit

  // CRITICAL PERFORMANCE: Frame budget to prevent frame rate collapse
  private readonly MAX_VISION_UPDATES_PER_FRAME = 8;

  // Reusable set for tracking current unit IDs (avoids per-frame allocation)
  private readonly _currentUnitIds = new Set<string>();

  constructor(game: Game) {
    this.game = game;
  }

  // Public accessors for renderer to copy fog state directly
  get fogState(): Uint8Array | null { return this._fogState; }
  get fogDirty(): boolean { return this._fogDirty; }
  // Half-open grid coordinates. A dirty grid without bounds requires a full upload.
  get fogDirtyBounds(): Readonly<FogDirtyBounds> | null { return this._fogDirtyBounds; }
  get gridWidth(): number { return this._gridWidth; }
  get gridHeight(): number { return this._gridHeight; }
  get gridCellSize(): number { return this.cellSize; }

  clearFogDirty(): void {
    this._fogDirty = false;
    this._fogDirtyBounds = null;
  }

  private markFullFogDirty(): void {
    this._fogDirty = true;
    this._fogDirtyBounds = null;
  }

  private markVisionAreaDirty(x: number, z: number, radiusInCells: number): void {
    const bounds = this._fogDirtyBounds;
    if (this._fogDirty && !bounds) return;

    const radius = radiusInCells * this.cellSize;
    const minX = Math.max(0, Math.floor((x - radius) / this.cellSize) + this._gridOffsetX);
    const minZ = Math.max(0, Math.floor((z - radius) / this.cellSize) + this._gridOffsetZ);
    const maxX = Math.min(this._gridWidth, Math.floor((x + radius) / this.cellSize) + this._gridOffsetX + 1);
    const maxZ = Math.min(this._gridHeight, Math.floor((z + radius) / this.cellSize) + this._gridOffsetZ + 1);

    if (bounds) {
      bounds.minX = Math.min(bounds.minX, minX);
      bounds.minZ = Math.min(bounds.minZ, minZ);
      bounds.maxX = Math.max(bounds.maxX, maxX);
      bounds.maxZ = Math.max(bounds.maxZ, maxZ);
    } else {
      this._fogDirtyBounds = { minX, minZ, maxX, maxZ };
    }
    this._fogDirty = true;
  }

  /**
   * Initialize fog of war
   */
  initialize(): void {
    this.lastUnitPositions.clear();
    this.lastUnitRadii.clear();
    this.markFullFogDirty();
    this.initializeGrids();
  }

  /**
   * Allocate flat array grids based on current map size
   */
  private initializeGrids(): void {
    const map = this.game.currentMap;
    if (!map) return;

    // Fractional cells keep the grid and the full-screen texture aligned on 12.5 km maps.
    this.cellSize = Math.max(2, Math.max(map.width, map.height) / 1000);
    this._gridWidth = Math.ceil(map.width / this.cellSize);
    this._gridHeight = Math.ceil(map.height / this.cellSize);
    this._gridOffsetX = Math.floor(map.width / (2 * this.cellSize));
    this._gridOffsetZ = Math.floor(map.height / (2 * this.cellSize));

    const totalCells = this._gridWidth * this._gridHeight;
    this._fogState = new Uint8Array(totalCells);
    if (map.countryside) this._fogState.fill(128);
    this.refCountGrid = new Uint8Array(totalCells);
  }

  /**
   * Force an immediate fog of war update for all units
   * Used after initialization to reveal areas around already-deployed units
   */
  forceImmediateUpdate(teamFilter?: 'player' | 'enemy'): void {
    if (!this.enabled) return;

    if (!this._fogState) {
      this.initializeGrids();
    }

    const allUnits = teamFilter
      ? this.game.unitManager.getAllUnits(teamFilter)
      : this.game.unitManager.getAllUnits();

    // Clear current vision (keep explored state: clamp visible→explored)
    const fogState = this._fogState!;
    const refGrid = this.refCountGrid!;
    for (let i = 0, len = fogState.length; i < len; i++) {
      if (fogState[i]! > 128) fogState[i] = 128; // visible → explored
    }
    refGrid.fill(0);
    this.lastUnitPositions.clear();
    this.lastUnitRadii.clear();

    for (const unit of allUnits) {
      if (unit.health <= 0) continue;
      if (unit.team !== 'player') continue;

      this.lastUnitPositions.set(unit.id, unit.position.clone());
      this.addFullCircleVision(unit);
    }

    this.updateUnitMeshVisibility();

    // Keep refGrid and lastUnitRadii intact so regular update() can properly
    // clear/rebuild vision. Clearing them caused stationary units to lose
    // vision when other units moved.

    this.markFullFogDirty();
    console.log('FOW: Forced immediate update for', allUnits.length, 'units', teamFilter ? `(${teamFilter} only)` : '');
  }

  /**
   * Update fog of war based on unit positions
   */
  update(_dt: number): void {
    if (!this.enabled) return;
    if (!this._fogState) return;


    const current = this._currentUnitIds;
    current.clear();
    let budget = this.MAX_VISION_UPDATES_PER_FRAME;
    for (const unit of this.game.unitManager.getAllUnits('player')) {
      if (unit.health <= 0) continue;
      current.add(unit.id);
      if (!budget) continue;
      const previous = this.lastUnitPositions.get(unit.id);
      if (previous && Math.floor(previous.x / this.cellSize) === Math.floor(unit.position.x / this.cellSize)
        && Math.floor(previous.z / this.cellSize) === Math.floor(unit.position.z / this.cellSize)) continue;

      // Record positions only once their vision has actually been applied.
      if (!previous) {
        this.addFullCircleVision(unit);
        this.lastUnitPositions.set(unit.id, unit.position.clone());
      } else {
        const distance = Math.hypot(previous.x - unit.position.x, previous.z - unit.position.z);
        if (distance < this.cellSize * 3) {
          this.updateVisionDifferential(unit, previous);
        } else {
          this.clearVisionForUnit(unit.id);
          this.addFullCircleVision(unit);
        }
        previous.copy(unit.position);
      }
      budget--;
    }

    for (const id of this.lastUnitPositions.keys()) {
      if (current.has(id)) continue;
      this.clearVisionForUnit(id);
      this.lastUnitPositions.delete(id);
      this.lastUnitRadii.delete(id);
    }
    this.updateUnitMeshVisibility();
  }

  /**
   * Differential crescent update - only modifies cells that changed between old and new circles
   * Uses geometric circle checks with smooth edge fade values
   */
  private updateVisionDifferential(unit: Unit, oldPos: THREE.Vector3): void {
    const fogState = this._fogState!;
    const refGrid = this.refCountGrid!;

    const visionRadius = this.getVisionRadius(unit);
    this.lastUnitRadii.set(unit.id, visionRadius);
    const newX = unit.position.x;
    const newZ = unit.position.z;
    const oldX = oldPos.x;
    const oldZ = oldPos.z;

    const radiusSq = visionRadius * visionRadius;
    const cellSize = this.cellSize;
    const cellRadius = Math.ceil(visionRadius / cellSize);

    // Precompute fade zone boundaries
    const fadeWidth = this.FADE_DISTANCE;
    const fadeStart = Math.max(0, visionRadius - fadeWidth);
    const fadeStartSq = fadeStart * fadeStart;
    const fadeRangeSq = radiusSq - fadeStartSq;

    // Match the grid used by the initial circle. Even a short move can cross a 125 m cell boundary.
    const moveDistX = (Math.floor(newX / cellSize) - Math.floor(oldX / cellSize)) * cellSize;
    const moveDistZ = (Math.floor(newZ / cellSize) - Math.floor(oldZ / cellSize)) * cellSize;
    const moveDist = Math.sqrt(moveDistX * moveDistX + moveDistZ * moveDistZ);
    const expandCells = Math.ceil(moveDist / cellSize) + 1;
    const searchRadius = cellRadius + expandCells;

    const gridWidth = this._gridWidth;
    const gridHeight = this._gridHeight;
    const offsetX = this._gridOffsetX;
    const offsetZ = this._gridOffsetZ;
    let dirty = false;

    for (let dx = -searchRadius; dx <= searchRadius; dx++) {
      const worldX = newX + dx * cellSize;
      for (let dz = -searchRadius; dz <= searchRadius; dz++) {
        const worldZ = newZ + dz * cellSize;

        const dxNew = worldX - newX;
        const dzNew = worldZ - newZ;
        const newDistSq = dxNew * dxNew + dzNew * dzNew;
        const dxOld = dxNew + moveDistX;
        const dzOld = dzNew + moveDistZ;
        const oldDistSq = dxOld * dxOld + dzOld * dzOld;

        const inNew = newDistSq <= radiusSq;
        const inOld = oldDistSq <= radiusSq;

        if (inNew === inOld) continue;

        const gx = Math.floor(worldX / cellSize) + offsetX;
        const gz = Math.floor(worldZ / cellSize) + offsetZ;
        if (gx < 0 || gx >= gridWidth || gz < 0 || gz >= gridHeight) continue;
        const idx = gz * gridWidth + gx;

        if (inNew) {
          // Cell entered vision: increment ref count + compute smooth edge value
          refGrid[idx] = refGrid[idx]! + 1;

          let value: number;
          if (newDistSq <= fadeStartSq) {
            value = 255;
          } else {
            const t = (newDistSq - fadeStartSq) / fadeRangeSq;
            value = 255 - ((t * 126) | 0);
          }

          if (value > fogState[idx]!) {
            fogState[idx] = value;
            dirty = true;
          }
        } else {
          // Cell left vision: decrement ref count
          const count = refGrid[idx]!;
          if (count <= 1) {
            refGrid[idx] = 0;
            if (fogState[idx]! > 128) {
              fogState[idx] = 128; // visible → explored
              dirty = true;
            }
          } else {
            refGrid[idx] = count - 1;
          }
        }
      }
    }

    if (dirty) this.markVisionAreaDirty(newX, newZ, searchRadius);
  }

  /**
   * Add full circle vision for a new unit (no LOS, simple circle)
   * Uses scanline rasterization with smooth edge fade (no per-unit Set tracking)
   */
  private addFullCircleVision(unit: Unit): void {
    const fogState = this._fogState!;
    const refGrid = this.refCountGrid!;

    const visionRadius = this.getVisionRadius(unit);
    this.lastUnitRadii.set(unit.id, visionRadius);
    const unitX = unit.position.x;
    const unitZ = unit.position.z;

    const radiusSq = visionRadius * visionRadius;
    const cellSize = this.cellSize;
    const cellRadius = Math.ceil(visionRadius / cellSize);

    // Precompute fade zone boundaries (squared, avoids sqrt in inner loop)
    const fadeWidth = this.FADE_DISTANCE;
    const fadeStart = Math.max(0, visionRadius - fadeWidth);
    const fadeStartSq = fadeStart * fadeStart;
    const fadeRangeSq = radiusSq - fadeStartSq; // > 0 since fadeStart < visionRadius

    const gridWidth = this._gridWidth;
    const gridHeight = this._gridHeight;
    const offsetX = this._gridOffsetX;
    const offsetZ = this._gridOffsetZ;
    let dirty = false;

    for (let dx = -cellRadius; dx <= cellRadius; dx++) {
      const worldX = unitX + dx * cellSize;
      // Scanline optimization: compute max dz for this row
      const dxWorld = dx * cellSize;
      const dxWorldSq = dxWorld * dxWorld;
      const remainingSq = radiusSq - dxWorldSq;
      if (remainingSq < 0) continue;
      const maxDz = Math.floor(Math.sqrt(remainingSq) / cellSize);

      for (let dz = -maxDz; dz <= maxDz; dz++) {
        const worldZ = unitZ + dz * cellSize;
        const gx = Math.floor(worldX / cellSize) + offsetX;
        const gz = Math.floor(worldZ / cellSize) + offsetZ;
        if (gx < 0 || gx >= gridWidth || gz < 0 || gz >= gridHeight) continue;
        const idx = gz * gridWidth + gx;

        refGrid[idx] = refGrid[idx]! + 1;

        // Compute continuous visibility value with smooth edge fade
        const dzWorld = dz * cellSize;
        const distSq = dxWorldSq + dzWorld * dzWorld;
        let value: number;
        if (distSq <= fadeStartSq) {
          value = 255; // fully visible (inside solid core)
        } else {
          // Squared-distance interpolation: 255→129 across fade zone (no sqrt needed)
          const t = (distSq - fadeStartSq) / fadeRangeSq;
          value = 255 - ((t * 126) | 0); // 255 at fadeStart, 129 at radius edge
        }

        // Take max so overlapping vision doesn't lower visibility
        if (value > fogState[idx]!) {
          fogState[idx] = value;
          dirty = true;
        }
      }
    }

    if (dirty) this.markVisionAreaDirty(unitX, unitZ, cellRadius);
  }

  /**
   * Clear vision cells for a specific unit using geometric circle recomputation
   * Instead of tracking indices in a Set, re-iterates the old circle from stored position + radius
   */
  private clearVisionForUnit(unitId: string): void {
    const fogState = this._fogState;
    const refGrid = this.refCountGrid;
    if (!fogState || !refGrid) return;

    const lastPos = this.lastUnitPositions.get(unitId);
    const lastRadius = this.lastUnitRadii.get(unitId);
    if (!lastPos || lastRadius === undefined) return;

    const unitX = lastPos.x;
    const unitZ = lastPos.z;
    const radiusSq = lastRadius * lastRadius;
    const cellSize = this.cellSize;
    const cellRadius = Math.ceil(lastRadius / cellSize);

    const gridWidth = this._gridWidth;
    const gridHeight = this._gridHeight;
    const offsetX = this._gridOffsetX;
    const offsetZ = this._gridOffsetZ;
    let dirty = false;

    // Recompute circle via scanline (same as addFullCircleVision)
    for (let dx = -cellRadius; dx <= cellRadius; dx++) {
      const worldX = unitX + dx * cellSize;
      const dxWorld = dx * cellSize;
      const remainingSq = radiusSq - dxWorld * dxWorld;
      if (remainingSq < 0) continue;
      const maxDz = Math.floor(Math.sqrt(remainingSq) / cellSize);

      for (let dz = -maxDz; dz <= maxDz; dz++) {
        const worldZ = unitZ + dz * cellSize;
        const gx = Math.floor(worldX / cellSize) + offsetX;
        const gz = Math.floor(worldZ / cellSize) + offsetZ;
        if (gx < 0 || gx >= gridWidth || gz < 0 || gz >= gridHeight) continue;
        const idx = gz * gridWidth + gx;

        const count = refGrid[idx]!;
        if (count <= 1) {
          refGrid[idx] = 0;
          if (fogState[idx]! > 128) {
            fogState[idx] = 128; // visible → explored
            dirty = true;
          }
        } else {
          refGrid[idx] = count - 1;
        }
      }
    }

    if (dirty) this.markVisionAreaDirty(unitX, unitZ, cellRadius);
  }

  private getVisionRadius(unit: Unit): number {
    if (!unit.data) return 50;
    return getVisionRadiusForOptics(unit.data.optics, this.game.currentMap?.size);
  }

  /**
   * Reveal a rectangular area (marks cells as visible + explored)
   * Used to reveal deployment zones during setup phase
   */
  revealArea(minX: number, minZ: number, maxX: number, maxZ: number, _team: string = 'player'): void {
    if (!this._fogState) this.initializeGrids();
    const fogState = this._fogState!;

    const gridWidth = this._gridWidth;
    const gridHeight = this._gridHeight;
    const offsetX = this._gridOffsetX;
    const offsetZ = this._gridOffsetZ;
    const cellSize = this.cellSize;

    for (let x = minX; x <= maxX; x += cellSize) {
      for (let z = minZ; z <= maxZ; z += cellSize) {
        const gx = Math.floor(x / cellSize) + offsetX;
        const gz = Math.floor(z / cellSize) + offsetZ;
        if (gx < 0 || gx >= gridWidth || gz < 0 || gz >= gridHeight) continue;
        fogState[gz * gridWidth + gx] = 255;
      }
    }
    this.markFullFogDirty();
  }

  /**
   * Get visibility state for a position from player perspective
   * fogState encoding: 0=unexplored, 1-128=explored, 129-255=visible
   */
  getVisibilityState(x: number, z: number): VisibilityState {
    if (!this.enabled) return VisibilityState.Visible;
    if (!this._fogState) return VisibilityState.Unexplored;

    const gx = Math.floor(x / this.cellSize) + this._gridOffsetX;
    const gz = Math.floor(z / this.cellSize) + this._gridOffsetZ;
    if (gx < 0 || gx >= this._gridWidth || gz < 0 || gz >= this._gridHeight) {
      return VisibilityState.Unexplored;
    }

    const val = this._fogState[gz * this._gridWidth + gx]!;
    if (val > 128) return VisibilityState.Visible;
    if (val > 0) return VisibilityState.Explored;
    return VisibilityState.Unexplored;
  }

  isVisible(x: number, z: number): boolean {
    return this.getVisibilityState(x, z) === VisibilityState.Visible;
  }

  isExplored(x: number, z: number): boolean {
    if (!this.enabled) return true;
    return this.getVisibilityState(x, z) >= VisibilityState.Explored;
  }

  isUnitVisible(unit: Unit): boolean {
    // Local deployment still contains the entire enemy roster until the first worker snapshot.
    const sync = this.game.multiplayerBattleSync;
    if (sync?.isUsingAuthoritativeSync()) return unit.team === 'player' || !!sync.getLatestStateSnapshot();
    if (unit.team === 'player') return true;
    return !this.enabled || this.isVisible(unit.position.x, unit.position.z);
  }

  private updateUnitMeshVisibility(): void {
    const allUnits = this.game.unitManager.getAllUnits();
    for (const unit of allUnits) {
      unit.mesh.visible = !unit.isGarrisoned && (unit.team === 'player' || this.isUnitVisible(unit));
    }
  }

  setEnabled(enabled: boolean): void {
    this.enabled = enabled;
    this.markFullFogDirty();
    if (!enabled) this.updateUnitMeshVisibility();
  }

  isEnabled(): boolean {
    return this.enabled;
  }
}
