/**
 * SimUnitOwnershipManager - Shared ownership index for simulation units.
 *
 * Keeps unit identity and radius queries in one place so client and server
 * code can share the same lifecycle and lookup behavior.
 */

import * as THREE from 'three';
import { SpatialHashGrid } from '../utils/SpatialHashGrid';
import type { SimUnit } from './SimUnit';

type TeamFilter = 'player' | 'enemy' | 'ally';

export class SimUnitOwnershipManager {
  private readonly unitsById: Map<string, SimUnit> = new Map();
  private readonly spatialGrid: SpatialHashGrid<SimUnit>;
  private readonly unitsByTeam: {
    player: SimUnit[];
    enemy: SimUnit[];
    ally: SimUnit[];
    all: SimUnit[];
  } = { player: [], enemy: [], ally: [], all: [] };

  constructor(cellSize: number = 50) {
    this.spatialGrid = new SpatialHashGrid<SimUnit>(cellSize);
  }

  registerUnit(unit: SimUnit): void {
    const existing = this.unitsById.get(unit.id);
    if (existing) {
      this.spatialGrid.remove(existing);
    }

    this.unitsById.set(unit.id, unit);
    this.spatialGrid.insert(unit);
    this.rebuildTeamCaches();
  }

  unregisterUnit(unit: SimUnit): void {
    const existing = this.unitsById.get(unit.id);
    if (!existing) return;

    this.unitsById.delete(unit.id);
    this.spatialGrid.remove(existing);
    this.rebuildTeamCaches();
  }

  updateUnit(unit: SimUnit): void {
    if (!this.unitsById.has(unit.id)) return;
    this.spatialGrid.update(unit);
  }

  getUnitById(id: string): SimUnit | null {
    return this.unitsById.get(id) ?? null;
  }

  findUnitBySim(simUnit: { id: string }): SimUnit | null {
    return this.unitsById.get(simUnit.id) ?? null;
  }

  getAllUnits(team?: TeamFilter): SimUnit[] {
    if (team) return this.unitsByTeam[team];
    return this.unitsByTeam.all;
  }

  getUnitsInRadius(center: THREE.Vector3, radius: number, team?: TeamFilter): SimUnit[] {
    const units = this.spatialGrid.queryRadius(center, radius);
    if (!team) return units;
    if (team === 'ally') return units.filter(unit => unit.isAllied());
    return units.filter(unit => unit.team === team);
  }

  clear(): void {
    this.unitsById.clear();
    this.spatialGrid.clear();
    this.unitsByTeam.player = [];
    this.unitsByTeam.enemy = [];
    this.unitsByTeam.ally = [];
    this.unitsByTeam.all = [];
  }

  private rebuildTeamCaches(): void {
    this.unitsByTeam.all = Array.from(this.unitsById.values());
    this.unitsByTeam.player = this.unitsByTeam.all.filter(unit => unit.team === 'player');
    this.unitsByTeam.enemy = this.unitsByTeam.all.filter(unit => unit.team === 'enemy');
    this.unitsByTeam.ally = this.unitsByTeam.all.filter(unit => unit.isAllied());
  }
}
