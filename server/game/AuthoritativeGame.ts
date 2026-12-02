/**
 * AuthoritativeGame - Headless server-side game simulation.
 *
 * Implements SimGameContext and runs the full game loop at 60Hz.
 * No rendering, DOM, or audio dependencies.
 *
 * Responsibilities:
 * - Manages all SimUnit instances and Sim* managers
 * - Validates and executes player commands each tick
 * - Computes state checksums for desync detection
 * - Broadcasts tick updates to connected clients
 * - Handles phase transitions (deployment → battle → victory)
 */

import * as THREE from 'three';
import type { AttackVisibility, SimGameContext } from '@shared/core/SimGameContext';
import { GamePhase } from '@shared/core/GamePhase';
import { SimUnit } from '@shared/simulation/SimUnit';
import type { SimUnitConfig } from '@shared/simulation/SimUnit';
import { SimEconomyManager } from '@shared/simulation/SimEconomyManager';
import { SimSmokeManager } from '@shared/simulation/SimSmokeManager';
import { SimTransportManager } from '@shared/simulation/SimTransportManager';
import { SimBuildingManager } from '@shared/simulation/SimBuildingManager';
import { SimUnitOwnershipManager } from '@shared/simulation/SimUnitOwnershipManager';
import { getTerrainElevation } from '@shared/simulation/TerrainElevation';
import { getGroundNavigation } from '@shared/simulation/GroundNavigation';
import { hasTerrainLineOfSight } from '@shared/simulation/TerrainLineOfSight';
import { DeterministicRNG } from '@shared/utils/DeterministicRNG';
import { computeGameStateChecksum } from '@shared/multiplayer/StateChecksum';
import type { GameCommand } from '@shared/multiplayer/CommandProtocol';
import { CommandType } from '@shared/multiplayer/CommandProtocol';
import type {
  AuthoritativePlayerInventory,
  AuthoritativePublicState as PublicMatchState,
  AuthoritativeUnitState,
} from '@shared/multiplayer/AuthoritativeState';
import { getVisionRadiusForOptics } from '@shared/data/types';
import type { GameMap, TerrainCell, Building, WeaponData, UnitData, DeckData, ResupplyPoint } from '@shared/data/types';
import { getUnitById, getWeaponById } from './ServerDataLoader';

export type {
  AuthoritativeCaptureZoneState as PublicCaptureZoneState,
  AuthoritativePublicState as PublicMatchState,
} from '@shared/multiplayer/AuthoritativeState';

export type AuthoritativeGameMessage =
  | { type: 'phase_change'; phase: 'deployment'; deploymentDuration: number }
  | { type: 'phase_change'; phase: 'battle' }
  | {
    type: 'tick_update';
    tick: number;
    commands: GameCommand[];
    checksum: number;
    publicState: PublicMatchState;
    reinforcementArrived?: true;
    destroyedUnits?: UnitDestruction[];
  }
  | { type: 'game_event'; eventType: 'victory'; winner: 'player' | 'enemy'; score: PublicMatchState['score'] }
  | { type: 'game_event'; eventType: 'time_limit'; winner: 'player' | 'enemy' | null; score: PublicMatchState['score'] };

export type BroadcastFn = (message: AuthoritativeGameMessage) => void;

/** Configuration for creating an authoritative game */
export interface AuthoritativeGameConfig {
  mapSeed: number;
  mapSize: 'small' | 'medium' | 'large';
  broadcast: BroadcastFn;
  victoryPoints?: number;
  battleTimeLimitSeconds?: number;
}

interface ReinforcementOrder {
  playerId: string;
  unitData: UnitData;
  point: ResupplyPoint;
  destination: THREE.Vector3 | null;
  moveType: GameCommand['moveType'];
}

interface ScheduledReinforcement extends ReinforcementOrder {
  arrivalTick: number;
}

interface VisionObserver {
  position: THREE.Vector3;
  rangeSquared: number;
}

interface UnitDestruction {
  unitId: string;
  team: SimUnit['team'];
  visibleToOpponent: boolean;
  x: number;
  y: number;
  z: number;
}

export class AuthoritativeGame implements SimGameContext {
  // SimGameContext fields
  currentMap: GameMap | null = null;
  phase: GamePhase = GamePhase.Loading;

  // RNG
  private readonly _rng: DeterministicRNG;
  get rng() { return this._rng; }

  // Managers
  private readonly economyManager: SimEconomyManager;
  private readonly smokeManager: SimSmokeManager;
  private readonly transportManager: SimTransportManager;
  private readonly buildingManager: SimBuildingManager;

  // Units
  private readonly unitOwnership: SimUnitOwnershipManager;
  private nextUnitId = 0;
  private destroyedUnits: UnitDestruction[] = [];

  // Tick state
  private tick = 0;
  private readonly TICK_RATE = 60; // Hz
  private readonly TICK_DT = 1 / 60;
  private tickInterval: ReturnType<typeof setInterval> | null = null;
  private commandBuffer: GameCommand[] = []; // Commands received for current/next tick
  private winner: 'player' | 'enemy' | null = null;

