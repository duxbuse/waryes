/**
 * AuthoritativeGame - Headless game simulation for server and local matches.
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
import type { AttackVisibility, SimGameContext } from '../core/SimGameContext';
import { GamePhase } from '../core/GamePhase';
import { SimUnit } from './SimUnit';
import type { SimUnitConfig } from './SimUnit';
import { getMatchRules, MatchClock, type MatchRules } from './MatchRules';
import { SimEconomyManager, countUnitsInZone } from './SimEconomyManager';
import { SimSmokeManager } from './SimSmokeManager';
import { SimTransportManager } from './SimTransportManager';
import { SimBuildingManager } from './SimBuildingManager';
import { SimUnitOwnershipManager } from './SimUnitOwnershipManager';
import { getTravelElevation } from './BridgeTravelElevation';
import { getGroundNavigation, removeGroundBuilding } from './GroundNavigation';
import { findBuildingExitPosition } from './BuildingAccess';
import { hasTerrainLineOfSight } from './TerrainLineOfSight';
import { DeterministicRNG } from '../utils/DeterministicRNG';
import { computeGameStateChecksum } from '../multiplayer/StateChecksum';
import type { GameCommand } from '../multiplayer/CommandProtocol';
import { CommandType } from '../multiplayer/CommandProtocol';
import type {
  AuthoritativePlayerInventory,
  AuthoritativePublicState as PublicMatchState,
  AuthoritativeUnitState,
} from '../multiplayer/AuthoritativeState';
import type { GameMap, TerrainCell, Building, WeaponData, UnitData, DeckData, ResupplyPoint } from '../data/types';

export type {
  AuthoritativeCaptureZoneState as PublicCaptureZoneState,
  AuthoritativePublicState as PublicMatchState,
} from '../multiplayer/AuthoritativeState';

interface TickEvent {
  type: 'tick_update';
  tick: number;
  commands: GameCommand[];
  reinforcementArrived?: true;
  destroyedUnits?: UnitDestruction[];
  impacts?: SimulationImpact[];
}

type MatchEvent =
  | { type: 'phase_change'; phase: 'deployment'; deploymentDuration: number }
  | { type: 'phase_change'; phase: 'battle' }
  | { type: 'game_event'; eventType: 'victory'; winner: 'player' | 'enemy'; score: PublicMatchState['score'] }
  | { type: 'game_event'; eventType: 'time_limit'; winner: 'player' | 'enemy' | null; score: PublicMatchState['score'] };

export type SimulationEvent = MatchEvent | TickEvent;
export type AuthoritativeGameMessage = MatchEvent | (TickEvent & { checksum: number; publicState: PublicMatchState });
export type BroadcastFn = (message: AuthoritativeGameMessage) => void;

/** Configuration for creating an authoritative game */
export interface SimulationData {
  getUnitById(id: string): UnitData | undefined;
  getWeaponById(id: string): WeaponData | undefined;
}

export interface AuthoritativeGameConfig {
  data: SimulationData;
  mapSeed: number;
  mapSize: 'small' | 'medium' | 'large';
  broadcast: BroadcastFn;
  rules?: Partial<MatchRules>;
  /** Only for the in-process local presentation adapter, never sent to online players. */
  emitImpacts?: boolean;
  victoryPoints?: number;
  battleTimeLimitSeconds?: number;
}

/** Local drivers request a player snapshot on demand, independently of simulation frequency. */
interface LocalGameConfig extends Omit<AuthoritativeGameConfig, 'broadcast'> {
  onEvent: (message: SimulationEvent) => void;
}

interface ReinforcementOrder {
  playerId: string;
  unitData: UnitData;
  point: ResupplyPoint;
  destination: THREE.Vector3 | null;
  moveType: GameCommand['moveType'];
  arrivalTick: number;
}

