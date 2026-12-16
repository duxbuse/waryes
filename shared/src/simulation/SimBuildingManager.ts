/**
 * SimBuildingManager - Pure simulation logic for building garrisons.
 *
 * Tracks garrisoned units, capacity, damage distribution, spatial lookups.
 * No rendering, mesh, material, or DOM dependencies.
 */

import * as THREE from 'three';
import { requiresTransport } from '../data/deckRules';
import type { Building } from '../data/types';
import type { SimUnit } from './SimUnit';

/** Events emitted for the rendering layer */
export interface BuildingEvent {
  type: 'garrisoned' | 'ungarrisoned' | 'structure_spawned';
  building: Building;
  unit?: SimUnit;
  exitPosition?: THREE.Vector3;
}

type Occupant = Pick<SimUnit, 'team' | 'data' | 'isMounted' | 'isGarrisoned' | 'health' | 'setGarrisonedIn'>;

function maxIntegrity(building: Building) {
  return Math.round(100 + 14 * Math.cbrt(building.width * building.depth * building.height));
}

/** The map and each visible snapshot share building IDs and spatial lookup. */
export class BuildingIndex<T extends Occupant> {
  protected readonly garrisonOccupants: Map<Building, T[]> = new Map();
  protected readonly buildingIds = new Map<Building, string>();
  protected readonly destroyedIds: string[] = [];
  protected readonly remainingIntegrity = new Map<Building, number>();
  private readonly buildingGrid = new Map<string, Building[]>();
  private readonly cellSize = 16;
  private buildings: Building[] = [];
  /** Initialize with map buildings */
  initialize(buildings: Building[]): void {
    for (const building of buildings) {
      if (this.buildingIds.has(building)) continue;
      const id = String(this.buildings.length);
      this.buildingIds.set(building, id);
      this.buildings.push(building);
      if (building.destroyed) {
        this.destroyedIds.push(id);
      } else {
        this.garrisonOccupants.set(building, []);
        this.addBuildingToGrid(building);
      }
    }
  }

  private addBuildingToGrid(building: Building): void {
    const angle = building.rotation ?? 0;
    const cosine = Math.abs(Math.cos(angle));
    const sine = Math.abs(Math.sin(angle));
    const halfWidth = (building.width * cosine + building.depth * sine) / 2;
    const halfDepth = (building.width * sine + building.depth * cosine) / 2;

    const startX = Math.floor((building.x - halfWidth) / this.cellSize);
    const endX = Math.floor((building.x + halfWidth) / this.cellSize);
    const startZ = Math.floor((building.z - halfDepth) / this.cellSize);
    const endZ = Math.floor((building.z + halfDepth) / this.cellSize);

    for (let x = startX; x <= endX; x++) {
      for (let z = startZ; z <= endZ; z++) {
        const key = `${x},${z}`;
        const candidates = this.buildingGrid.get(key);
        if (candidates) candidates.push(building);
        else this.buildingGrid.set(key, [building]);
      }
    }
  }

  /** Get building at world position */
  getBuildingAt(position: THREE.Vector3): Building | null {
    const cellX = Math.floor(position.x / this.cellSize);
    const cellZ = Math.floor(position.z / this.cellSize);
    const candidates = this.buildingGrid.get(`${cellX},${cellZ}`);
    if (!candidates) return null;
    for (const building of candidates) {
      if (building.destroyed) continue;
      const dx = position.x - building.x;
      const dz = position.z - building.z;
      const cosine = Math.cos(building.rotation ?? 0);
      const sine = Math.sin(building.rotation ?? 0);
      if (Math.abs(dx * cosine - dz * sine) <= building.width / 2 &&
          Math.abs(dx * sine + dz * cosine) <= building.depth / 2) return building;
    }
    return null;
  }

  getBuildingId(building: Building): string | undefined {
    return this.buildingIds.get(building);
  }

  getBuildingById(id: string): Building | undefined {
    const index = Number(id);
    return Number.isSafeInteger(index) && String(index) === id ? this.buildings[index] : undefined;
  }

  destroyBuilding(building: Building): boolean {
    const id = this.buildingIds.get(building);
    if (id === undefined || building.destroyed) return false;

    building.destroyed = true;
    this.destroyedIds.push(id);
    this.remainingIntegrity.delete(building);
    for (const unit of this.getOccupants(building)) unit.setGarrisonedIn(null);
    this.garrisonOccupants.delete(building);
    return true;
  }

  /** Attempt to garrison a unit in a building */
  tryGarrison(unit: T, building: Building): boolean {
    if (!requiresTransport(unit.data) || unit.isMounted || unit.isGarrisoned || unit.health <= 0) return false;
    if (!this.hasCapacity(building, unit.team)) return false;
    this.garrisonOccupants.get(building)!.push(unit);
    unit.setGarrisonedIn(building);

    return true;
  }

  removeOccupant(unit: T, building: Building): boolean {
    const occupants = this.garrisonOccupants.get(building);
    if (!occupants) return false;

    const index = occupants.indexOf(unit);
    if (index === -1) return false;

    occupants.splice(index, 1);
    unit.setGarrisonedIn(null);
    return true;
  }

  /** Check if a building has capacity for more units */
  hasCapacity(building: Building, team?: Occupant['team']): boolean {
    const occupants = this.garrisonOccupants.get(building);
    if (!occupants) return false;
    return occupants.length < building.garrisonCapacity && (!team || !occupants.length || occupants[0]!.team === team);
  }