  // Broadcasting
  private readonly broadcast: BroadcastFn;

  // Deployment
  private readonly DEPLOYMENT_DURATION = 60; // seconds
  private deploymentTimer = 0;
  private readonly remainingDeckUnits = new Map<string, Map<string, number>>();

  private liveMatch = false;
  private battleStartedTick: number | undefined;
  private readonly battleTimeLimitSeconds: number | undefined;
  private readonly REINFORCEMENT_DELAY_TICKS = 3 * this.TICK_RATE;
  private readonly reinforcementQueues = new Map<string, ScheduledReinforcement[]>();

  constructor(config: AuthoritativeGameConfig) {
    this._rng = new DeterministicRNG(config.mapSeed);
    this.broadcast = config.broadcast;
    this.battleTimeLimitSeconds = config.battleTimeLimitSeconds;

    // Initialize managers
    this.economyManager = new SimEconomyManager(config.victoryPoints);
    this.smokeManager = new SimSmokeManager();
    this.transportManager = new SimTransportManager(() => this._rng.next());
    this.buildingManager = new SimBuildingManager(() => this._rng.next());
    this.unitOwnership = new SimUnitOwnershipManager(50);
  }

  /** Initialize the game with a generated map */
  initialize(map: GameMap, { liveMatch = false } = {}): void {
    this.currentMap = map;
    this.liveMatch = liveMatch;
    this.battleStartedTick = undefined;
    this.winner = null;
    this.destroyedUnits.length = 0;
    this.reinforcementQueues.clear();

    // Initialize economy with capture zones
    this.economyManager.initialize(
      map.captureZones,
      (zone, team) => this.getUnitsInZone(zone, team),
    );

    // Initialize buildings
    if (map.buildings.length > 0) {
      this.buildingManager.initialize(map.buildings);
    }

    this.phase = GamePhase.Setup;
    this.deploymentTimer = this.DEPLOYMENT_DURATION;

    this.broadcast({
      type: 'phase_change',
      phase: 'deployment',
      deploymentDuration: this.DEPLOYMENT_DURATION,
    });

    console.log(`[AuthGame] Initialized with map seed ${map.seed}, ${map.captureZones.length} zones, ${map.buildings.length} buildings`);
  }

  /** Start the 60Hz tick loop */
  start(): void {
    if (this.tickInterval || this.phase === GamePhase.Victory) return;

    this.tickInterval = setInterval(() => {
      this.processTick();
    }, 1000 / this.TICK_RATE);

    console.log(`[AuthGame] Started tick loop at ${this.TICK_RATE}Hz`);
  }

  /** Advance the authoritative simulation by a fixed number of ticks without starting the interval loop */
  advanceTicks(ticks: number): void {
    const steps = Math.max(0, Math.floor(ticks));
    for (let i = 0; i < steps; i++) {
      this.processTick();
    }
  }

  /** Finish deployment on the next tick, after applying any queued placement commands. */
  finishDeployment(): void {
    if (this.phase === GamePhase.Setup) this.deploymentTimer = 0;
  }

  /** Stop the tick loop */
  stop(): void {
    if (this.tickInterval) {
      clearInterval(this.tickInterval);
      this.tickInterval = null;
    }
    console.log(`[AuthGame] Stopped at tick ${this.tick}`);
  }

  finishMatch(winner: 'player' | 'enemy' | null): void {
    if (this.phase === GamePhase.Victory) return;
    this.phase = GamePhase.Victory;
    this.winner = winner;
    this.stop();
  }

  /** Receive a command from a player */
  receiveCommand(command: GameCommand): boolean {
    if (!this.validateCommand(command)) {
      return false;
    }

    // Commands are buffered and executed on the next tick
    this.commandBuffer.push(command);
    return true;
  }

  // ─── Tick Processing ──────────────────────────────────────────