export interface SimulationImpact {
  sourceId: string;
  targetId: string;
  x: number;
  y: number;
  z: number;
  damage: number;
  destroyed: boolean;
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
  followExactWaypoints = false;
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
  private impacts: SimulationImpact[] | undefined;

  // Tick state
  private tick = 0;
  private readonly TICK_RATE = 60; // Hz
  private readonly TICK_DT = 1 / 60;
  private tickInterval: ReturnType<typeof setInterval> | null = null;
  private commandBuffer: GameCommand[] = []; // Commands received for current/next tick
  private winner: 'player' | 'enemy' | null = null;

  // Broadcasting
  private readonly publishMatch: (message: MatchEvent) => void;
  private readonly publishTick: (message: TickEvent) => void;
  private readonly data: SimulationData;

  // Deployment
  private readonly DEPLOYMENT_DURATION = 60; // seconds
  private deploymentTimer = 0;
  private readonly remainingDeckUnits = new Map<string, Map<string, number>>();

  private battleStartedTick: number | undefined;
  private readonly clock: MatchClock;
  private readonly REINFORCEMENT_DELAY_TICKS = 3 * this.TICK_RATE;
  private readonly reinforcementQueues = new Map<string, ReinforcementOrder[]>();

  constructor(config: AuthoritativeGameConfig | LocalGameConfig) {
    this._rng = new DeterministicRNG(config.mapSeed);
    if ('onEvent' in config) {
      this.publishMatch = this.publishTick = config.onEvent;
    } else {
      this.publishMatch = config.broadcast;
      this.publishTick = message => config.broadcast({
        ...message,
        checksum: computeGameStateChecksum(this.unitOwnership.getAllUnits()),
        publicState: this.getPublicMatchState(),
      });
    }
    if (config.emitImpacts) this.impacts = [];
    this.data = config.data;
    const rules = getMatchRules(config.mapSize, {
      ...config.rules,
      ...(config.victoryPoints !== undefined ? { victoryPoints: config.victoryPoints } : {}),
      ...(config.battleTimeLimitSeconds !== undefined ? { durationSeconds: config.battleTimeLimitSeconds } : {}),
    });
    this.clock = new MatchClock(rules);

    // Initialize managers
    this.economyManager = new SimEconomyManager(rules);
    this.smokeManager = new SimSmokeManager();
    this.transportManager = new SimTransportManager(() => this._rng.next());
    this.buildingManager = new SimBuildingManager(() => this._rng.next());
    this.unitOwnership = new SimUnitOwnershipManager(50);
  }