  /** Get occupants of a building */
  getOccupants(building: Building): T[] {
    return this.garrisonOccupants.get(building) ?? [];
  }

  /** Check if a unit is garrisoned */
  isUnitGarrisoned(unit: T): Building | null {
    for (const [building, occupants] of this.garrisonOccupants) {
      if (occupants.includes(unit)) return building;
    }
    return null;
  }

  /** Get all tracked buildings */
  getBuildings(): readonly Building[] {
    return this.buildings;
  }

  /** Clear all garrisons */
  clear(): void {
    for (const [, occupants] of this.garrisonOccupants) {
      for (const unit of occupants) {
        unit.setGarrisonedIn(null);
      }
    }
    this.garrisonOccupants.clear();
    this.buildingIds.clear();
    this.destroyedIds.length = 0;
    this.remainingIntegrity.clear();
    this.buildingGrid.clear();
    this.buildings = [];
  }
}

export class SimBuildingManager extends BuildingIndex<SimUnit> {
  private readonly pendingEvents: BuildingEvent[] = [];

  constructor(private readonly rng: () => number) {
    super();
  }

  override tryGarrison(unit: SimUnit, building: Building): boolean {
    if (!super.tryGarrison(unit, building)) return false;
    this.pendingEvents.push({ type: 'garrisoned', building, unit });
    return true;
  }

  getDestroyedBuildingIds(): readonly string[] {
    return this.destroyedIds;
  }

  integrityPercent(building: Building): number {
    const remaining = this.remainingIntegrity.get(building);
    return remaining === undefined ? 100 : Math.max(1, Math.floor(100 * remaining / maxIntegrity(building)));
  }

  damageBuilding(building: Building, damage: number): boolean {
    if (!this.buildingIds.has(building) || building.destroyed || !Number.isFinite(damage) || damage <= 0) return false;

    const remaining = (this.remainingIntegrity.get(building) ?? maxIntegrity(building)) - damage;
    if (remaining > 0) {
      this.remainingIntegrity.set(building, remaining);
      return false;
    }
    return this.destroyBuilding(building);
  }

  /** Ungarrison a unit from a building. Returns exit position. */
  ungarrison(unit: SimUnit, building: Building, exitPosition?: THREE.Vector3 | null): THREE.Vector3 | null {
    const exitPos = exitPosition === undefined ? this.getExitPosition(building) : exitPosition;
    if (!exitPos || !this.removeOccupant(unit, building)) return null;
    this.pendingEvents.push({ type: 'ungarrisoned', building, unit, exitPosition: exitPos });
    return exitPos;
  }

  /** Distribute damage to occupants of a building */
  distributeDamage(building: Building, damage: number): void {
    const occupants = this.garrisonOccupants.get(building);
    if (!occupants || occupants.length === 0) return;

    const splitDamage = damage / occupants.length;
    const defenseBonus = building.defenseBonus ?? 0.5;

    for (let i = occupants.length - 1; i >= 0; i--) {
      const unit = occupants[i];
      if (unit) {
        unit.takeDamage(splitDamage * (1 - defenseBonus));

        if (unit.health <= 0) this.removeOccupant(unit, building);
      }
    }
  }

  /** Create a defensive structure building data object */
  spawnDefensiveStructure(
    position: THREE.Vector3,
    rotationY: number,
    isHeavy: boolean,
  ): Building {
    const building: Building = {
      x: position.x,
      z: position.z,
      width: isHeavy ? 6 : 8,
      depth: isHeavy ? 6 : 4,
      height: 0.2,
      type: 'factory',
      subtype: isHeavy ? 'warehouse' : 'workshop',
      garrisonCapacity: isHeavy ? 1 : 2,
      defenseBonus: isHeavy ? 0.75 : 0.5,
      stealthBonus: isHeavy ? 0.8 : 0.5,
      rotation: rotationY,
    };

    this.initialize([building]);
    this.pendingEvents.push({ type: 'structure_spawned', building });
    return building;
  }

  /** Find nearest garrisonable building to a position */
  findNearestBuilding(position: THREE.Vector3, maxDistance: number = 50): Building | null {
    let nearest: Building | null = null;
    let nearestDist = maxDistance;

    for (const [building, occupants] of this.garrisonOccupants) {
      const dx = building.x - position.x;
      const dz = building.z - position.z;
      const dist = Math.sqrt(dx * dx + dz * dz);

      if (dist < nearestDist && occupants.length < building.garrisonCapacity) {
        nearest = building;
        nearestDist = dist;
      }
    }

    return nearest;
  }

  /** Get pending events this frame */
  getPendingEvents(): readonly BuildingEvent[] {
    return this.pendingEvents;
  }

  /** Clear pending events (call at start of frame) */
  clearPendingEvents(): void {
    this.pendingEvents.length = 0;
  }

  /** Calculate exit position for ungarrisoning */
  private getExitPosition(building: Building): THREE.Vector3 {
    const angle = this.rng() * Math.PI * 2;
    return new THREE.Vector3(
      building.x + Math.cos(angle) * 10,
      0,
      building.z + Math.sin(angle) * 10,
    );
  }

  override clear(): void {
    super.clear();
    this.clearPendingEvents();
  }
}