  private processTick(): void {
    if (this.phase === GamePhase.Victory) return;
    this.tick++;

    // Collect commands for this tick
    const commands = [...this.commandBuffer];
    this.commandBuffer = [];

    // Validate and execute commands
    const validCommands: GameCommand[] = [];
    for (const cmd of commands) {
      if (this.validateCommand(cmd)) {
        this.executeCommand(cmd);
        validCommands.push(cmd);
      }
    }

    let reinforcementArrived = false;

    // Update phase-specific logic
    if (this.phase === GamePhase.Setup) {
      this.deploymentTimer -= this.TICK_DT;
      if (this.deploymentTimer <= 0) {
        this.transitionToBattle();
      }
    } else if (this.phase === GamePhase.Battle) {
      // Update all simulation managers
      this.updateSimulation(this.TICK_DT);
      reinforcementArrived = this.processReinforcementQueues();
    }

    // Compute checksum
    const checksumUnits = this.unitOwnership.getAllUnits().map(u => ({
      id: u.id,
      health: u.health,
      morale: u.morale,
      suppression: u.suppression,
      isFrozen: u.isFrozen,
      isRouting: u.isRouting,
      position: { x: u.simPosition.x, z: u.simPosition.z },
    }));
    const checksum = computeGameStateChecksum(checksumUnits);
    const destroyedUnits = this.destroyedUnits.length > 0 ? this.destroyedUnits : undefined;
    if (destroyedUnits) this.destroyedUnits = [];

    // Broadcast tick update
    this.broadcast({
      type: 'tick_update',
      tick: this.tick,
      commands: validCommands,
      checksum,
      publicState: this.getPublicMatchState(),
      ...(reinforcementArrived ? { reinforcementArrived: true } : {}),
      ...(destroyedUnits ? { destroyedUnits } : {}),
    });

    // Check victory
    const winner = this.economyManager.getVictoryWinner();
    if (winner) {
      this.finishMatch(winner);
      this.broadcast({
        type: 'game_event',
        eventType: 'victory',
        winner,
        score: this.economyManager.getScore(),
      });
    } else if (this.getBattleSecondsRemaining() === 0) {
      const score = this.economyManager.getScore();
      const winner = score.player === score.enemy ? null : score.player > score.enemy ? 'player' : 'enemy';
      this.finishMatch(winner);
      this.broadcast({ type: 'game_event', eventType: 'time_limit', winner, score });
    }
  }

  private transitionToBattle(): void {
    this.phase = GamePhase.Battle;
    this.battleStartedTick = this.tick;

    // Unfreeze all units
    for (const unit of this.unitOwnership.getAllUnits()) {
      unit.setFrozen(false);
    }

    this.broadcast({
      type: 'phase_change',
      phase: 'battle',
    });

    console.log(`[AuthGame] Transitioned to battle phase with ${this.unitOwnership.getAllUnits().length} units`);
  }

  private updateSimulation(dt: number): void {
    // Update units
    for (const unit of this.unitOwnership.getAllUnits()) {
      this.unitOwnership.updateUnit(unit);
      if (unit.health > 0) {
        unit.fixedUpdate(dt);
      }
    }

    this.updateCaptureOwnershipFromPresence();

    // Update managers
    this.economyManager.update(dt);
    this.smokeManager.update(dt);
    this.transportManager.update(dt);
  }

  private updateCaptureOwnershipFromPresence(): void {
    if (!this.currentMap) return;

    for (const zone of this.economyManager.getCaptureZones()) {
      const playerUnits = this.getUnitsInZone(zone, 'player');
      const enemyUnits = this.getUnitsInZone(zone, 'enemy');

      let owner: 'neutral' | 'player' | 'enemy' = 'neutral';
      if (playerUnits.length > 0 && enemyUnits.length === 0) {
        owner = 'player';
      } else if (enemyUnits.length > 0 && playerUnits.length === 0) {
        owner = 'enemy';
      }

      if (owner !== 'neutral' && zone.owner !== owner) {
        zone.owner = owner;
        zone.captureProgress = 100;
      }
    }
  }

  // ─── Command Validation & Execution ───────────────────────────

  private validateCommand(cmd: GameCommand): boolean {
    // Basic validation
    if (!cmd.playerId || cmd.type === undefined || !Array.isArray(cmd.unitIds)) return false;

    if (cmd.type === CommandType.QueueReinforcement) {
      return this.validateQueueReinforcementCommand(cmd);
    }

    if (cmd.type === CommandType.SpawnUnit) {
      return this.validateSpawnCommand(cmd);
    }

    if (cmd.type === CommandType.Mount) {
      return this.validateMountCommand(cmd);
    }

    if (this.liveMatch && cmd.type === CommandType.Unload) {
      return this.validateLiveUnloadCommand(cmd);
    }

    if (cmd.type === CommandType.Move || cmd.type === CommandType.FastMove ||
        cmd.type === CommandType.Reverse || cmd.type === CommandType.AttackMove) {
      if (cmd.unitIds.length === 0 || !this.isValidMapTarget(cmd.targetX, cmd.targetZ)) return false;
    }

    const isLiveAttack = this.liveMatch && cmd.type === CommandType.Attack;
    if (isLiveAttack && !this.validateLiveAttackCommand(cmd)) return false;
    const isReturnFireOrder = cmd.type === CommandType.SetReturnFireOnly;
    if (isReturnFireOrder && (this.phase !== GamePhase.Battle || cmd.unitIds.length === 0 || typeof cmd.value !== 'boolean')) {
      return false;
    }

    // For unit commands, verify unit ownership.
    for (const unitId of cmd.unitIds) {
      const unit = this.unitOwnership.getUnitById(unitId);
      if (!unit) return false;
      if (unit.ownerId !== cmd.playerId && (isLiveAttack || isReturnFireOrder || unit.team !== this.getPlayerTeam(cmd.playerId))) {
        return false;
      }
      if (unit.health <= 0 || (this.liveMatch && unit.isMounted)) return false;
    }

    return true;
  }