  /** Initialize the game with a generated map */
  initialize(map: GameMap): void {
    this.currentMap = map;
    this.followExactWaypoints = Boolean(map.countryside || map.urban);
    this.battleStartedTick = undefined;
    this.clock.overtime = false;
    this.winner = null;
    this.destroyedUnits.length = 0;
    this.reinforcementQueues.clear();

    // Initialize economy with capture zones
    this.economyManager.initialize(
      map.captureZones,
      (zone, team) => countUnitsInZone(zone, this.unitOwnership.getAllUnits(team)),
    );

    // Initialize buildings
    if (map.buildings.length > 0) {
      this.buildingManager.initialize(map.buildings);
    }

    this.phase = GamePhase.Setup;
    this.deploymentTimer = this.DEPLOYMENT_DURATION;

    this.publishMatch({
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
    const commands = this.commandBuffer;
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

    const destroyedUnits = this.destroyedUnits.length > 0 ? this.destroyedUnits : undefined;
    if (destroyedUnits) this.destroyedUnits = [];
    const impacts = this.impacts?.length ? this.impacts : undefined;
    if (impacts) this.impacts = [];

    // Broadcast tick update
    this.publishTick({
      type: 'tick_update',
      tick: this.tick,
      commands: validCommands,
      ...(reinforcementArrived ? { reinforcementArrived: true } : {}),
      ...(destroyedUnits ? { destroyedUnits } : {}),
      ...(impacts ? { impacts } : {}),
    });

    // Check victory
    const winner = this.economyManager.getVictoryWinner();
    if (winner) {
      this.finishMatch(winner);
      this.publishMatch({
        type: 'game_event',
        eventType: 'victory',
        winner,
        score: this.economyManager.getScore(),
      });
    } else if (this.getBattleSecondsRemaining() === 0) {
      const score = this.economyManager.getScore();
      const winner = score.player === score.enemy ? null : score.player > score.enemy ? 'player' : 'enemy';
      this.finishMatch(winner);
      this.publishMatch({ type: 'game_event', eventType: 'time_limit', winner, score });
    }
  }

  private transitionToBattle(): void {
    this.phase = GamePhase.Battle;
    this.battleStartedTick = this.tick;

    // Unfreeze all units
    for (const unit of this.unitOwnership.getAllUnits()) {
      unit.setFrozen(false);
    }

    this.publishMatch({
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
        unit.decrementSpawnProtection(dt);
        unit.fixedUpdate(dt);
        unit.updateIdleActions(dt);
      }
    }

    // Update managers
    this.economyManager.update(dt);
    const elapsed = this.getBattleSecondsElapsed();
    if (elapsed >= this.clock.rules.durationSeconds) {
      this.clock.checkOvertime(elapsed, this.getScore(), this.getCaptureZones());
    }
    this.smokeManager.update(dt);
    this.transportManager.update(dt);
    this.buildingManager.clearPendingEvents();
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

    if (cmd.type === CommandType.Unload) {
      return this.validateUnloadCommand(cmd);
    }

    if (cmd.type === CommandType.Garrison || cmd.type === CommandType.Ungarrison ||
        (cmd.type === CommandType.Attack && cmd.buildingId !== undefined)) {
      return this.validateBuildingCommand(cmd);
    }

    if (cmd.type === CommandType.Move || cmd.type === CommandType.FastMove ||
        cmd.type === CommandType.Reverse || cmd.type === CommandType.AttackMove) {
      if (cmd.unitIds.length === 0 || !this.isValidMapTarget(cmd.targetX, cmd.targetZ)) return false;
    }

    if (cmd.type === CommandType.Attack && !this.validateAttackCommand(cmd)) return false;
    if (cmd.type === CommandType.SetReturnFireOnly &&
        (this.phase !== GamePhase.Battle || cmd.unitIds.length === 0 || typeof cmd.value !== 'boolean')) {
      return false;
    }

    // For unit commands, verify unit ownership.
    for (const unitId of cmd.unitIds) {
      const unit = this.unitOwnership.getUnitById(unitId);
      if (!unit || unit.ownerId !== cmd.playerId || unit.health <= 0 || unit.isMounted) return false;
    }

    return true;
  }

  private validateAttackCommand(cmd: GameCommand): boolean {
    if (this.phase !== GamePhase.Battle || cmd.unitIds.length === 0 || !cmd.targetUnitId) return false;

    const target = this.unitOwnership.getUnitById(cmd.targetUnitId);
    const team = this.getPlayerTeam(cmd.playerId);
    return !!target && target.team !== team && target.health > 0 &&
      this.isUnitVisible(target, this.getAllUnits(team));
  }

  private validateBuildingCommand(cmd: GameCommand): boolean {
    if (this.phase !== GamePhase.Battle || cmd.unitIds.length === 0) return false;
    const building = typeof cmd.buildingId === 'string' ? this.buildingManager.getBuildingById(cmd.buildingId) : undefined;
    if (cmd.type === CommandType.Garrison && (!building || !this.buildingManager.hasCapacity(building))) return false;
    if (cmd.type === CommandType.Attack && (!building || !this.canDamageBuilding(building) || cmd.targetUnitId)) return false;

    return cmd.unitIds.every(id => {
      const unit = this.unitOwnership.getUnitById(id);
      if (!unit || unit.ownerId !== cmd.playerId || unit.health <= 0 || unit.isMounted) return false;
      if (cmd.type === CommandType.Attack) return unit.canAttackBuildings();
      if (cmd.type === CommandType.Ungarrison) return unit.isGarrisoned;
      return unit.data?.category === 'INF' && !unit.isGarrisoned;
    });
  }

  private validateMountCommand(cmd: GameCommand): boolean {
    if (this.phase !== GamePhase.Battle || cmd.unitIds.length === 0 || !cmd.targetUnitId) return false;
    const transport = this.unitOwnership.getUnitById(cmd.targetUnitId);
    if (!transport || this.transportManager.getAvailableCapacity(transport) <= 0) return false;

    return cmd.unitIds.every((unitId) => {
      const passenger = this.unitOwnership.getUnitById(unitId);
      return !!passenger && passenger.ownerId === cmd.playerId && this.canBoard(passenger, transport);
    });
  }

  private validateUnloadCommand(cmd: GameCommand): boolean {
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

    const unitData = this.data.getUnitById(unitType);
    const available = this.remainingDeckUnits.get(playerId)?.get(unitType) ?? 0;
    if (!unitData || available <= 0 || this.economyManager.getCredits(playerId) < unitData.cost) return false;

    const team = this.getPlayerTeam(playerId);
    return this.currentMap?.deploymentZones.some((zone) =>
      zone.team === team && targetX >= zone.minX && targetX <= zone.maxX &&
      targetZ >= zone.minZ && targetZ <= zone.maxZ) ?? false;
  }

  private validateQueueReinforcementCommand(cmd: GameCommand): boolean {
    if (!this.currentMap || this.phase !== GamePhase.Battle || !cmd.unitType || cmd.unitIds.length !== 1) return false;

    const entryPointId = cmd.unitIds[0];
    const resupplyPoint = this.currentMap.resupplyPoints.find((point) => point.id === entryPointId);
    if (!resupplyPoint?.isActive || resupplyPoint.team !== this.getPlayerTeam(cmd.playerId)) return false;

    const unitData = this.data.getUnitById(cmd.unitType);
    if (!unitData) return false;
    if ((this.remainingDeckUnits.get(cmd.playerId)?.get(cmd.unitType) ?? 0) <= 0) return false;
    if ((cmd.targetX !== undefined || cmd.targetZ !== undefined) &&
        !this.isValidMapTarget(cmd.targetX, cmd.targetZ)) return false;
    if (cmd.moveType !== undefined && !['normal', 'fast', 'reverse', 'attack'].includes(cmd.moveType)) return false;

    const cost = this.economyManager.getReinforcementCost(cmd.playerId, unitData.cost);
    return this.economyManager.getCredits(cmd.playerId) >= cost;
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
      case CommandType.Garrison:
      case CommandType.Ungarrison:
        this.executeGarrisonCommand(cmd);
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
    if (cmd.buildingId !== undefined) {
      const building = this.buildingManager.getBuildingById(cmd.buildingId);
      if (!building || !this.canDamageBuilding(building)) return;
      for (const unitId of cmd.unitIds) {
        this.unitOwnership.getUnitById(unitId)?.setAttackBuildingCommand(building, cmd.queue);
      }
      return;
    }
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

  private executeGarrisonCommand(cmd: GameCommand): void {
    const building = cmd.buildingId === undefined ? undefined : this.buildingManager.getBuildingById(cmd.buildingId);
    for (const unitId of cmd.unitIds) {
      const unit = this.unitOwnership.getUnitById(unitId);
      if (cmd.type === CommandType.Ungarrison) unit?.setUngarrisonCommand();
      else if (unit && building && this.buildingManager.hasCapacity(building)) unit.setGarrisonCommand(building);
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

    const unitData = this.data.getUnitById(cmd.unitType);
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

    const unitData = this.data.getUnitById(cmd.unitType);
    if (!unitData) return;

    const remaining = this.remainingDeckUnits.get(cmd.playerId);
    if (!remaining || !this.economyManager.spendReinforcement(cmd.playerId, unitData.cost)) return;

    remaining.set(unitData.id, (remaining.get(unitData.id) ?? 0) - 1);
    const queue = this.reinforcementQueues.get(resupplyPoint.id) ?? [];
    const previousArrival = queue.at(-1)?.arrivalTick ?? this.tick;
    queue.push({
      arrivalTick: Math.max(this.tick, previousArrival) + this.REINFORCEMENT_DELAY_TICKS,
      playerId: cmd.playerId,
      unitData,
      point: resupplyPoint,
      destination: cmd.targetX !== undefined && cmd.targetZ !== undefined
        ? this.getGroundPosition(cmd.targetX, cmd.targetZ)
        : null,
      moveType: cmd.moveType,
    });
    this.reinforcementQueues.set(resupplyPoint.id, queue);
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

    unit.setFrozen(false);
    unit.setSpawnProtection(this.clock.rules.reinforcementProtectionSeconds);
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
    const serial = /^unit_(\d+)$/.exec(config.id);
    if (serial) this.nextUnitId = Math.max(this.nextUnitId, Number(serial[1]) + 1);
    const unit = new SimUnit(config, this);
    this.unitOwnership.registerUnit(unit);

    return unit;
  }

  // ─── SimGameContext Implementation ────────────────────────────

  getElevationAt(x: number, z: number): number {
    return getTravelElevation(this.currentMap, x, z);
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
    return this.data.getWeaponById(id);
  }

  getUnitData(id: string): UnitData | undefined {
    return this.data.getUnitById(id);
  }

  getUnitsInRadius(position: THREE.Vector3, radius: number, team?: 'player' | 'enemy'): SimUnit[] {
    return this.unitOwnership.getUnitsInRadius(position, radius, team);
  }

  getAllUnits(team: 'player' | 'enemy'): SimUnit[] {
    return this.unitOwnership.getAllUnits(team);
  }

  getVisibleEnemyUnits(team: SimUnit['team']): SimUnit[] {
    const observers = this.getAllUnits(team);
    const opponent = team === 'player' ? 'enemy' : 'player';
    return this.getAllUnits(opponent).filter((unit) => unit.health > 0 && this.isUnitVisible(unit, observers));
  }

  canAutoEngage(attacker: SimUnit, target: SimUnit): boolean {
    return this.getAttackVisibility(attacker, target) === 'clear';
  }

  getAttackVisibility(attacker: SimUnit, target: SimUnit): AttackVisibility {
    if (!this.isUnitVisible(target, this.getAllUnits(attacker.team))) return 'hidden';
    return hasTerrainLineOfSight(this.currentMap, attacker.simPosition, target.simPosition) ? 'clear' : 'blocked';
  }

  private isUnitVisible(target: SimUnit, observers: readonly SimUnit[]): boolean {
    if (target.isMounted) return false;
    // Read current positions directly so moving, mounting or losing an observer
    // immediately changes visibility without rebuilding a second team roster.
    for (const unit of observers) {
      if (unit.health <= 0 || unit.isMounted) continue;
      const dx = unit.simPosition.x - target.simPosition.x;
      const dz = unit.simPosition.z - target.simPosition.z;
      if (dx * dx + dz * dz > unit.visionRangeSquared) continue;
      if (hasTerrainLineOfSight(this.currentMap, unit.simPosition, target.simPosition)) return true;
    }
    return false;
  }

  recordImpact(source: SimUnit, target: SimUnit, damage: number): void {
    if (!this.impacts) return;
    const { x, y, z } = target.simPosition;
    this.impacts.push({ sourceId: source.id, targetId: target.id, x, y, z, damage, destroyed: target.health === 0 });
  }

  destroyUnit(unit: SimUnit): void {
    if (this.unitOwnership.getUnitById(unit.id) !== unit) return;
    this.unitOwnership.unregisterUnit(unit);
    if (unit.garrisonedBuilding) this.buildingManager.removeOccupant(unit, unit.garrisonedBuilding);
    const opponent = unit.team === 'player' ? 'enemy' : 'player';
    const { x, y, z } = unit.simPosition;
    this.destroyedUnits.push({
      unitId: unit.id,
      team: unit.team,
      visibleToOpponent: this.isUnitVisible(unit, this.getAllUnits(opponent)),
      x, y, z,
    });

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
    const exit = this.currentMap?.urban
      ? findBuildingExitPosition(this.currentMap, building, unit.garrisonAccessPoint ?? unit.simPosition)
      : undefined;
    return this.buildingManager.ungarrison(unit, building, exit);
  }

  private canDamageBuilding(building: Building): boolean {
    return !!this.currentMap?.urban && building.urbanBlockId !== undefined && !building.destroyed;
  }

  damageBuilding(building: Building, damage: number): void {
    const map = this.currentMap;
    if (map && this.canDamageBuilding(building) && this.buildingManager.damageBuilding(building, damage)) {
      removeGroundBuilding(map, building);
    }
  }

  getDestroyedBuildingIds(): readonly string[] {
    return this.buildingManager.getDestroyedBuildingIds();
  }

  serializeUnitState(unit: SimUnit): AuthoritativeUnitState {
    const state = serializeUnitState(unit);
    if (unit.garrisonedBuilding) {
      const id = this.buildingManager.getBuildingId(unit.garrisonedBuilding);
      if (id !== undefined) state.garrisonedBuildingId = id;
    }
    return state;
  }

  spawnDefensiveStructure(unit: SimUnit): Building | null {
    // Check for heavy weapons
    const unitData = this.data.getUnitById(unit.unitType);
    const isHeavy = unitData?.weapons?.some(w => {
      const wData = this.data.getWeaponById(w.weaponId);
      return (wData as any)?.tags?.includes('heavy');
    }) ?? false;

    return this.buildingManager.spawnDefensiveStructure(
      unit.simPosition,
      unit.simRotationY,
      isHeavy,
    );
  }

  tryMount(passenger: SimUnit, transport: SimUnit): boolean {
    return this.canBoard(passenger, transport) && this.transportManager.tryMount(passenger, transport);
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

  /** Restore a player's already-paid deployment when moving a local match into its simulation worker. */
  restoreDeployment(playerId: string, credits: number, remaining: Record<string, number>): void {
    this.economyManager.applyPlayerInventory(playerId, credits);
    this.remainingDeckUnits.set(playerId, new Map(Object.entries(remaining)));
  }

  getPlayerInventory(playerId: string): AuthoritativePlayerInventory {
    const reinforcementDiscount = this.economyManager.getReinforcementDiscount(playerId);
    return {
      ...(reinforcementDiscount > 0 && { reinforcementDiscount }),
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
        isContested: zone.isContested ?? false,
        ...(zone.capturingTeam ? { capturingTeam: zone.capturingTeam } : {}),
      })),
      victory: this.winner,
      incomeProgress: this.economyManager.getTickProgress(),
      ...(this.clock.overtime ? { overtime: true } : {}),
      ...(battleSecondsRemaining === undefined ? {} : { battleSecondsRemaining }),
    };
  }

  getBattleSecondsElapsed(): number {
    return this.battleStartedTick === undefined ? 0 : (this.tick - this.battleStartedTick) / this.TICK_RATE;
  }

  private getBattleSecondsRemaining(): number | undefined {
    if (this.phase !== GamePhase.Battle) return undefined;
    return this.clock.secondsRemaining(this.getBattleSecondsElapsed());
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
    ...(unit.isRouting && { isRouting: true }),
    rotationY: unit.simRotationY,
    ...(unit.aim && { aim: { ...unit.aim } }),
    ...(unit.shots.length && { shots: unit.shots.slice(), fireTick: unit.fireTick }),
  };
}
