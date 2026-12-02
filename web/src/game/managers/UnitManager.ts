/**
 * UnitManager - Manages all units in the game
 *
 * Responsibilities:
 * - Spawn and destroy units
 * - Track all active units
 * - Issue commands to units
 * - Unit queries (by team, type, position)
 */

import * as THREE from 'three';
import type { Game } from '../../core/Game';
import { GamePhase } from '../../core/Game';
import { Unit, type UnitConfig } from '../units/Unit';
import type { Building } from '../../data/types';
import { getUnitById } from '../../data/factions';
import type { AuthoritativeUnitState } from '@shared/multiplayer/AuthoritativeState';
import type { SimUnit } from '@shared/simulation/SimUnit';
import { SimUnitOwnershipManager } from '@shared/simulation/SimUnitOwnershipManager';

export interface SpawnConfig {
  id?: string;
  position: THREE.Vector3;
  team: 'player' | 'enemy';
  ownerId?: string; // 'player' for human, 'ally1', 'ally2', etc. for CPU allies
  unitType: string;
  name?: string;
}

export class UnitManager {
  private readonly game: Game;
  private readonly units: Map<string, Unit> = new Map();
  private readonly simUnitOwnership: SimUnitOwnershipManager;
  private nextUnitId = 1;

  // Track last attacker for kill attribution
  private lastAttackers: Map<string, Unit> = new Map();

  constructor(game: Game) {
    this.game = game;
    this.simUnitOwnership = new SimUnitOwnershipManager(50);

    this.game.combatEvents?.on('attackRecorded', ({ attacker, target }) => {
      this.registerAttack(attacker, target);
    });
  }

  initialize(): void {
    // Nothing to initialize currently
  }

  /**
   * Spawn a new unit
   */
  spawnUnit(config: SpawnConfig): Unit {
    const id = config.id ?? `unit_${this.nextUnitId++}`;

    const unitConfig: UnitConfig = {
      id,
      name: config.name || `${config.unitType}_${id}`,
      unitType: config.unitType,
      team: config.team,
      ...(config.ownerId !== undefined && { ownerId: config.ownerId }),
      position: config.position.clone(),
      maxHealth: config.unitType === 'tank' ? 100 : 50,
      speed: config.unitType === 'tank' ? 8 : 5,
      rotationSpeed: config.unitType === 'tank' ? 2 : 5,
    };

    const unit = new Unit(unitConfig, this.game);
    this.units.set(id, unit);
    this.simUnitOwnership.registerUnit(unit.sim);

    // Register with instanced renderer for GPU batching
    this.game.instancedUnitRenderer?.registerUnit(unit);
    this.game.batchedUIRenderer?.registerUnit(unit);
    this.game.tacticalIconRenderer?.registerUnit(unit);

    // If game is already in battle phase, unfreeze immediately
    if (this.game.phase === GamePhase.Battle) {
      unit.setFrozen(false);
    }

    // Add to scene
    this.game.scene.add(unit.mesh);

    return unit;
  }

  /**
   * Register an attack for kill attribution
   */
  registerAttack(attacker: Unit, target: Unit): void {
    this.lastAttackers.set(target.id, attacker);
  }

  /**
   * Remove a unit from the game
   */
  destroyUnit(unit: Unit): void {
    // Attribute kill to last attacker
    const killer = this.lastAttackers.get(unit.id);
    if (killer && this.units.has(killer.id)) {
      killer.addKill();
    }
    // Track game stats
    if (unit.team === 'player') {
      this.game.incrementUnitsLost();
    } else {
      this.game.incrementUnitsDestroyed();
    }

    this.removeUnit(unit);
  }