  private validateLiveAttackCommand(cmd: GameCommand): boolean {
    if (this.phase !== GamePhase.Battle || cmd.unitIds.length === 0 || !cmd.targetUnitId) return false;

    const target = this.unitOwnership.getUnitById(cmd.targetUnitId);
    const team = this.getPlayerTeam(cmd.playerId);
    return !!target && target.team !== team && target.health > 0 &&
      this.isUnitVisible(target, this.getVisionObservers(team));
  }

  private validateMountCommand(cmd: GameCommand): boolean {
    if ((this.liveMatch && this.phase !== GamePhase.Battle) || cmd.unitIds.length === 0 || !cmd.targetUnitId) return false;
    const transport = this.unitOwnership.getUnitById(cmd.targetUnitId);
    if (!transport || this.transportManager.getAvailableCapacity(transport) <= 0) return false;

    return cmd.unitIds.every((unitId) => {
      const passenger = this.unitOwnership.getUnitById(unitId);
      return !!passenger && passenger.ownerId === cmd.playerId && this.canBoard(passenger, transport);
    });
  }

  private validateLiveUnloadCommand(cmd: GameCommand): boolean {
    return this.phase === GamePhase.Battle && cmd.unitIds.length > 0 && cmd.unitIds.every((unitId) => {
      const transport = this.unitOwnership.getUnitById(unitId);
      return !!transport && transport.ownerId === cmd.playerId && transport.health > 0 &&
        !transport.isMounted && this.getPassengerCount(transport) > 0;
    });
  }

  private canBoard(passenger: SimUnit, transport: SimUnit): boolean {
    return passenger.health > 0 && !passenger.isMounted && !passenger.isGarrisoned &&
      passenger.data?.category === 'INF' && passenger.data.canBeTransported && passenger.transportCapacity === 0 &&
      transport.health > 0 && !transport.isMounted && transport.team === passenger.team;
  }

  private isValidMapTarget(x: unknown, z: unknown): boolean {
    const map = this.currentMap;
    return !!map &&
      typeof x === 'number' && Number.isFinite(x) && Math.abs(x) <= map.width / 2 &&
      typeof z === 'number' && Number.isFinite(z) && Math.abs(z) <= map.height / 2;
  }

  private validateSpawnCommand(cmd: GameCommand): boolean {
    const { playerId, unitType, targetX, targetZ } = cmd;
    if (this.phase !== GamePhase.Setup || cmd.unitIds.length !== 0 ||
        !unitType || targetX === undefined || targetZ === undefined ||
        !this.isValidMapTarget(targetX, targetZ)) return false;

    const unitData = getUnitById(unitType);
    const available = this.remainingDeckUnits.get(playerId)?.get(unitType) ?? 0;
    if (!unitData || available <= 0 || this.economyManager.getCredits(playerId) < unitData.cost) return false;

    const team = this.getPlayerTeam(playerId);
    return this.currentMap?.deploymentZones.some((zone) =>
      zone.team === team && targetX >= zone.minX && targetX <= zone.maxX &&
      targetZ >= zone.minZ && targetZ <= zone.maxZ) ?? false;
  }

  private validateQueueReinforcementCommand(cmd: GameCommand): boolean {
    if (!this.currentMap) return false;
    if (!cmd.unitType || cmd.unitIds.length === 0) return false;

    const entryPointId = cmd.unitIds[0];
    const resupplyPoint = this.currentMap.resupplyPoints.find((point) => point.id === entryPointId);
    if (!resupplyPoint) return false;

    const unitData = getUnitById(cmd.unitType);
    if (!unitData) return false;

    // Manual JSON Mode sessions use fixture decks and may submit orders during setup.
    if (this.liveMatch) {
      if (this.phase !== GamePhase.Battle || cmd.unitIds.length !== 1 ||
          !resupplyPoint.isActive || resupplyPoint.team !== this.getPlayerTeam(cmd.playerId)) return false;
      if ((this.remainingDeckUnits.get(cmd.playerId)?.get(cmd.unitType) ?? 0) <= 0) return false;
      if ((cmd.targetX !== undefined || cmd.targetZ !== undefined) &&
          !this.isValidMapTarget(cmd.targetX, cmd.targetZ)) return false;
      if (cmd.moveType !== undefined && !['normal', 'fast', 'reverse', 'attack'].includes(cmd.moveType)) return false;
    }

    return this.economyManager.getCredits(cmd.playerId) >= unitData.cost;
  }

  private executeCommand(cmd: GameCommand): void {
    switch (cmd.type) {
      case CommandType.Move:
        this.executeMoveCommand(cmd);
        break;
      case CommandType.FastMove:
        this.executeFastMoveCommand(cmd);
        break;
      case CommandType.Reverse:
        this.executeReverseCommand(cmd);
        break;
      case CommandType.Attack:
        this.executeAttackCommand(cmd);
        break;
      case CommandType.AttackMove:
        this.executeAttackMoveCommand(cmd);
        break;
      case CommandType.Stop:
        this.executeStopCommand(cmd);
        break;
      case CommandType.SetReturnFireOnly:
        if (typeof cmd.value === 'boolean') {
          for (const unitId of cmd.unitIds) this.unitOwnership.getUnitById(unitId)?.setReturnFireOnly(cmd.value);
        }
        break;
      case CommandType.SpawnUnit:
        this.executeSpawnCommand(cmd);
        break;
      case CommandType.Mount:
        this.executeMountCommand(cmd);
        break;
      case CommandType.Unload:
        this.executeUnloadCommand(cmd);
        break;
      case CommandType.QueueReinforcement:
        this.executeQueueReinforcementCommand(cmd);
        break;
    }
  }

