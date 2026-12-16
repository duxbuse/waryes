import { getUnitById } from '../../data/factions';
import * as THREE from 'three';
import { TransformBuffer } from '../rendering/TransformBuffer';
import type { Game } from '../../core/Game';
import { GamePhase } from '../../core/Game';
import { CommandType } from '@shared/multiplayer/CommandProtocol';
import { Unit } from '../units/Unit';
import { FireAnimation } from '../units/FireAnimation';
import type { AuthoritativeUnitState } from '@shared/multiplayer/AuthoritativeState';

export interface SpawnConfig {
  id?: string;
  position: THREE.Vector3;
  team: 'player' | 'enemy';
  ownerId?: string; // 'player' for human, 'ally1', 'ally2', etc. for CPU allies
  unitType: string;
  transportId?: string | undefined;
  cardIndex?: number;
  veterancy?: number;
  name?: string;
}

export class UnitManager {
  private readonly units: Map<string, Unit> = new Map();
  private readonly transforms = new TransformBuffer();
  private nextUnitId = 1;
  private readonly localAwards = new Map<string, { name: string; kills: number; cost: number }>();

  constructor(private readonly game: Game) {}

  /**
   * Spawn a new unit
   */
  spawnUnit(config: SpawnConfig): Unit {
    const id = config.id ?? `unit_${this.nextUnitId++}`;

    const type = config.transportId ?? config.unitType;
    const unit = new Unit({ ...config, id, name: config.name ?? getUnitById(type)?.name ?? type }, this.game);
    this.units.set(id, unit);

    // Register with instanced renderer for GPU batching
    this.game.instancedUnitRenderer?.registerUnit(unit);
    this.game.tacticalIconRenderer?.registerUnit(unit);

    // Add to scene
    this.game.scene.add(unit.mesh);

    return unit;
  }

  private removeUnit(unit: Unit): void {
    // Remove from selection
    this.game.selectionManager.removeFromSelection(unit);

    if (unit.isGarrisoned) this.game.buildingManager?.removeOccupant(unit);

    // Remove from tracking
    this.units.delete(unit.id);
    this.disposeUnitVisuals(unit);
  }

  private disposeUnitVisuals(unit: Unit): void {
    this.game.instancedUnitRenderer?.unregisterUnit(unit);
    this.game.tacticalIconRenderer?.unregisterUnit(unit);
    this.game.scene.remove(unit.mesh);
    unit.dispose();
  }

  /** Project the latest player-specific view onto the client scene. */
  applyAuthoritativeUnits(
    states: readonly AuthoritativeUnitState[],
    localTeam: 'player' | 'enemy',
    localPlayerId: string,
    interval = 0,
  ): void {
    this.transforms.begin(states.length,interval);
    const visibleIds = new Set(states.map((state) => state.id));
    for (const unit of this.units.values()) {
      if (!visibleIds.has(unit.id)) {
        this.removeUnit(unit);
      }
    }

    let selectedDetailsChanged = false;
    for (const state of states) {
      const team = state.team === localTeam ? 'player' : 'enemy';
      // The client uses its local owner alias for selection and team colors.
      const ownerId = state.ownerId === localPlayerId ? 'player' : state.ownerId;
      const name = getUnitById(state.unitType)?.name;
      const existing = this.getUnitById(state.id);
      const unit = existing ?? this.spawnUnit({
        id: state.id,
        position: new THREE.Vector3(state.x, state.y, state.z),
        team,
        ownerId,
        unitType: state.unitType,
        ...(name && { name }),
      });
      if (unit.isSelected && (unit.passengerCount !== (state.passengerCount ?? 0)
        || unit.returning !== !!state.returning || unit.passengerTypes?.join() !== state.passengerTypes?.join()
        || unit.resupplying !== !!state.resupplying
        || unit.health !== state.health || Math.round(unit.morale) !== Math.round(state.morale)
        || unit.returnFireOnly !== !!state.returnFireOnly || unit.isRouting !== !!state.isRouting)) {
        selectedDetailsChanged = true;
      }
      if (interval > 0) this.transforms.add(unit.mesh,state);
      if (state.aim || state.shots) unit.firing ??= new FireAnimation(unit.getWeapons());
      unit.firing?.sample(state, interval, !existing);
      const previous = unit.survivors;
      const formationChanged = unit.applyAuthoritativeState(state, interval > 0);
      if (formationChanged) {
        // First sight of a damaged unit isn't evidence of a new casualty.
        if (existing && !state.garrisonedBuildingId) {
          this.game.visualEffectsManager?.casualties.changeStrength(unit, previous, unit.survivors);
        }
        this.game.instancedUnitRenderer?.unregisterUnit(unit);
        this.game.instancedUnitRenderer?.registerUnit(unit);
      }
      this.game.buildingManager?.updateAuthoritativeGarrison(unit, state.garrisonedBuildingId, state.garrisonIntegrity);
    }
    if (selectedDetailsChanged) this.game.selectionManager.updateUI();
  }