  private removeUnit(unit: Unit): void {
    this.lastAttackers.delete(unit.id);

    // Remove from selection
    this.game.selectionManager.removeFromSelection(unit);

    // Handle transport destruction - unload passengers
    if (this.game.transportManager?.isTransport(unit)) {
      this.game.transportManager.onTransportDestroyed(unit);
    }

    // Handle mounted passenger - dismount from transport
    if (unit.mountedIn) {
      this.game.transportManager?.dismount(unit, unit.mountedIn);
    }

    // Handle garrisoned unit - ungarrison from building
    if (unit.isGarrisoned && unit.garrisonedBuilding) {
      this.game.buildingManager?.ungarrison(unit, unit.garrisonedBuilding);
    }

    // Unregister from instanced renderer
    this.game.instancedUnitRenderer?.unregisterUnit(unit);
    this.game.batchedUIRenderer?.unregisterUnit(unit);
    this.game.tacticalIconRenderer?.unregisterUnit(unit);

    // Remove from scene
    this.game.scene.remove(unit.mesh);

    // Remove from tracking
    this.units.delete(unit.id);
    this.simUnitOwnership.unregisterUnit(unit.sim);

    // Cleanup
    unit.dispose();
  }

  /** Project the latest player-specific view onto the client scene. */
  applyAuthoritativeUnits(
    states: readonly AuthoritativeUnitState[],
    localTeam: 'player' | 'enemy',
    localPlayerId: string,
  ): void {
    const visibleIds = new Set(states.map((state) => state.id));
    for (const unit of this.units.values()) {
      if (!visibleIds.has(unit.id)) {
        this.removeUnit(unit);
      }
    }

    let selectedTransportDetailsChanged = false;
    for (const state of states) {
      const team = state.team === localTeam ? 'player' : 'enemy';
      // The client uses its local owner alias for selection and team colors.
      const ownerId = state.ownerId === localPlayerId ? 'player' : state.ownerId;
      const name = getUnitById(state.unitType)?.name;
      const unit = this.getUnitById(state.id) ?? this.spawnUnit({
        id: state.id,
        position: new THREE.Vector3(state.x, state.y, state.z),
        team,
        ownerId,
        unitType: state.unitType,
        ...(name && { name }),
      });
      if (unit.isSelected && unit.authoritativePassengerCount !== state.passengerCount) {
        selectedTransportDetailsChanged = true;
      }
      unit.applyAuthoritativeState(state);
      this.simUnitOwnership.updateUnit(unit.sim);
    }
    if (selectedTransportDetailsChanged) this.game.selectionManager.updateUI();
  }

  /**
   * Get a unit by ID
   */
  getUnitById(id: string): Unit | null {
    return this.units.get(id) || null;
  }

  /**
   * Find the Unit wrapper for a given SimUnit instance.
   * Used by the SimGameContext adapter to bridge sim→rendering layer.
   */
  findUnitBySim(simUnit: { id: string }): Unit | null {
    return this.units.get(simUnit.id) || null;
  }

  /**
   * Get all units (optionally filtered by team)
   */
  getAllUnits(team?: 'player' | 'enemy' | 'ally'): readonly Unit[] {
    return this.getAllSimUnits(team).flatMap(simUnit => {
      const unit = this.units.get(simUnit.id);
      return unit ? [unit] : [];
    });
  }

  /**
   * Get all simulation units (optionally filtered by team)
   */
  getAllSimUnits(team?: 'player' | 'enemy' | 'ally'): SimUnit[] {
    return this.simUnitOwnership.getAllUnits(team);
  }

  /**
   * Get units within a radius using the shared simulation ownership index
   */
  getUnitsInRadius(center: THREE.Vector3, radius: number, team?: 'player' | 'enemy' | 'ally'): Unit[] {
    return this.getUnitsInRadiusSim(center, radius, team).flatMap(simUnit => {
      const unit = this.units.get(simUnit.id);
      return unit ? [unit] : [];
    });
  }

  /**
   * Get simulation units within a radius
   */
  getUnitsInRadiusSim(center: THREE.Vector3, radius: number, team?: 'player' | 'enemy' | 'ally'): SimUnit[] {
    return this.simUnitOwnership.getUnitsInRadius(center, radius, team);
  }

  /**
   * Destroy a unit by its simulation identity.
   */
  destroyUnitBySim(simUnit: SimUnit): void {
    const unit = this.findUnitBySim(simUnit);
    if (unit) {
      this.destroyUnit(unit);
      return;
    }

    const trackedSimUnit = this.simUnitOwnership.getUnitById(simUnit.id);
    if (trackedSimUnit) {
      this.simUnitOwnership.unregisterUnit(trackedSimUnit);
    }
  }