  private executeMoveCommand(cmd: GameCommand): void {
    if (cmd.targetX === undefined || cmd.targetZ === undefined) return;
    const target = this.getGroundPosition(cmd.targetX, cmd.targetZ);

    for (const unitId of cmd.unitIds) {
      const unit = this.unitOwnership.getUnitById(unitId);
      if (unit) {
        if (cmd.queue) {
          unit.queueMoveCommand(target);
        } else {
          unit.setMoveCommand(target);
        }
      }
    }
  }

  private executeFastMoveCommand(cmd: GameCommand): void {
    if (cmd.targetX === undefined || cmd.targetZ === undefined) return;
    const target = this.getGroundPosition(cmd.targetX, cmd.targetZ);

    for (const unitId of cmd.unitIds) {
      const unit = this.unitOwnership.getUnitById(unitId);
      if (!unit) continue;
      if (cmd.queue) unit.queueFastMoveCommand(target);
      else unit.setFastMoveCommand(target);
    }
  }

  private executeReverseCommand(cmd: GameCommand): void {
    if (cmd.targetX === undefined || cmd.targetZ === undefined) return;
    const target = this.getGroundPosition(cmd.targetX, cmd.targetZ);

    for (const unitId of cmd.unitIds) {
      const unit = this.unitOwnership.getUnitById(unitId);
      if (!unit) continue;
      if (cmd.queue) unit.queueReverseCommand(target);
      else unit.setReverseCommand(target);
    }
  }

  private executeAttackCommand(cmd: GameCommand): void {
    if (!cmd.targetUnitId) return;
    const targetUnit = this.unitOwnership.getUnitById(cmd.targetUnitId);
    if (!targetUnit) return;

    for (const unitId of cmd.unitIds) {
      const unit = this.unitOwnership.getUnitById(unitId);
      if (!unit) continue;
      if (cmd.queue) unit.queueAttackCommand(targetUnit);
      else unit.setAttackCommand(targetUnit);
    }
  }

  private executeAttackMoveCommand(cmd: GameCommand): void {
    if (cmd.targetX === undefined || cmd.targetZ === undefined) return;
    const target = this.getGroundPosition(cmd.targetX, cmd.targetZ);

    for (const unitId of cmd.unitIds) {
      const unit = this.unitOwnership.getUnitById(unitId);
      if (!unit) continue;
      if (cmd.queue) unit.queueAttackMoveCommand(target);
      else unit.setAttackMoveCommand(target);
    }
  }

  private executeStopCommand(cmd: GameCommand): void {
    for (const unitId of cmd.unitIds) {
      const unit = this.unitOwnership.getUnitById(unitId);
      if (unit) unit.clearCommands();
    }
  }

  private executeSpawnCommand(cmd: GameCommand): void {
    if (!cmd.unitType) return;
    if (cmd.targetX === undefined || cmd.targetZ === undefined) return;

    const unitData = getUnitById(cmd.unitType);
    const remaining = this.remainingDeckUnits.get(cmd.playerId);
    if (!unitData || !remaining) return;

    // Check the issuing player's credits.
    if (!this.economyManager.spendCredits(cmd.playerId, unitData.cost)) {
      console.warn(`[AuthGame] Insufficient credits for ${cmd.unitType}`);
      return;
    }

    this.spawnUnit({
      id: `unit_${this.nextUnitId++}`,
      name: unitData.name,
      unitType: unitData.id,
      team: this.getPlayerTeam(cmd.playerId),
      ownerId: cmd.playerId,
      position: this.getGroundPosition(cmd.targetX, cmd.targetZ),
      maxHealth: unitData.health,
      speed: unitData.speed.offRoad,
      rotationSpeed: unitData.speed.rotation,
      unitData,
    });
    remaining.set(cmd.unitType, (remaining.get(cmd.unitType) ?? 0) - 1);
  }

  private executeMountCommand(cmd: GameCommand): void {
    const transport = cmd.targetUnitId ? this.unitOwnership.getUnitById(cmd.targetUnitId) : null;
    if (!transport) return;
    for (const unitId of cmd.unitIds) {
      this.unitOwnership.getUnitById(unitId)?.setMountCommand(transport);
    }
  }

  private executeUnloadCommand(cmd: GameCommand): void {
    for (const unitId of cmd.unitIds) {
      const unit = this.unitOwnership.getUnitById(unitId);
      if (unit) this.unloadAll(unit);
    }
  }