  // Only a confirmed loss ends the formation. Missing snapshots can mean fog or boarding.
  playDestruction(id: string, point: { x: number; y: number; z: number }): void {
    const unit = this.units.get(id);
    if (unit) this.game.visualEffectsManager.casualties.changeStrength(unit, unit.survivors, 0, point);
  }

  /**
   * Get a unit by ID
   */
  getUnitById(id: string): Unit | null {
    return this.units.get(id) || null;
  }

  getAllUnits(team?: 'player' | 'enemy' | 'ally'): readonly Unit[] {
    const units = Array.from(this.units.values());
    if (team === 'ally') return units.filter(unit => unit.team === 'player' && unit.ownerId !== 'player');
    return team ? units.filter(unit => unit.team === team) : units;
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
    // Three.js raycasting can hit invisible descendants of a hidden unit.
    const meshes: THREE.Object3D[] = [];
    for (const unit of this.units.values()) {
      if (unit.mesh.visible && !unit.isGarrisoned) meshes.push(unit.mesh);
    }
    return meshes;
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

  /** Use the same four-metre spacing for planned and live skirmish orders, including the minimap. */
  issueMoveCommand(
    units: readonly Unit[], target: THREE.Vector3, queue: boolean,
    type: CommandType.Move | CommandType.FastMove | CommandType.AttackMove | CommandType.Reverse = CommandType.Move,
  ): void {
    if (!units.length) return;
    const sync = this.game.multiplayerBattleSync;
    const authoritative = sync?.isUsingAuthoritativeSync();
    if (authoritative && sync.isActive()) {
      sync.sendMoveCommand(units.map(unit => unit.id), target.x, target.z, queue, type);
      return;
    }

    const columns = Math.ceil(Math.sqrt(units.length));
    const rows = Math.ceil(units.length / columns);
    const spacing = 4;
    const width = (columns - 1) * spacing;
    const depth = (rows - 1) * spacing;
    const map = this.game.currentMap;
    let startX = target.x - width / 2;
    let startZ = target.z;
    if (map) {
      // Shift the whole group inward so edge clicks keep every destination in bounds.
      startX = THREE.MathUtils.clamp(startX, -map.width / 2, map.width / 2 - width);
      startZ = THREE.MathUtils.clamp(startZ, -map.height / 2, map.height / 2 - depth);
    }
    const name = type === CommandType.FastMove ? 'fast' : type === CommandType.Reverse ? 'reverse' :
      type === CommandType.AttackMove ? 'attackMove' : 'move';
    units.forEach((unit, index) => {
      const x = startX + (index % columns) * spacing;
      const z = startZ + Math.floor(index / columns) * spacing;
      if (authoritative) {
        sync.sendMoveCommand([unit.id], x, z, queue, type);
        return;
      }

      if (this.game.phase === GamePhase.Setup) {
        this.game.queuePreOrder(unit.id, name, new THREE.Vector3(x, target.y, z));
      }
    });
  }

  issueAttackMoveCommand(units: readonly Unit[], target: THREE.Vector3, queue: boolean): void {
    this.issueMoveCommand(units, target, queue, CommandType.AttackMove);
  }

  /**
   * Sell selected units (refund credits) - only player-owned units, not allies
   */
  sellSelected(): void {
    const selected = this.game.selectionManager.getSelectedUnits();
    for (const unit of selected) {
      // Only allow selling player-owned units (not allied units)
      if (unit.team === 'player' && unit.ownerId === 'player') {
        this.game.deploymentManager.refundDeployment(unit.id);
        this.removeUnit(unit);
      }
    }
  }

  /**
   * Destroy all units
   */
  destroyAllUnits(): void {
    this.transforms.clear();
    this.localAwards.clear();
    this.game.selectionManager.reset();
    for (const unit of this.units.values()) {
      this.disposeUnitVisuals(unit);
    }
    this.units.clear();
  }

  /**
   * Variable update for visuals
   */
  update(dt: number): void {
    this.transforms.update(dt);
    for (const unit of this.units.values()) {
      unit.firing?.update(dt, unit, this.game);
      unit.update(dt);
    }
    this.game.batchedUIRenderer?.update(this.units);
  }

  recordLocalKill(unit: Unit): void {
    if (unit.ownerId !== 'player') return;
    const { name, cost } = unit;
    this.localAwards.set(unit.id, { name, cost, kills: (this.localAwards.get(unit.id)?.kills ?? 0) + 1 });
  }

  /**
   * Get unit kill stats for victory screen
   */
  getKillStats(): {
    heroOfMatch: { name: string; kills: number } | null;
    mostCostEffective: { name: string; ratio: number } | null;
    topKillers: { name: string; kills: number }[];
  } {
    const awards = [...this.localAwards.values()].sort((a, b) => b.kills - a.kills);
    const topKillers = awards.slice(0, 5).map(({ name, kills }) => ({ name, kills }));
    let mostCostEffective = null;
    for (const { name, kills, cost } of awards) {
      if (cost <= 0) continue;
      const ratio = kills * 100 / cost;
      if (!mostCostEffective || ratio > mostCostEffective.ratio) mostCostEffective = { name, ratio };
    }
    return { heroOfMatch: topKillers[0] ?? null, topKillers, mostCostEffective };
  }
}