  /**
   * Get units by type and optionally team
   */
  getUnitsByType(unitType: string, team?: 'player' | 'enemy'): Unit[] {
    return this.getAllUnits(team).filter(u => u.unitType === unitType);
  }

  /**
   * Get all unit meshes for raycasting
   */
  getAllUnitMeshes(): THREE.Object3D[] {
    return Array.from(this.units.values()).map(u => u.mesh);
  }

  /**
   * Get units within a screen rectangle
   */
  getUnitsInScreenRect(
    left: number,
    top: number,
    right: number,
    bottom: number,
    camera: THREE.Camera
  ): Unit[] {
    const result: Unit[] = [];

    for (const unit of this.units.values()) {
      // Project unit position to screen
      const screenPos = unit.position.clone().project(camera);
      const screenX = (screenPos.x + 1) / 2 * window.innerWidth;
      const screenY = (-screenPos.y + 1) / 2 * window.innerHeight;

      // Check if in rect
      if (screenX >= left && screenX <= right && screenY >= top && screenY <= bottom) {
        result.push(unit);
      }
    }

    return result;
  }

  /**
   * Issue move command to units
   */
  issueMoveCommand(units: readonly Unit[], target: THREE.Vector3, queue: boolean): void {
    if (units.length === 0) return;

    console.log(`[UnitManager] issueMoveCommand called with ${units.length} units, queue=${queue}`);

    // Formation offset calculation
    const spacing = 4;
    const unitsPerRow = Math.ceil(Math.sqrt(units.length));

    let commandCount = 0;
    units.forEach((unit, index) => {
      const row = Math.floor(index / unitsPerRow);
      const col = index % unitsPerRow;

      // Center the formation
      const offsetX = (col - (unitsPerRow - 1) / 2) * spacing;
      const offsetZ = row * spacing;

      const unitTarget = target.clone().add(new THREE.Vector3(offsetX, 0, offsetZ));

      if (queue) {
        unit.queueMoveCommand(unitTarget);
      } else {
        unit.setMoveCommand(unitTarget);
      }
      commandCount++;
    });
    console.log(`[UnitManager] Issued ${commandCount} move commands`);
  }

  /**
   * Issue attack command to units
   */
  issueAttackCommand(units: readonly Unit[], target: Unit, queue: boolean): void {
    for (const unit of units) {
      if (queue) {
        unit.queueAttackCommand(target);
      } else {
        unit.setAttackCommand(target);
      }
    }
  }

  /**
   * Issue fast move command to units (F + Right Click)
   */
  issueFastMoveCommand(units: readonly Unit[], target: THREE.Vector3, queue: boolean): void {
    if (units.length === 0) return;

    const spacing = 4;
    const unitsPerRow = Math.ceil(Math.sqrt(units.length));

    units.forEach((unit, index) => {
      const row = Math.floor(index / unitsPerRow);
      const col = index % unitsPerRow;
      const offsetX = (col - (unitsPerRow - 1) / 2) * spacing;
      const offsetZ = row * spacing;
      const unitTarget = target.clone().add(new THREE.Vector3(offsetX, 0, offsetZ));

      if (queue) {
        unit.queueFastMoveCommand(unitTarget);
      } else {
        unit.setFastMoveCommand(unitTarget);
      }
    });
  }

  /**
   * Issue reverse command to units (R + Right Click)
   */
  issueReverseCommand(units: readonly Unit[], target: THREE.Vector3, queue: boolean): void {
    if (units.length === 0) return;

    const spacing = 4;
    const unitsPerRow = Math.ceil(Math.sqrt(units.length));

    units.forEach((unit, index) => {
      const row = Math.floor(index / unitsPerRow);
      const col = index % unitsPerRow;
      const offsetX = (col - (unitsPerRow - 1) / 2) * spacing;
      const offsetZ = row * spacing;
      const unitTarget = target.clone().add(new THREE.Vector3(offsetX, 0, offsetZ));

      if (queue) {
        unit.queueReverseCommand(unitTarget);
      } else {
        unit.setReverseCommand(unitTarget);
      }
    });
  }