  private executeQueueReinforcementCommand(cmd: GameCommand): void {
    if (!this.currentMap || !cmd.unitType || cmd.unitIds.length === 0) return;

    const entryPointId = cmd.unitIds[0];
    const resupplyPoint = this.currentMap.resupplyPoints.find((point) => point.id === entryPointId);
    if (!resupplyPoint) return;

    const unitData = getUnitById(cmd.unitType);
    if (!unitData) return;

    const remaining = this.remainingDeckUnits.get(cmd.playerId);
    if (this.liveMatch && !remaining) return;

    if (!this.economyManager.spendCredits(cmd.playerId, unitData.cost)) {
      return;
    }

    const order: ReinforcementOrder = {
      playerId: cmd.playerId,
      unitData,
      point: resupplyPoint,
      destination: cmd.targetX !== undefined && cmd.targetZ !== undefined
        ? this.getGroundPosition(cmd.targetX, cmd.targetZ)
        : null,
      moveType: cmd.moveType,
    };

    if (this.liveMatch && remaining) {
      remaining.set(unitData.id, (remaining.get(unitData.id) ?? 0) - 1);
      const queue = this.reinforcementQueues.get(resupplyPoint.id) ?? [];
      const previousArrival = queue.at(-1)?.arrivalTick ?? this.tick;
      const arrivalTick = Math.max(this.tick, previousArrival) + this.REINFORCEMENT_DELAY_TICKS;
      queue.push({ ...order, arrivalTick });
      this.reinforcementQueues.set(resupplyPoint.id, queue);
      return;
    }

    this.spawnReinforcement(order);
  }

  private processReinforcementQueues(): boolean {
    let arrived = false;
    for (const [entryPointId, queue] of this.reinforcementQueues) {
      const order = queue[0];
      if (!order || order.arrivalTick > this.tick) continue;

      queue.shift();
      if (queue.length === 0) this.reinforcementQueues.delete(entryPointId);
      this.spawnReinforcement(order);
      arrived = true;
    }
    return arrived;
  }

  private spawnReinforcement({ playerId, unitData, point, destination, moveType }: ReinforcementOrder): void {
    const unit = this.spawnUnit({
      id: `unit_${this.nextUnitId++}`,
      name: unitData.name,
      unitType: unitData.id,
      team: this.getPlayerTeam(playerId),
      ownerId: playerId,
      position: this.getGroundPosition(point.x, point.z),
      maxHealth: unitData.health,
      speed: unitData.speed.offRoad,
      rotationSpeed: unitData.speed.rotation,
      unitData,
    });

    if (this.liveMatch) unit.setFrozen(false);
    if (!destination) return;

    switch (moveType) {
      case 'fast':
        unit.setFastMoveCommand(destination);
        break;
      case 'reverse':
        unit.setReverseCommand(destination);
        break;
      case 'attack':
        unit.setAttackMoveCommand(destination);
        break;
      default:
        unit.setMoveCommand(destination);
        break;
    }
  }

  // ─── Unit Management ──────────────────────────────────────────

  spawnUnit(config: SimUnitConfig): SimUnit {
    const unit = new SimUnit(config, this);
    this.unitOwnership.registerUnit(unit);

    return unit;
  }

  // ─── SimGameContext Implementation ────────────────────────────

  getElevationAt(x: number, z: number): number {
    return getTerrainElevation(this.currentMap, x, z);
  }

  private getGroundPosition(x: number, z: number): THREE.Vector3 {
    return new THREE.Vector3(x, this.getElevationAt(x, z), z);
  }

  getTerrainAt(x: number, z: number): TerrainCell | null {
    if (!this.currentMap) return null;

    const terrain = this.currentMap.terrain;
    const cellSize = this.currentMap.cellSize;

    const gridX = Math.floor(x / cellSize + terrain[0]!.length / 2);
    const gridZ = Math.floor(z / cellSize + terrain.length / 2);

    if (gridZ < 0 || gridZ >= terrain.length || gridX < 0 || gridX >= terrain[0]!.length) {
      return null;
    }

    return terrain[gridZ]?.[gridX] ?? null;
  }

  getWeaponData(id: string): WeaponData | undefined {
    return getWeaponById(id);
  }

  getUnitData(id: string): UnitData | undefined {
    return getUnitById(id);
  }

  getUnitsInRadius(position: THREE.Vector3, radius: number, team?: 'player' | 'enemy'): SimUnit[] {
    return this.unitOwnership.getUnitsInRadius(position, radius, team);
  }

  getAllUnits(team: 'player' | 'enemy'): SimUnit[] {
    return this.unitOwnership.getAllUnits(team);
  }

  getVisibleEnemyUnits(team: SimUnit['team']): SimUnit[] {
    const observers = this.getVisionObservers(team);
    const opponent = team === 'player' ? 'enemy' : 'player';
    return this.getAllUnits(opponent).filter((unit) => unit.health > 0 && this.isUnitVisible(unit, observers));
  }

  canAutoEngage(attacker: SimUnit, target: SimUnit): boolean {
    if (this.liveMatch) return this.getAttackVisibility(attacker, target) === 'clear';
    return this.isUnitVisible(target, this.getVisionObservers(attacker.team));
  }

  getAttackVisibility(attacker: SimUnit, target: SimUnit): AttackVisibility {
    if (!this.liveMatch) return 'clear';
    if (!this.isUnitVisible(target, this.getVisionObservers(attacker.team))) return 'hidden';
    return hasTerrainLineOfSight(this.currentMap, attacker.simPosition, target.simPosition) ? 'clear' : 'blocked';
  }

  private getVisionObservers(team: SimUnit['team']): VisionObserver[] {
    return this.getAllUnits(team).filter((unit) => unit.health > 0 && !unit.isMounted).map((unit) => ({
      position: unit.simPosition,
      rangeSquared: (unit.data ? getVisionRadiusForOptics(unit.data.optics) : 50) ** 2,
    }));
  }

  private isUnitVisible(target: SimUnit, observers: readonly VisionObserver[]): boolean {
    if (target.isMounted) return false;
    return observers.some(({ position, rangeSquared }) => {
      const dx = position.x - target.simPosition.x;
      const dz = position.z - target.simPosition.z;
      return dx * dx + dz * dz <= rangeSquared &&
        (!this.liveMatch || hasTerrainLineOfSight(this.currentMap, position, target.simPosition));
    });
  }

  destroyUnit(unit: SimUnit): void {
    if (this.unitOwnership.getUnitById(unit.id) !== unit) return;
    this.unitOwnership.unregisterUnit(unit);
    if (this.liveMatch) {
      const opponent = unit.team === 'player' ? 'enemy' : 'player';
      const { x, y, z } = unit.simPosition;
      this.destroyedUnits.push({
        unitId: unit.id,
        team: unit.team,
        visibleToOpponent: this.isUnitVisible(unit, this.getVisionObservers(opponent)),
        x, y, z,
      });
    }

    if (unit.mountedIn) this.transportManager.removePassenger(unit, unit.mountedIn);
    for (const passenger of this.transportManager.onTransportDestroyed(unit)) {
      this.placeUnloadedPassenger(passenger);
    }

    console.log(`[AuthGame] Unit ${unit.name} (${unit.id}) destroyed`);
  }

  findPath(from: THREE.Vector3, to: THREE.Vector3): THREE.Vector3[] | null {
    return this.currentMap ? getGroundNavigation(this.currentMap).findPath(from, to) : [to.clone()];
  }

  findNearestReachablePosition(from: THREE.Vector3, to: THREE.Vector3, maxRadius: number): THREE.Vector3 | null {
    return this.currentMap ? getGroundNavigation(this.currentMap).findNearestReachablePosition(from, to, maxRadius) : to.clone();
  }

  findNearestBuilding(position: THREE.Vector3, radius: number): Building | null {
    return this.buildingManager.findNearestBuilding(position, radius);
  }

  hasBuildingCapacity(building: Building): boolean {
    return this.buildingManager.hasCapacity(building);
  }

  tryGarrison(unit: SimUnit, building: Building): boolean {
    return this.buildingManager.tryGarrison(unit, building);
  }

  ungarrison(unit: SimUnit, building: Building): THREE.Vector3 | null {
    return this.buildingManager.ungarrison(unit, building);
  }

  spawnDefensiveStructure(unit: SimUnit): Building | null {
    // Check for heavy weapons
    const unitData = getUnitById(unit.unitType);
    const isHeavy = unitData?.weapons?.some(w => {
      const wData = getWeaponById(w.weaponId);
      return (wData as any)?.tags?.includes('heavy');
    }) ?? false;

    return this.buildingManager.spawnDefensiveStructure(
      unit.simPosition,
      unit.simRotationY,
      isHeavy,
    );
  }

  tryMount(passenger: SimUnit, transport: SimUnit): boolean {
    return (!this.liveMatch || this.canBoard(passenger, transport)) && this.transportManager.tryMount(passenger, transport);
  }

  getPassengerCount(transport: SimUnit): number {
    return this.transportManager.getPassengers(transport).length;
  }

  unloadAll(transport: SimUnit): SimUnit[] {
    const passengers = this.transportManager.unloadAll(transport);
    for (const passenger of passengers) this.placeUnloadedPassenger(passenger);
    return passengers;
  }

  private placeUnloadedPassenger(passenger: SimUnit): void {
    const position = passenger.simPosition;
    if (this.currentMap) {
      const { width, height } = this.currentMap;
      position.x = THREE.MathUtils.clamp(position.x, -width / 2, width / 2);
      position.z = THREE.MathUtils.clamp(position.z, -height / 2, height / 2);
    }
    position.y = this.getElevationAt(position.x, position.z);
    this.unitOwnership.updateUnit(passenger);
  }

  isPositionOnNavMesh(x: number, z: number): boolean {
    return !this.currentMap || getGroundNavigation(this.currentMap).contains({ x, z });
  }