  /**
   * Issue attack-move command to units (A + Right Click)
   */
  issueAttackMoveCommand(units: readonly Unit[], target: THREE.Vector3, queue: boolean): void {
    if (units.length === 0) return;

    const spacing = 4;
    const unitsPerRow = Math.ceil(Math.sqrt(units.length));

    units.forEach((unit, index) => {
      const row = Math.floor(index / unitsPerRow);
      const col = index % unitsPerRow;
      const offsetX = (col - (unitsPerRow - 1) / 2) * spacing;
      const offsetZ = row * spacing;
      const unitTarget = target.clone().add(new THREE.Vector3(offsetX, 0, offsetZ));

      if (queue) {
        unit.queueAttackMoveCommand(unitTarget);
      } else {
        unit.setAttackMoveCommand(unitTarget);
      }
    });
  }

  /**
   * Issue mount command to units (infantry boarding transport)
   */
  issueMountCommand(units: readonly Unit[], transport: Unit, _queue: boolean): void {
    for (const unit of units) {
      // Note: queue parameter currently ignored as Unit doesn't have queueMountCommand yet
      unit.setMountCommand(transport);
    }
  }

  /**
   * Issue garrison command to units (infantry entering building)
   */
  issueGarrisonCommand(units: readonly Unit[], building: Building, _queue: boolean): void {
    for (const unit of units) {
      // Note: queue parameter currently ignored as Unit doesn't have queueGarrisonCommand yet
      unit.setGarrisonCommand(building);
    }
  }

  /**
   * Sell selected units (refund credits) - only player-owned units, not allies
   */
  sellSelected(): void {
    const selected = this.game.selectionManager.getSelectedUnits();
    for (const unit of selected) {
      // Only allow selling player-owned units (not allied units)
      if (unit.team === 'player' && unit.ownerId === 'player') {
        // TODO: Refund credits based on unit cost
        this.destroyUnit(unit);
      }
    }
  }

  /**
   * Unfreeze all units (start of battle)
   */
  unfreezeAll(): void {
    for (const unit of this.units.values()) {
      unit.setFrozen(false);
    }
  }

  /**
   * Destroy all units
   */
  destroyAllUnits(): void {
    for (const unit of this.units.values()) {
      this.game.scene.remove(unit.mesh);
      unit.dispose();
    }
    this.units.clear();
    this.simUnitOwnership.clear();
    this.game.selectionManager.clearSelection();
  }

  /**
   * Fixed timestep update for game logic
   */
  fixedUpdate(dt: number): void {
    for (const unit of this.units.values()) {
      // Keep the shared simulation index in sync with the wrapper state.
      this.simUnitOwnership.updateUnit(unit.sim);
      unit.fixedUpdate(dt);
    }
  }

  /**
   * Variable update for visuals
   */
  update(dt: number): void {
    for (const unit of this.units.values()) {
      unit.update(dt);
    }
  }

  /**
   * Get unit kill stats for victory screen
   */
  getKillStats(team: 'player' | 'enemy'): {
    heroOfMatch: { name: string; kills: number } | null;
    mostCostEffective: { name: string; ratio: number } | null;
    topKillers: { name: string; kills: number }[];
  } {
    const teamUnits = this.getAllUnits(team);

    // Find hero of match (highest kills)
    let heroOfMatch: { name: string; kills: number } | null = null;
    let maxKills = 0;
    for (const unit of teamUnits) {
      if (unit.kills > maxKills) {
        maxKills = unit.kills;
        heroOfMatch = { name: unit.name, kills: unit.kills };
      }
    }

    // Find most cost effective (best kills/cost ratio)
    let mostCostEffective: { name: string; ratio: number } | null = null;
    let bestRatio = 0;
    for (const unit of teamUnits) {
      if (unit.kills > 0 && unit.cost > 0) {
        const ratio = (unit.kills / unit.cost) * 100; // kills per 100 credits
        if (ratio > bestRatio) {
          bestRatio = ratio;
          mostCostEffective = { name: unit.name, ratio };
        }
      }
    }

    // Get top 5 killers
    const sortedByKills = teamUnits
      .filter(u => u.kills > 0)
      .sort((a, b) => b.kills - a.kills)
      .slice(0, 5)
      .map(u => ({ name: u.name, kills: u.kills }));

    return {
      heroOfMatch,
      mostCostEffective,
      topKillers: sortedByKills,
    };
  }
}