  isFogOfWarEnabled(): boolean {
    // Server always has full visibility (no fog)
    return false;
  }

  isPositionVisible(_x: number, _z: number): boolean {
    return true;
  }

  // ─── Helpers ──────────────────────────────────────────────────

  private getUnitsInZone(
    zone: { x: number; z: number; width: number; height: number },
    team: 'player' | 'enemy',
  ): Array<{ id: string; x: number; z: number }> {
    const units = this.unitOwnership.getAllUnits(team);
    const result: Array<{ id: string; x: number; z: number }> = [];

    for (const unit of units) {
      if (unit.health <= 0 || unit.isMounted) continue;
      const dx = unit.simPosition.x - zone.x;
      const dz = unit.simPosition.z - zone.z;
      if (Math.abs(dx) <= zone.width / 2 && Math.abs(dz) <= zone.height / 2) {
        result.push({ id: unit.id, x: unit.simPosition.x, z: unit.simPosition.z });
      }
    }

    return result;
  }

  /** Map player ID to team. Override this for actual team assignment. */
  private playerTeams: Map<string, 'player' | 'enemy'> = new Map();

  registerPlayerEconomy(playerId: string, team: 'player' | 'enemy'): void {
    this.economyManager.registerPlayer(playerId, team);
  }

  registerPlayerDeck(playerId: string, deck: DeckData): void {
    const counts = new Map<string, number>();
    for (const card of deck.units) {
      counts.set(card.unitId, (counts.get(card.unitId) ?? 0) + card.quantity);
    }
    this.remainingDeckUnits.set(playerId, counts);
  }

  getPlayerInventory(playerId: string): AuthoritativePlayerInventory {
    return {
      credits: this.economyManager.getCredits(playerId),
      remainingByUnitType: Object.fromEntries(this.remainingDeckUnits.get(playerId) ?? []),
    };
  }

  setPlayerTeam(playerId: string, team: 'player' | 'enemy'): void {
    this.playerTeams.set(playerId, team);
  }

  private getPlayerTeam(playerId: string): 'player' | 'enemy' {
    return this.playerTeams.get(playerId) ?? 'player';
  }

  // ─── Game State Queries ───────────────────────────────────────

  getTick(): number { return this.tick; }
  getPhase(): GamePhase { return this.phase; }
  getScore() { return this.economyManager.getScore(); }
  getCaptureZones() { return this.economyManager.getCaptureZones(); }
  getVictoryWinner(): 'player' | 'enemy' | null { return this.winner ?? this.economyManager.getVictoryWinner(); }
  getUnitCount(): number { return this.unitOwnership.getAllUnits().length; }

  getPublicMatchState(): PublicMatchState {
    const zonePresences = new Map(
      this.economyManager.getZonePresences().map((presence) => [presence.zoneId, presence]),
    );

    const battleSecondsRemaining = this.getBattleSecondsRemaining();
    return {
      tick: this.tick,
      phase: this.phase,
      score: this.economyManager.getScore(),
      captureZones: this.economyManager.getCaptureZones().map((zone) => ({
        id: zone.id,
        owner: zone.owner,
        captureProgress: zone.captureProgress,
        pointsPerTick: zone.pointsPerTick,
        objectiveType: zone.objectiveType ?? 'capture',
        isContested: zonePresences.get(zone.id)?.isContested ?? false,
      })),
      victory: this.winner,
      ...(battleSecondsRemaining === undefined ? {} : { battleSecondsRemaining }),
    };
  }

  private getBattleSecondsRemaining(): number | undefined {
    if (this.phase !== GamePhase.Battle || this.battleStartedTick === undefined || this.battleTimeLimitSeconds === undefined) {
      return undefined;
    }
    const elapsed = (this.tick - this.battleStartedTick) / this.TICK_RATE;
    return Math.max(0, Math.ceil(this.battleTimeLimitSeconds - elapsed));
  }

  /** Get the full simulation state for diagnostics. */
  getStateSnapshot(): object {
    return {
      type: 'state_snapshot',
      tick: this.tick,
      units: this.unitOwnership.getAllUnits().map(serializeUnitState),
      publicState: this.getPublicMatchState(),
      economy: {
        playerCredits: this.economyManager.getPlayerCredits(),
        enemyCredits: this.economyManager.getEnemyCredits(),
      },
    };
  }

  /** Clean up all resources */
  dispose(): void {
    this.stop();
    this.reinforcementQueues.clear();
    this.unitOwnership.clear();
    this.smokeManager.clear();
    this.transportManager.clear();
    this.buildingManager.clear();
  }
}

export function serializeUnitState(unit: SimUnit): AuthoritativeUnitState {
  return {
    id: unit.id,
    unitType: unit.unitType,
    team: unit.team,
    ownerId: unit.ownerId,
    x: unit.simPosition.x,
    y: unit.simPosition.y,
    z: unit.simPosition.z,
    health: unit.health,
    morale: unit.morale,
    rotationY: unit.simRotationY,
  };
}
