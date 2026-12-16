/**
 * SimUnit - Pure simulation unit class
 *
 * Contains ALL game simulation state and logic for a unit.
 * No rendering, audio, or DOM dependencies.
 * Used by both client (wrapped in Unit adapter) and server (headless).
 */

import * as THREE from 'three';
import { requiresTransport } from '../data/deckRules';
import type { UnitData, WeaponSlot, WeaponData, Building } from '../data/types';
import type { SimGameContext } from '../core/SimGameContext';
import type { AimPose, ShotPose } from '../multiplayer/AuthoritativeState';
import { computeAvoidanceVelocity } from './LocalAvoidance';
import { GAME_CONSTANTS, getVisionRadiusForOptics, STEALTH_PENALTY, isWideMap } from '../data/types';
import { TICKS_PER_SECOND, travelMetresPerSecond } from './MatchRules';
import { resolveCombatAttack, resolveCombatLaunch } from './CombatResolution';
import { aimHeading, aimProgress, shotInterval, survivingModels } from './CombatMath';
import { getBuildingAccessPoints } from './BuildingAccess';
import { getGroundNavigation, hasRuralWater } from './GroundNavigation';
import { hasValleyChannels } from './ValleyNavigation';
import { getUrbanRiverAccess } from './UrbanRiverNavigation';
import { hasTerrainLineOfSight } from './TerrainLineOfSight';

// ─── Reusable temp vectors (module-level, zero per-frame allocation) ───
const _sepForce = new THREE.Vector3();
const _toOther = new THREE.Vector3();
const _testPos = new THREE.Vector3();
const _perpDir = new THREE.Vector3();
const _testAlt = new THREE.Vector3();
const _moveDir = new THREE.Vector3();
const _nextPos = new THREE.Vector3();
const _buildingAim = new THREE.Vector3();

// ─── Enums & Types ───────────────────────────────────────────────

export enum UnitCommand {
  None = 'none',
  Move = 'move',
  Attack = 'attack',
  AttackMove = 'attackMove',
  Garrison = 'garrison',
  Mount = 'mount',
  Unload = 'unload',
  Reverse = 'reverse',
  FastMove = 'fastMove',
  DigIn = 'digIn',
}

export interface SimCommandData {
  type: UnitCommand;
  target?: THREE.Vector3;
  targetUnit?: SimUnit;
  targetBuilding?: Building;
}

export interface SimUnitConfig {
  id: string;
  name: string;
  unitType: string;
  team: 'player' | 'enemy';
  ownerId?: string | undefined;
  position: THREE.Vector3;
  maxHealth: number;
  speed: number;
  rotationSpeed: number;
  unitData?: UnitData | undefined;
  veterancy?: number | undefined;
}

/** Events emitted by SimUnit for rendering layer to consume */
export interface SimUnitEvent {
  type: 'death' | 'morale_low' | 'morale_critical' | 'rout_started' | 'rout_recovered' | 'veterancy_gained' | 'rallied';
  data?: Record<string, unknown>;
}

// ─── SimUnit Class ───────────────────────────────────────────────

export class SimUnit {
  // Identity
  public readonly id: string;
  public readonly name: string;
  public readonly unitType: string;
  public readonly team: 'player' | 'enemy';
  public readonly ownerId: string;

  // Stats
  public readonly maxHealth: number;
  public speed: number;
  public rotationSpeed: number;
  public readonly cost: number;
  public readonly transportCapacity: number;

  // Unit data reference
  private readonly unitData: UnitData | null;

  // Armor
  private armor = { front: 1, side: 1, rear: 1, top: 0 };

  // Combat
  private weapons: WeaponSlot[] = [];
  private resolvedWeapons: (WeaponData | null)[] = [];
  private weaponAmmo: number[] = [];
  private weaponCooldowns: number[] = [];
  private weaponDamageDealt: number[] = [];
  private fireRate: number = 1;

  // Kill tracking & veterancy
  private _kills: number = 0;
  private _veterancy: number = 0;

  // Core state
  private _health: number;
  private supplySeconds = 0;
  private _morale: number = 100;
  private _suppression: number = 0;
  private _isFrozen: boolean = true;
  private _isRouting: boolean = false;
  private _returnFireOnly: boolean = false;
  private returnFireTarget: SimUnit | null = null;
  private _spawnProtectionTimer: number = 0;

  // Commander aura bonus
  private auraBonusMorale: number = 0;

  // Transport/Garrison
  private _garrisonedIn: Building | null = null;
  private _garrisonAccessPoint: THREE.Vector3 | null = null;
  private _mountedIn: SimUnit | null = null;

  // Entering/Exiting/Digging states
  private _isEntering = false;
  private _enterTimer = 0;
  private _isExiting = false;
  private _exitTimer = 0;
  private _isDigging = false;
  private _digTimer = 0;
  private readonly DIG_DURATION = 30.0;

  // Combat targeting
  private aimTarget: SimUnit | Building | null = null;
  private tracked = false;
  private readonly turret: boolean;
  aim: AimPose | null = null;
  fireTick = 0;
  readonly shots: ShotPose[] = [];
  public targetScanTimer: number = 0;

  // Position & Rotation (pure math, no mesh)
  public readonly simPosition: THREE.Vector3;
  public simRotationY: number = 0;

  // Movement
  private targetPosition: THREE.Vector3 | null = null;
  private readonly velocity = new THREE.Vector3();
  private waypoints: THREE.Vector3[] = [];
  private currentWaypointIndex = 0;
  private stuckTimer = 0;
  private lastPosition = new THREE.Vector3();
  private repathCooldown = 0;
  private nextEscapeDirection = 0;
  private movementRecovery: 'escaping' | 'waitingForPath' | null = null;
  // @ts-expect-error Planned feature - movement modes
  private movementMode: 'normal' | 'fast' | 'reverse' = 'normal';

  // Commands
  private currentCommand: SimCommandData = { type: UnitCommand.None };
  private commandQueue: SimCommandData[] = [];

  // Events for rendering layer
  public readonly pendingEvents: SimUnitEvent[] = [];

  // Context reference
  private readonly context: SimGameContext;
  readonly visionRangeSquared: number;
  private readonly maxRange: number;
  readonly onFoot: boolean;
  readonly indirect: boolean;
  private readonly stealth: number;
  private lastShot = -Infinity;

  constructor(config: SimUnitConfig, context: SimGameContext) {
    this.id = config.id;
    this.name = config.name;
    this.unitType = config.unitType;
    this.team = config.team;
    this.ownerId = config.ownerId ?? (config.team === 'player' ? 'player' : 'enemy');
    this.context = context;

    // Get unit data
    this.unitData = config.unitData ?? context.getUnitData(config.unitType) ?? null;

    this.onFoot = requiresTransport(this.unitData);
    this.indirect = this.unitData?.category === 'ART' || !!this.unitData?.tags?.includes('indirect_fire');
    this.stealth = this.unitData ? STEALTH_PENALTY[this.unitData.stealth] : 0;
    this.visionRangeSquared = (this.unitData ? getVisionRadiusForOptics(this.unitData.optics, context.currentMap?.size) : 50) ** 2;

    // Set veterancy
    this._veterancy = config.veterancy ?? 0;

    // Set stats from unit data or config
    if (this.unitData) {
      this.maxHealth = this.unitData.health;
      this.speed = travelMetresPerSecond(this.unitData.speed.road, context.currentMap?.size);
      this.rotationSpeed = this.unitData.speed.rotation;
      this.armor = { ...this.unitData.armor };
      this.weapons = [...this.unitData.weapons];
      this.transportCapacity = this.unitData.transportCapacity;
      this.cost = this.unitData.cost;
    } else {
      this.maxHealth = config.maxHealth;
      this.speed = config.speed;
      this.rotationSpeed = config.rotationSpeed;
      this.transportCapacity = 0;
      this.cost = 100;
    }

    this._health = this.maxHealth;

    // Resolve weapon data
    this.resolvedWeapons = this.weapons.map(w => context.getWeaponData(w.weaponId) ?? null);
    this.maxRange = this.resolvedWeapons.reduce((n, w) => Math.max(n, w?.range ?? 0), 0) || 20;
    this.turret = this.weapons.some(slot => slot.turretMounted);
    this.weaponAmmo = this.weapons.map(w => w.maxAmmo);
    this.weaponCooldowns = this.weapons.map(() => 0);
    this.weaponDamageDealt = this.weapons.map(() => 0);

    // Apply veterancy bonuses
    this.applyVeterancyBonuses();

    // Set position
    this.simPosition = config.position.clone();
    this.lastPosition.copy(config.position);

    // Initialize scan timer with random offset (deterministic)
    this.targetScanTimer = context.rng.next() * 1.0;
  }

  // ─── Position / Category Getters ─────────────────────────────

  get position(): THREE.Vector3 {
    return this.simPosition;
  }

  get category(): string {
    return this.unitData?.category || 'UNK';
  }

  get unitDataId(): string {
    return this.unitData?.id ?? this.unitType;
  }

  // ─── Health ──────────────────────────────────────────────────

  get health(): number {
    return this._health;
  }

  get firepower(): number {
    const count = this.unitData?.modelCount ?? 1;
    return survivingModels(this._health, this.maxHealth, count) / count;
  }

  get resupplying(): boolean {
    return this.supplySeconds > 0;
  }

  applyAuthoritativeVitals(health: number, morale: number, isRouting = false): void {
    this._isRouting = isRouting;
    this._health = health;
    this._morale = morale;
  }

  takeDamage(amount: number): void {
    if (this._spawnProtectionTimer > 0) return;
    if (amount > 0) this.supplySeconds = 0;

    const moraleBeforeDamage = this._morale;

    this._health = Math.max(0, this._health - amount);
    if (this._health <= 0) {
      this.onDeath();
      return;
    }

    // Taking damage lowers morale
    const moraleDamage = amount * 0.5;
    this._morale = Math.max(0, this._morale - moraleDamage);

    // Emit events for morale threshold crossings
    if (moraleBeforeDamage >= 50 && this._morale < 50) {
      this.pendingEvents.push({ type: 'morale_low' });
    } else if (moraleBeforeDamage >= 20 && this._morale < 20) {
      this.pendingEvents.push({ type: 'morale_critical' });
    }

    if (this._morale <= 0 && !this._isRouting) {
      this.onRout();
    }
  }

  setSpawnProtection(seconds: number): void {
    this._spawnProtectionTimer = seconds;
  }

  get hasSpawnProtection(): boolean {
    return this._spawnProtectionTimer > 0;
  }

  get spawnProtectionTimer(): number {
    return this._spawnProtectionTimer;
  }

  /** Advance spawn protection during active battle time. */
  decrementSpawnProtection(dt: number): void {
    if (this._spawnProtectionTimer > 0) {
      this._spawnProtectionTimer = Math.max(0, this._spawnProtectionTimer - dt);
    }
  }

  heal(amount: number): void {
    if (this._health <= 0 || amount <= 0) return;
    const restored = this._health + amount;
    this._health = restored >= this.maxHealth - 1e-9 ? this.maxHealth : restored;
  }

  private updateResupply(dt: number): void {
    const points = this.context.currentMap?.resupplyPoints;
    if (!points?.length || this.currentCommand.type !== UnitCommand.None || this._isRouting || this.isGarrisoned ||
        (this._health >= this.maxHealth && this.weaponAmmo.every((ammo, i) => ammo === this.weapons[i]!.maxAmmo))) {
      this.supplySeconds = 0;
      return;
    }
    const { x, z } = this.simPosition;
    for (const point of points) {
      if (!point.isActive || point.team !== this.team ||
          (point.x - x) ** 2 + (point.z - z) ** 2 > point.radius ** 2) continue;
      // Four quiet seconds to the first delivery, then one delivery per second.
      this.supplySeconds += dt;
      const deliveries = Math.floor(this.supplySeconds + 1e-8) - 3;
      if (deliveries > 0) {
        this.supplySeconds -= deliveries;
        this.heal(this.maxHealth * 0.1 * deliveries);
        // Refill without resetting the firing cooldown.
        for (let i = 0; i < this.weapons.length; i++) this.resupplyWeapon(i);
        if (this._health === this.maxHealth) this.supplySeconds = 0;
      }
      return;
    }
    this.supplySeconds = 0;
  }

  private onDeath(): void {
    this.pendingEvents.push({ type: 'death' });
    this.context.destroyUnit(this);
  }

  // ─── Morale ──────────────────────────────────────────────────

  get morale(): number {
    return this._morale;
  }

  suppressMorale(amount: number): void {
    if (amount > 0) this.supplySeconds = 0;
    const moraleBeforeSuppression = this._morale;

    this._morale = Math.max(0, this._morale - amount);

    if (moraleBeforeSuppression >= 50 && this._morale < 50) {
      this.pendingEvents.push({ type: 'morale_low' });
    } else if (moraleBeforeSuppression >= 20 && this._morale < 20) {
      this.pendingEvents.push({ type: 'morale_critical' });
    }

    if (this._morale <= 0 && !this._isRouting) {
      this.onRout();
    }
  }

  private onRout(): void {
    this._isRouting = true;
    this.pendingEvents.push({ type: 'rout_started' });
    this.clearCommands();
  }

  recoverMorale(amount: number): void {
    if (this._isRouting) return;
    this._morale = Math.min(100, this._morale + amount);
  }

  private calculateCommanderAura(): void {
    this.auraBonusMorale = 0;
    if (!this.unitData) return;

    const MAX_AURA_RADIUS = 100;
    const nearbyUnits = this.context.getUnitsInRadius(this.simPosition, MAX_AURA_RADIUS, this.team);

    for (const unit of nearbyUnits) {
      if (unit === this || !unit.data || !unit.data.isCommander) continue;
      const auraRadius = unit.data.commanderAuraRadius;
      if (auraRadius <= 0) continue;
      const distance = this.simPosition.distanceTo(unit.simPosition);
      if (distance <= auraRadius) {
        this.auraBonusMorale += 10;
      }
    }

    if (this.auraBonusMorale > 0 && this._morale < 100 && !this._isRouting) {
      this._morale = Math.min(100, this._morale + this.auraBonusMorale * 0.01);
    }
  }

  // ─── Suppression ─────────────────────────────────────────────

  get suppression(): number {
    return this._suppression;
  }

  addSuppression(amount: number): void {
    this._suppression = Math.min(100, this._suppression + amount);
  }

  recoverSuppression(amount: number): void {
    this._suppression = Math.max(0, this._suppression - amount);
  }

  // ─── Armor ───────────────────────────────────────────────────

  getArmor(facing: 'front' | 'side' | 'rear' | 'top'): number {
    return this.armor[facing];
  }

  // ─── Weapons ─────────────────────────────────────────────────

  getWeapons(): WeaponSlot[] {
    return this.weapons;
  }

  getResolvedWeapon(index: number): WeaponData | null {
    return this.resolvedWeapons[index] ?? null;
  }

  getMaxWeaponRange(): number {
    return this.maxRange;
  }

  canFire(): boolean {
    if (this._isRouting || this._suppression >= 80) return false;
    for (let i = 0; i < this.weaponCooldowns.length; i++) {
      if (this.weaponCooldowns[i]! <= 1e-9 && this.resolvedWeapons[i]) return true;
    }
    return false;
  }

  resetFireCooldown(): void {
    for (let i = 0; i < this.weapons.length; i++) {
      const weapon = this.resolvedWeapons[i];
      if (weapon) this.weaponCooldowns[i] = shotInterval(weapon);
    }
  }

  getWeaponCooldown(weaponIndex: number): number {
    return this.weaponCooldowns[weaponIndex] ?? 0;
  }

  canWeaponFire(weaponIndex: number): boolean {
    const cooldown = this.weaponCooldowns[weaponIndex] ?? 0;
    return cooldown <= 1e-9 && !this._isRouting && this._suppression < 80;
  }

  resetWeaponCooldown(weaponIndex: number, _weaponId?: string): void {
    this.supplySeconds = 0;
    const weapon = this.resolvedWeapons[weaponIndex];
    if (weapon) this.weaponCooldowns[weaponIndex] = shotInterval(weapon);
  }

  getWeaponDamageDealt(weaponIndex: number): number {
    return this.weaponDamageDealt[weaponIndex] ?? 0;
  }

  addWeaponDamage(weaponIndex: number, damage: number): void {
    if (weaponIndex >= 0 && weaponIndex < this.weaponDamageDealt.length) {
      this.weaponDamageDealt[weaponIndex]! += damage;
    }
  }

  // ─── Ammunition ──────────────────────────────────────────────

  getWeaponAmmo(weaponIndex: number): number {
    return this.weaponAmmo[weaponIndex] ?? 0;
  }

  getWeaponMaxAmmo(weaponIndex: number): number {
    return this.weapons[weaponIndex]?.maxAmmo ?? 0;
  }

  hasWeaponAmmo(weaponIndex: number): boolean {
    return (this.weaponAmmo[weaponIndex] ?? 0) > 0;
  }

  useWeaponAmmo(weaponIndex: number, amount: number = 1): boolean {
    const current = this.weaponAmmo[weaponIndex] ?? 0;
    if (current < amount) return false;
    this.weaponAmmo[weaponIndex] = current - amount;
    return true;
  }

  resupplyWeapon(weaponIndex: number): void {
    const weapon = this.weapons[weaponIndex];
    if (weapon) {
      this.weaponAmmo[weaponIndex] = weapon.maxAmmo;
    }
  }

  resupplyAllWeapons(): void {
    this.weaponAmmo = this.weapons.map(w => w.maxAmmo);
    this.weaponCooldowns = this.weapons.map(() => 0);
  }

  // ─── Smoke ───────────────────────────────────────────────────

  findSmokeWeaponIndex(): number {
    for (let i = 0; i < this.resolvedWeapons.length; i++) {
      if (this.resolvedWeapons[i]?.smokeEffect !== undefined) return i;
    }
    return -1;
  }

  hasSmokeAmmo(): boolean {
    const smokeIndex = this.findSmokeWeaponIndex();
    return smokeIndex >= 0 && this.hasWeaponAmmo(smokeIndex);
  }

  useSmoke(): boolean {
    const smokeIndex = this.findSmokeWeaponIndex();
    if (smokeIndex < 0) return false;
    return this.useWeaponAmmo(smokeIndex);
  }

  getSmokeType(): 'grenade' | 'launcher' | 'artillery' {
    const smokeIndex = this.findSmokeWeaponIndex();
    if (smokeIndex >= 0) {
      const weaponData = this.resolvedWeapons[smokeIndex];
      const radius = weaponData?.smokeEffect?.radius ?? 5;
      if (radius >= 40) return 'artillery';
      if (radius >= 10) return 'launcher';
    }
    return 'grenade';
  }

  // ─── Veterancy ───────────────────────────────────────────────

  private applyVeterancyBonuses(): void {
    if (!this.unitData || this._veterancy === 0) return;
    const bonusMultiplier = this.unitData.veterancyBonus * this._veterancy;
    this.fireRate *= (1 + bonusMultiplier * 0.5);
    this.speed *= (1 + bonusMultiplier * 0.2);
    this.rotationSpeed *= (1 + bonusMultiplier * 0.3);
  }

  private onVeterancyGained(): void {
    if (!this.unitData) return;
    const bonusMultiplier = this.unitData.veterancyBonus;
    this.fireRate *= (1 + bonusMultiplier * 0.5);
    this.speed *= (1 + bonusMultiplier * 0.2);
    this.rotationSpeed *= (1 + bonusMultiplier * 0.3);
    this.heal(this.maxHealth * 0.2);
    this._morale = Math.min(100, this._morale + 30);
    this.pendingEvents.push({ type: 'veterancy_gained', data: { veterancy: this._veterancy } });
  }

  get returnFireOnly(): boolean {
    return this._returnFireOnly;
  }

  setReturnFireOnly(value: boolean): void {
    this._returnFireOnly = value;
    if (!value) this.returnFireTarget = null;
  }

  get isRouting(): boolean {
    return this._isRouting;
  }

  get data(): UnitData | null {
    return this.unitData;
  }

  get kills(): number {
    return this._kills;
  }

  get veterancy(): number {
    return this._veterancy;
  }

  addKill(): void {
    this._kills++;
    const oldVeterancy = this._veterancy;

    if (this._kills >= 7 && this._veterancy < 2) {
      this._veterancy = 2;
    } else if (this._kills >= 3 && this._veterancy < 1) {
      this._veterancy = 1;
    }

    if (this._veterancy > oldVeterancy) {
      this.onVeterancyGained();
    }
  }

  // ─── Frozen State ────────────────────────────────────────────

  get isFrozen(): boolean {
    return this._isFrozen;
  }

  setFrozen(frozen: boolean): void {
    this._isFrozen = frozen;
  }

  // ─── Garrison / Transport State ──────────────────────────────

  get isDigging(): boolean { return this._isDigging; }
  get isEntering(): boolean { return this._isEntering; }
  get isExiting(): boolean { return this._isExiting; }

  get isGarrisoned(): boolean {
    return this._garrisonedIn !== null;
  }

  get garrisonedBuilding(): Building | null {
    return this._garrisonedIn;
  }

  get garrisonTarget(): Building | null {
    return this.currentCommand.type === UnitCommand.Garrison ? this.currentCommand.targetBuilding ?? null : null;
  }

  get garrisonAccessPoint(): Readonly<THREE.Vector3> | null {
    return this._garrisonAccessPoint;
  }

  setGarrisonedIn(building: Building | null): void {
    if (this._garrisonedIn === building) return;
    this._garrisonedIn = building;
    this._garrisonAccessPoint = building ? this.simPosition.clone() : null;
    if (building) this.simPosition.set(building.x, this.context.getElevationAt(building.x, building.z), building.z);
  }

  get isMounted(): boolean {
    return this._mountedIn !== null;
  }

  get mountedIn(): SimUnit | null {
    return this._mountedIn;
  }

  setMountedIn(transport: SimUnit | null): void {
    this._mountedIn = transport;
  }

  // ─── Commands ────────────────────────────────────────────────

  getCurrentCommand(): SimCommandData {
    return this.currentCommand;
  }

  getCommandQueue(): SimCommandData[] {
    return this.commandQueue;
  }

  setDigInCommand(): void {
    const cat = this.unitData?.category ?? 'INF';
    if (cat !== 'INF') return;

    this.clearCommands();
    this.currentCommand = { type: UnitCommand.DigIn };
    this._isDigging = true;
    this._digTimer = this.DIG_DURATION;
    this.targetPosition = null;
  }

  setMoveCommand(target: THREE.Vector3): void {
    this.commandQueue = [];
    this.currentCommand = { type: UnitCommand.Move, target: target.clone() };
    this.planMovement(target);
  }

  private planMovement(target: THREE.Vector3): void {
    this.resetMovementRecovery();
    this.followPath(this.movementPath(target));
  }

  private movementPath(target: THREE.Vector3): THREE.Vector3[] {
    const map = this.context.currentMap;
    return (map?.countryside || map?.urban?.river || hasValleyChannels(map)) && !this.shouldCheckTerrain()
      ? [target.clone()]
      : this.context.findPath(this.simPosition, target) ?? [];
  }

  private followPath(path: THREE.Vector3[]): void {
    this.waypoints = path;
    this.currentWaypointIndex = 0;
    this.targetPosition = path[0]?.clone() ?? null;
    this.stuckTimer = 0;
    this.lastPosition.copy(this.simPosition);
  }

  private resetMovementRecovery(): void {
    this.movementRecovery = null;
    this.repathCooldown = 0;
    this.nextEscapeDirection = 0;
  }

  getRemainingPath(): readonly THREE.Vector3[] {
    return this.waypoints.slice(this.currentWaypointIndex);
  }

  queueMoveCommand(target: THREE.Vector3): void {
    if (this.currentCommand.type === UnitCommand.None) {
      this.setMoveCommand(target);
    } else {
      this.commandQueue.push({ type: UnitCommand.Move, target: target.clone() });
    }
  }

  setAttackCommand(target: SimUnit): void {
    this.commandQueue = [];
    this.resetMovementRecovery();
    this.currentCommand = { type: UnitCommand.Attack, targetUnit: target };
  }

  queueAttackCommand(target: SimUnit): void {
    if (this.currentCommand.type === UnitCommand.None) {
      this.setAttackCommand(target);
    } else {
      this.commandQueue.push({ type: UnitCommand.Attack, targetUnit: target });
    }
  }

  setAttackBuildingCommand(building: Building, queue = false): void {
    const command = { type: UnitCommand.Attack, targetBuilding: building };
    if (queue && this.currentCommand.type !== UnitCommand.None) {
      this.commandQueue.push(command);
      return;
    }
    // A planning interval can be shorter than the time needed to aim.
    if (this.currentCommand.targetBuilding === building) {
      this.commandQueue = [];
      return;
    }
    this.clearCommands();
    this.currentCommand = command;
  }

  canAttackBuildings(): boolean {
    return this.resolvedWeapons.some(weapon => weapon?.canTargetGround && weapon.damage > 0);
  }

  setFastMoveCommand(target: THREE.Vector3): void {
    this.commandQueue = [];
    this.currentCommand = { type: UnitCommand.FastMove, target: target.clone() };
    this.planMovement(target);
  }

  queueFastMoveCommand(target: THREE.Vector3): void {
    if (this.currentCommand.type === UnitCommand.None) {
      this.setFastMoveCommand(target);
    } else {
      this.commandQueue.push({ type: UnitCommand.FastMove, target: target.clone() });
    }
  }

  setReverseCommand(target: THREE.Vector3): void {
    this.commandQueue = [];
    this.currentCommand = { type: UnitCommand.Reverse, target: target.clone() };
    this.planMovement(target);
  }

  queueReverseCommand(target: THREE.Vector3): void {
    if (this.currentCommand.type === UnitCommand.None) {
      this.setReverseCommand(target);
    } else {
      this.commandQueue.push({ type: UnitCommand.Reverse, target: target.clone() });
    }
  }

  setAttackMoveCommand(target: THREE.Vector3): void {
    this.commandQueue = [];
    this.currentCommand = { type: UnitCommand.AttackMove, target: target.clone() };
    this.planMovement(target);
  }

  queueAttackMoveCommand(target: THREE.Vector3): void {
    if (this.currentCommand.type === UnitCommand.None) {
      this.setAttackMoveCommand(target);
    } else {
      this.commandQueue.push({ type: UnitCommand.AttackMove, target: target.clone() });
    }
  }

  setGarrisonCommand(building: Building): void {
    if (!requiresTransport(this.unitData) || this.isGarrisoned || this.isMounted ||
        !this.context.hasBuildingCapacity(building)) return;

    this.clearCommands();
    this._isEntering = false;
    for (const { x, z } of getBuildingAccessPoints(building)) {
      const target = new THREE.Vector3(x, this.context.getElevationAt(x, z), z);
      this.planMovement(target);
      if (this.targetPosition) {
        this.currentCommand = { type: UnitCommand.Garrison, target, targetBuilding: building };
        return;
      }
    }
  }

  setUngarrisonCommand(): void {
    if (!this._garrisonedIn) return;
    this.commandQueue = [];
    this._isExiting = true;
    this._exitTimer = this.getGarrisonDelay(this._garrisonedIn);
  }

  private performExitBuilding(): void {
    if (!this._garrisonedIn) {
      this._isExiting = false;
      return;
    }

    const exitPos = this.context.ungarrison(this, this._garrisonedIn);
    if (exitPos) {
      this._garrisonedIn = null;
      this._isExiting = false;
      this.simPosition.copy(exitPos);
      this.targetPosition = null;
      this.completeCommand();
    }
  }

  private getGarrisonDelay(_building: Building): number {
    if (this.unitData?.category === 'INF') {
      for (let i = 0; i < this.resolvedWeapons.length; i++) {
        const weapon = this.resolvedWeapons[i];
        if (weapon && (weapon as any).tags?.includes('heavy')) {
          return 5.0;
        }
      }
    }
    return 2.0;
  }

  setMountCommand(transport: SimUnit): void {
    const transportPos = transport.simPosition.clone();
    this.commandQueue = [];
    this.currentCommand = { type: UnitCommand.Mount, target: transportPos, targetUnit: transport };
    this.targetPosition = transportPos;
  }

  setUnloadCommand(): void {
    this.commandQueue = [];
    this.currentCommand = { type: UnitCommand.Unload };

    const passengers = this.context.unloadAll(this);

    for (const passenger of passengers) {
      const offset = new THREE.Vector3(
        (this.context.rng.next() - 0.5) * 5,
        0,
        (this.context.rng.next() - 0.5) * 5
      );
      const moveTarget = passenger.simPosition.clone().add(offset);
      passenger.setMoveCommand(moveTarget);
    }

    this.completeCommand();
  }

  clearCommands(): void {
    this.stopAiming();
    this.currentCommand = { type: UnitCommand.None };
    this.commandQueue = [];
    this.followPath([]);
    this.resetMovementRecovery();
  }

  setDirectMovement(target: THREE.Vector3): void {
    this.commandQueue = [];
    this.currentCommand = { type: UnitCommand.Move, target: target.clone() };
    this.followPath([target.clone()]);
    this.resetMovementRecovery();
  }

  // ─── Helpers ─────────────────────────────────────────────────

  getCollisionRadius(): number {
    const cat = this.unitData?.category ?? 'INF';
    if (cat === 'TNK') return 3.5;
    if (cat === 'REC') return 3.0;
    if (cat === 'ART' || cat === 'LOG') return 3.5;
    return 2.5;
  }

  getUnitColor(): number {
    if (this.team === 'enemy') return 0xff4a4a;
    if (this.ownerId === 'player') return 0x4a9eff;
    return 0x4aff4a;
  }

  isPlayerOwned(): boolean {
    return this.team === 'player' && this.ownerId === 'player';
  }

  isAllied(): boolean {
    return this.team === 'player' && this.ownerId !== 'player';
  }

  /**
   * Build full command queue for path visualization
   */
  buildFullCommandQueue(): Array<{ type: string; target?: THREE.Vector3 }> {
    const fullQueue: Array<{ type: string; target?: THREE.Vector3 }> = [];

    if (this.currentCommand.type !== UnitCommand.None) {
      if (this.currentCommand.target) {
        fullQueue.push({ type: this.currentCommand.type, target: this.currentCommand.target });
      } else if (this.currentCommand.targetUnit) {
        fullQueue.push({ type: this.currentCommand.type, target: this.currentCommand.targetUnit.simPosition.clone() });
      }
    }

    for (const cmd of this.commandQueue) {
      if (cmd.target) {
        fullQueue.push({ type: cmd.type, target: cmd.target });
      } else if (cmd.targetUnit) {
        fullQueue.push({ type: cmd.type, target: cmd.targetUnit.simPosition.clone() });
      }
    }

    return fullQueue;
  }

  // ─── Fixed Update (Main Simulation Tick) ─────────────────────

  fixedUpdate(dt: number): void {
    this.fireTick++;
    this.tracked = false;
    // Cover two multiplayer snapshots so rapid fire is visible even when several shots share a frame.
    while (this.shots.length && this.shots[0]!.tick <= this.fireTick - 12) this.shots.shift();
    if (this._isFrozen || this.isMounted || this._health <= 0) {
      this.stopAiming();
      this.supplySeconds = 0;
      return;
    }
    this.updateResupply(dt);

    // Update weapon cooldowns
    for (let i = 0; i < this.weaponCooldowns.length; i++) {
      // Keep sub-tick overshoot for this tick only, so an idle unit never banks extra shots.
      const left = this.weaponCooldowns[i]!;
      this.weaponCooldowns[i] = left > 1e-9 ? left - dt : 0;
    }

    // Recover suppression with veterancy bonus
    const baseRecovery = dt * 5;
    const veterancyMultiplier = this.unitData ? (1 + this.unitData.veterancyBonus * this._veterancy) : 1;
    this.recoverSuppression(baseRecovery * veterancyMultiplier);

    // Commander aura
    this.calculateCommanderAura();

    // Timers for entering/exiting/digging
    if (this._isRouting && this.currentCommand.type === UnitCommand.Garrison) this.finishGarrisonCommand();
    if (this.currentCommand.type !== UnitCommand.Garrison) this._isEntering = false;
    if (this._isEntering && this._enterTimer > 0) {
      this._enterTimer -= dt;
      if (this._enterTimer <= 0) this.performEnterBuilding();
    }

    if (this._isExiting && this._exitTimer > 0) {
      this._exitTimer -= dt;
      if (this._exitTimer <= 0) this.performExitBuilding();
    }

    if (this._isDigging && this._digTimer > 0) {
      this._digTimer -= dt;
      if (this._digTimer <= 0) this.performCompleteDigIn();
    }

    // Handle routing
    if (this._isRouting && !this.isGarrisoned) {
      this.stopAiming();
      this.processRouting(dt);
      return;
    }

    if (this.currentCommand.type !== UnitCommand.Attack && this.returnFireTarget) {
      const target = this.returnFireTarget;
      if (!this.canAutomaticallyEngage(target)) this.returnFireTarget = null;
      else this.fireAt(target, dt);
    }

    // Process current command
    switch (this.currentCommand.type) {
      case UnitCommand.Move:
      case UnitCommand.FastMove:
        this.processMovement(dt);
        break;
      case UnitCommand.Reverse:
        this.processReverseMovement(dt);
        break;
      case UnitCommand.Attack:
        this.processAttack(dt);
        break;
      case UnitCommand.AttackMove:
        this.processAttackMove(dt);
        break;
      case UnitCommand.Garrison:
        this.processGarrison(dt);
        break;
      case UnitCommand.Mount:
        this.processMount(dt);
        break;
      case UnitCommand.None:
        if (!this.isGarrisoned) this.applyStationarySeparation(dt);
        break;
    }
    if (!this.tracked && (this.currentCommand.type !== UnitCommand.None || this._returnFireOnly)) this.stopAiming();
  }

  // ─── Movement Processing ─────────────────────────────────────

  private requiresExactWaypoint(): boolean {
    return this.movementRecovery === 'escaping' || this.currentCommand.type === UnitCommand.Garrison ||
      ((this.context.followExactWaypoints === true || hasRuralWater(this.context.currentMap)) &&
        this.currentWaypointIndex < this.waypoints.length - 1);
  }

  private prepareMovement(dt: number): THREE.Vector3 | null {
    const destination = this.currentCommand.target;
    this.repathCooldown -= dt;
    if (!this.targetPosition) {
      if (this.movementRecovery === 'waitingForPath' && destination) {
        if (this.repathCooldown <= 0) this.replanBlockedMovement(destination);
        return this.targetPosition;
      }
      this.completeCommand();
      return null;
    }

    if (this.simPosition.distanceToSquared(this.lastPosition) < 0.01) {
      this.stuckTimer += dt;
      if (this.stuckTimer > 0.5 && this.repathCooldown <= 0 && destination && !this._isRouting) {
        const escape = this.currentCommand.type !== UnitCommand.Garrison && this.movementRecovery !== 'escaping'
          ? this.findEscapePosition()
          : null;
        if (escape) {
          this.movementRecovery = 'escaping';
          this.followPath([escape]);
        } else {
          this.replanBlockedMovement(destination);
        }
      }
    } else {
      this.stuckTimer = 0;
      this.lastPosition.copy(this.simPosition);
    }
    return this.targetPosition;
  }

  private replanBlockedMovement(destination: THREE.Vector3): void {
    // Use simulation time so a replay retries on the same ticks as a live match.
    this.repathCooldown = 1;
    this.followPath(this.movementPath(destination));
    this.movementRecovery = this.targetPosition ? null : 'waitingForPath';
    if (!this.targetPosition && this.currentCommand.type === UnitCommand.Garrison) {
      this.finishGarrisonCommand();
    }
    if (!this.targetPosition) this.velocity.set(0, 0, 0);
  }

  private processMovement(dt: number): void {
    if (this.isGarrisoned) return;
    const target = this.prepareMovement(dt);
    if (!target) return;
    _moveDir.subVectors(target, this.simPosition);
    _moveDir.y = 0;
    const distance = _moveDir.length();

    const exactWaypoint = this.requiresExactWaypoint();
    const stoppingDistance = exactWaypoint ? 1e-6 : this.getCollisionRadius() * 0.8;

    if (distance < stoppingDistance) {
      this.finishMovementWaypoint(target);
      return;
    }

    _moveDir.normalize();

    // Speed adjustment for steep terrain ahead
    let speedMultiplier = 1.0;
    if (this.waypoints.length > 0 && this.currentWaypointIndex < this.waypoints.length - 1 && this.shouldCheckTerrain()) {
      const nextWaypoint = this.waypoints[this.currentWaypointIndex + 1]!;
      const slopeToNext = this.calculateSlopeTo(nextWaypoint);
      if (slopeToNext > 0.7) {
        const steepnessFactor = (slopeToNext - 0.7) / (1.0 - 0.7);
        speedMultiplier = 1.0 - (steepnessFactor * 0.5);
      }
    }

    const step = this.speed * dt * speedMultiplier;
    const moveDistance = exactWaypoint ? Math.min(step, distance) : step;

    // Rotation
    const targetAngle = Math.atan2(_moveDir.x, _moveDir.z);
    const currentAngle = this.simRotationY;
    const angleDiff = THREE.MathUtils.euclideanModulo(
      targetAngle - currentAngle + Math.PI,
      Math.PI * 2
    ) - Math.PI;

    const maxRotation = this.rotationSpeed * dt;
    const rotation = THREE.MathUtils.clamp(angleDiff, -maxRotation, maxRotation);
    this.simRotationY += rotation;

    // Move
    this.velocity.copy(_moveDir).multiplyScalar(moveDistance);

    // Local avoidance (ORCA-inspired, replaces simple separation)
    computeAvoidanceVelocity(this, this.velocity, this.context);
    if (!this.keepVelocityOnGround(_moveDir, moveDistance)) return;

    // Slope validation
    if (this.shouldCheckTerrain()) {
      _nextPos.copy(this.simPosition).add(this.velocity);
      const currentHeight = this.context.getElevationAt(this.simPosition.x, this.simPosition.z);
      const nextHeight = this.context.getElevationAt(_nextPos.x, _nextPos.z);
      const horizontalDist = Math.sqrt(this.velocity.x * this.velocity.x + this.velocity.z * this.velocity.z);

      if (horizontalDist > 0.01) {
        const slope = Math.abs(nextHeight - currentHeight) / horizontalDist;
        if (slope > 1.0) {
          // Don't jump stuckTimer to 3.0 — let it accumulate naturally via += dt
          // Jumping caused an immediate escape→repath loop on cliffs
          return;
        }
      }
    }

    this.simPosition.add(this.velocity);

    // Height clamping
    const terrainHeight = this.context.getElevationAt(this.simPosition.x, this.simPosition.z);
    const cat = this.unitData?.category ?? 'INF';
    const isAircraft = cat === 'HEL' || cat === 'AIR';

    if (isAircraft) {
      this.simPosition.y = terrainHeight + 20;
    } else {
      this.simPosition.y = terrainHeight;
    }
  }

  private processReverseMovement(dt: number): void {
    const target = this.prepareMovement(dt);
    if (!target) return;
    _moveDir.subVectors(target, this.simPosition);
    _moveDir.y = 0;
    const distance = _moveDir.length();

    const exactWaypoint = this.requiresExactWaypoint();
    const stoppingDistance = exactWaypoint ? 1e-6 : this.getCollisionRadius() * 0.8;

    if (distance < stoppingDistance) {
      this.finishMovementWaypoint(target);
      return;
    }

    _moveDir.normalize();
    const step = this.speed * 0.5 * dt;
    const moveSpeed = exactWaypoint ? Math.min(step, distance) : step;

    this.velocity.copy(_moveDir).multiplyScalar(moveSpeed);

    // Local avoidance (ORCA-inspired)
    computeAvoidanceVelocity(this, this.velocity, this.context);
    if (!this.keepVelocityOnGround(_moveDir, moveSpeed)) return;

    if (this.shouldCheckTerrain()) {
      _nextPos.copy(this.simPosition).add(this.velocity);
      const currentHeight = this.context.getElevationAt(this.simPosition.x, this.simPosition.z);
      const nextHeight = this.context.getElevationAt(_nextPos.x, _nextPos.z);
      const horizontalDist = Math.sqrt(this.velocity.x * this.velocity.x + this.velocity.z * this.velocity.z);

      if (horizontalDist > 0.01) {
        const slope = Math.abs(nextHeight - currentHeight) / horizontalDist;
        if (slope > 1.0) {
          return;
        }
      }
    }

    this.simPosition.add(this.velocity);

    const terrainHeight = this.context.getElevationAt(this.simPosition.x, this.simPosition.z);
    const cat = this.unitData?.category ?? 'INF';
    const isAircraft = cat === 'HEL' || cat === 'AIR';

    if (isAircraft) {
      this.simPosition.y = terrainHeight + 20;
    } else {
      this.simPosition.y = terrainHeight;
    }
  }

  /** The headless host runs the background actions normally handled by the client combat manager. */
  updateIdleActions(dt: number): void {
    if (this._isFrozen || this.isMounted || this._health <= 0) return;
    this.recoverMorale(GAME_CONSTANTS.MORALE_RECOVERY_RATE * dt);
    if (this.currentCommand.type !== UnitCommand.None || this._returnFireOnly || this.tracked) return;
    if (this.aimTarget instanceof SimUnit && this.canAutomaticallyEngage(this.aimTarget)) {
      this.fireAt(this.aimTarget, dt);
      return;
    }
    this.stopAiming();
    if (!this.canFire()) return;
    this.targetScanTimer -= dt;
    if (this.targetScanTimer > 0) return;
    this.targetScanTimer = 1;
    const nearest = this.closestVisibleEnemy();
    if (nearest) this.fireAt(nearest, dt);
  }

  private processAttackMove(dt: number): void {
    if (this._returnFireOnly || !this.resolvedWeapons.some(Boolean)) {
      this.processMovement(dt);
      return;
    }

    if (this.aimTarget instanceof SimUnit && this.canAutomaticallyEngage(this.aimTarget)) {
      this.fireAt(this.aimTarget, dt);
      return;
    }
    // Searching to 40 km can require checking every friendly observer for every enemy.
    if (this.indirect) {
      this.targetScanTimer = Math.min(this.targetScanTimer, .25) - dt;
      if (this.targetScanTimer > 1e-9) {
        this.processMovement(dt);
        return;
      }
      this.targetScanTimer = .25;
    }
    const closestEnemy = this.closestVisibleEnemy();
    if (closestEnemy) this.fireAt(closestEnemy, dt);
    else this.processMovement(dt);
  }

  private closestVisibleEnemy(): SimUnit | null {
    const enemies = this.context.getAllUnits(this.team === 'player' ? 'enemy' : 'player');
    let closestEnemy: SimUnit | null = null;
    let closestDist = Infinity;

    for (const enemy of enemies) {
      const dist = this.simPosition.distanceToSquared(enemy.simPosition);
      if (dist < closestDist && this.canAutomaticallyEngage(enemy, dist)) {
        closestEnemy = enemy;
        closestDist = dist;
      }
    }

    return closestEnemy;
  }

  private canAutomaticallyEngage(target: SimUnit, distanceSquared = this.simPosition.distanceToSquared(target.simPosition)): boolean {
    return target.health > 0 && !target.isMounted && target.team !== this.team &&
      distanceSquared <= this.maxRange * this.maxRange &&
      this.context.canAutoEngage?.(this, target) !== false;
  }

  private processAttack(dt: number): void {
    if (this.currentCommand.targetBuilding) {
      this.processBuildingAttack(this.currentCommand.targetBuilding, dt);
      return;
    }

    const target = this.currentCommand.targetUnit;
    if (!target || target.health <= 0 || target.isMounted) {
      this.completeCommand();
      return;
    }

    const visibility = this.context.getAttackVisibility?.(this, target);
    if (visibility === 'hidden') {
      this.completeCommand();
      return;
    }

    const distance = this.simPosition.distanceTo(target.simPosition);
    const attackRange = this.getMaxWeaponRange();

    if (distance > attackRange) {
      this.targetPosition = target.simPosition.clone();
      this.processMovement(dt);
      return;
    }

    if (visibility === 'blocked') return;
    this.fireAt(target, dt);
  }

  private processBuildingAttack(building: Building, dt: number): void {
    if (building.destroyed || !this.context.damageBuilding || !this.canAttackBuildings()) {
      this.completeCommand();
      return;
    }
    const ground = this.context.getElevationAt(building.x, building.z);
    const target = _buildingAim.set(building.x, ground + building.height * 0.5, building.z);
    const distance = this.simPosition.distanceTo(target);
    let clear: boolean | undefined;
    const canHit = (weapon: WeaponData | null, index: number) =>
      weapon?.canTargetGround && weapon.damage > 0 && weapon.range >= distance &&
      ((this.indirect && index === 0) || (clear ??= hasTerrainLineOfSight(this.context.currentMap, this.simPosition, target)));
    if (!this.resolvedWeapons.some(canHit)) {
      if (!this.currentCommand.target && !this.isGarrisoned) {
        const radius = Math.hypot(building.width, building.depth) / 2 + 15;
        const approach = this.context.findNearestReachablePosition(this.simPosition, target, radius);
        if (approach) {
          this.currentCommand.target = approach;
          this.planMovement(approach);
        }
      }
      if (this.targetPosition) this.processMovement(dt);
      else this.completeCommand();
      return;
    }

    this.velocity.set(0, 0, 0);
    this.track(building, target, dt);
    for (const [index, slot] of this.weapons.entries()) {
      const weapon = this.getResolvedWeapon(index);
      if (!weapon || !canHit(weapon, index) || !this.release(index, weapon)) continue;
      for (let shot = 0; shot < slot.count && !building.destroyed; shot++) {
        const result = resolveCombatLaunch({
          weapon, attackOrigin: this.simPosition, targetPosition: target,
          attackerMorale: this._morale, targetCoverValue: 0, rng: this.context.rng,
        });
        if (result.projectileDamage > 0) this.context.damageBuilding(building, result.projectileDamage * this.firepower);
      }
      if (building.destroyed) break;
    }
  }

  private applyHit(target: SimUnit, amount: number): number {
    const before = target.health;
    // Scale the resolved damage so losing members does not also reduce penetration.
    target.takeDamage(amount * this.firepower);
    const damage = before - target.health;
    if (damage > 0 && target.health === 0) this.addKill();
    if (damage > 0) this.context.recordImpact?.(this, target, damage);
    return damage;
  }

  private stopAiming(): void {
    this.aimTarget = this.aim = null;
  }

  private track(target: SimUnit | Building, position: THREE.Vector3, dt: number): void {
    const dx = position.x - this.simPosition.x, dz = position.z - this.simPosition.z;
    const yaw = Math.atan2(dx, dz);
    const duration = this.resolvedWeapons[0]?.aimTime;
    if (this.aimTarget !== target || !this.aim) {
      const from = this.aim
        ? aimHeading(this.aim.from, this.aim.yaw, aimProgress(this.aim.elapsed, duration)) : this.simRotationY;
      this.aimTarget = target;
      this.aim = { from, elapsed: 0, yaw, pitch: 0 };
    }
    const aim = this.aim;
    if (!this.tracked) aim.elapsed += dt;
    this.tracked = true;
    aim.yaw = yaw;
    aim.pitch = Math.atan2(position.y - this.simPosition.y, Math.hypot(dx, dz));
    if (!this.turret) {
      this.simRotationY = aimHeading(aim.from, yaw, aimProgress(aim.elapsed, duration));
    }
  }

  private release(slot: number, weapon: WeaponData): boolean {
    const aim = this.aim!;
    if (!this.canWeaponFire(slot) || aim.elapsed + 1e-9 < (weapon.aimTime ?? 0)) return false;
    this.lastShot = this.fireTick;
    this.shots.push({ tick: this.fireTick, slot, yaw: aim.yaw, pitch: aim.pitch });
    this.supplySeconds = 0;
    this.weaponCooldowns[slot] = Math.max(0, this.weaponCooldowns[slot]! + shotInterval(weapon));
    return true;
  }

  private fireAt(target: SimUnit, dt: number): void {
    this.track(target, target.simPosition, dt);
    const targetAngle = this.aim!.yaw;

    const weapons = this.getWeapons();
    const distance = this.simPosition.distanceTo(target.simPosition);

    for (let weaponIndex = 0; weaponIndex < weapons.length; weaponIndex++) {
      const weaponSlot = weapons[weaponIndex];
      const weaponData = this.getResolvedWeapon(weaponIndex);
      if (!weaponSlot || !weaponData || weaponData.range < distance) continue;
      if (weaponIndex > 0 && this.indirect && !hasTerrainLineOfSight(this.context.currentMap, this.simPosition, target.simPosition)) continue;
      if (!this.release(weaponIndex, weaponData)) continue;

      for (let shot = 0; shot < weaponSlot.count; shot++) {
        const attackOrigin = {
          x: this.simPosition.x + Math.sin(targetAngle) * 2,
          y: this.simPosition.y + 1,
          z: this.simPosition.z + Math.cos(targetAngle) * 2,
        };

        const attackResult = resolveCombatAttack({
          attackOrigin,
          targetPosition: target.simPosition,
          targetFacingY: target.simRotationY,
          targetArmor: {
            front: target.getArmor('front'),
            side: target.getArmor('side'),
            rear: target.getArmor('rear'),
          },
          weapon: weaponData,
          attackerMorale: this._morale,
          targetCoverValue: target.cover,
          rng: this.context.rng,
          ...(target.isGarrisoned && target.garrisonedBuilding
            ? { defenseBonus: target.garrisonedBuilding.defenseBonus ?? 0.5 }
            : {}),
        });

        if (target._returnFireOnly && target.resolvedWeapons.some(Boolean) && target.context.canAutoEngage) {
          target.returnFireTarget = this;
        }

        if (attackResult.impact.damageResult.damage > 0) {
          const damage = this.applyHit(target, attackResult.impact.damageResult.damage);
          this.addWeaponDamage(weaponIndex, damage);
        }

        target.suppressMorale(attackResult.impact.damageResult.suppression * this.firepower);

        if (target.health <= 0) {
          break;
        }
      }

      if (target.health <= 0) {
        break;
      }
    }
  }

  /** A squad on foot can search cover more closely than a vehicle with the same optics. */
  canSpot(target: SimUnit, distanceSquared: number): boolean {
    if (distanceSquared > this.visionRangeSquared) return false;
    if (!isWideMap(this.context.currentMap?.size)) return true;
    const exposure = target.fireTick - target.lastShot < 3 * TICKS_PER_SECOND ? 0.35 : 1;
    const cover = target.onFoot ? target.cover * (this.onFoot ? 0.55 : 1) : 0;
    const visible = (1 - cover * exposure) * (1 - target.stealth * exposure);
    return distanceSquared <= this.visionRangeSquared * visible * visible;
  }

  private get cover(): number {
    if (this.garrisonedBuilding) return this.garrisonedBuilding.stealthBonus ?? 0.5;
    const terrain = this.context.getTerrainAt(this.simPosition.x, this.simPosition.z);
    if (!terrain) return 0;

    switch (terrain.cover) {
      case 'light':
        return 0.2;
      case 'heavy':
        return 0.5;
      case 'full':
        return 0.8;
      default:
        return 0;
    }
  }

  private processGarrison(dt: number): void {
    const building = this.garrisonTarget;
    if (!building || !this.context.hasBuildingCapacity(building)) {
      this.finishGarrisonCommand();
    } else if (!this._isEntering) {
      this.processMovement(dt);
    }
  }

  private performEnterBuilding(): void {
    const building = this.garrisonTarget;
    if (building) this.context.tryGarrison(this, building);
    this.finishGarrisonCommand();
  }

  private finishGarrisonCommand(): void {
    this._isEntering = false;
    this.targetPosition = null;
    this.waypoints = [];
    this.currentWaypointIndex = 0;
    this.velocity.set(0, 0, 0);
    this.completeCommand();
  }

  private performCompleteDigIn(): void {
    if (!this._isDigging) return;

    const building = this.context.spawnDefensiveStructure(this);
    if (building) {
      this.context.tryGarrison(this, building);
    }

    this._isDigging = false;
    this.completeCommand();
  }

  private processMount(dt: number): void {
    const transport = this.currentCommand.targetUnit;
    if (!this.targetPosition || !transport || transport.health <= 0 || transport.isMounted) {
      this.completeCommand();
      return;
    }

    _moveDir.subVectors(transport.simPosition, this.simPosition);
    _moveDir.y = 0;
    const distance = _moveDir.length();

    if (distance < 3.0) {
      if (!this.canCrossWater(transport.simPosition)) return;
      const success = this.context.tryMount(this, transport);
      this.targetPosition = null;
      this.completeCommand();
      if (!success) {
        // Failed to mount - command already completed
      }
      return;
    }

    _moveDir.normalize();
    const moveSpeed = this.speed * dt;
    this.velocity.copy(_moveDir).multiplyScalar(moveSpeed);
    if (!this.canCrossWater(_nextPos.copy(this.simPosition).add(this.velocity))) return;
    this.simPosition.add(this.velocity);
    this.simPosition.y = this.context.getElevationAt(this.simPosition.x, this.simPosition.z);

    const targetAngle = Math.atan2(_moveDir.x, _moveDir.z);
    this.simRotationY = targetAngle;
  }

  // ─── Routing ─────────────────────────────────────────────────

  private processRouting(dt: number): void {
    const enemies = this.context.getAllUnits(this.team === 'player' ? 'enemy' : 'player');

    if (enemies.length === 0) {
      this._isRouting = false;
      this._morale = 30;
      this.pendingEvents.push({ type: 'rout_recovered' });
      return;
    }

    // Commander rally check
    const allies = this.context.getAllUnits(this.team);
    for (const ally of allies) {
      if (ally.data?.isCommander) {
        const distToCommander = this.simPosition.distanceTo(ally.simPosition);
        const auraRadius = ally.data.commanderAuraRadius || 30;
        if (distToCommander < auraRadius) {
          this._morale += dt * 10;
          if (this._morale >= 30) {
            this._isRouting = false;
            this.pendingEvents.push({ type: 'rallied' });
            return;
          }
        }
      }
    }

    // Flee from enemies
    _testPos.set(0, 0, 0);
    for (const enemy of enemies) {
      _testPos.add(enemy.simPosition);
    }
    _testPos.divideScalar(enemies.length);

    _moveDir.subVectors(this.simPosition, _testPos).normalize();
    // Route targets bypass normal order validation. A unit outside the map
    // cannot find a path to its next destination even after it recovers.
    const fleeTarget = this.findNearestCover(_moveDir) ?? this.simPosition.clone().addScaledVector(_moveDir, 50);
    const map = this.context.currentMap;
    if (map) {
      fleeTarget.x = THREE.MathUtils.clamp(fleeTarget.x, -map.width / 2, map.width / 2);
      fleeTarget.z = THREE.MathUtils.clamp(fleeTarget.z, -map.height / 2, map.height / 2);
      fleeTarget.y = this.context.getElevationAt(fleeTarget.x, fleeTarget.z);
    }

    this.targetPosition = fleeTarget;
    this.processMovement(dt);

    // Morale recovery
    const inCover = this.isInCover();
    const hiddenFromEnemies = !this.hasLOSToAnyEnemy();

    let moraleRecoveryRate = dt * 2;
    if (inCover) moraleRecoveryRate *= 2;
    if (hiddenFromEnemies) moraleRecoveryRate *= 2;

    const vetMult = this.unitData ? (1 + this.unitData.veterancyBonus * this._veterancy) : 1;
    moraleRecoveryRate *= vetMult;

    if (this._morale < 30) {
      this._morale += moraleRecoveryRate;
      if (this._morale >= 30) {
        this._isRouting = false;
        this.pendingEvents.push({ type: 'rout_recovered' });
      }
    }
  }

  private findNearestCover(direction: THREE.Vector3): THREE.Vector3 | null {
    const map = this.context.currentMap;
    if (!map) return null;

    const searchRadius = 30;
    const terrain = map.terrain;
    const cellSize = 4;

    for (let dx = -searchRadius; dx <= searchRadius; dx += cellSize) {
      for (let dz = -searchRadius; dz <= searchRadius; dz += cellSize) {
        _testPos.set(this.simPosition.x + dx, 0, this.simPosition.z + dz);

        _perpDir.subVectors(_testPos, this.simPosition).normalize();
        if (_perpDir.dot(direction) < 0) continue;

        const gridX = Math.floor((_testPos.x + map.width / 2) / cellSize);
        const gridZ = Math.floor((_testPos.z + map.height / 2) / cellSize);

        if (gridZ >= 0 && gridZ < terrain.length && gridX >= 0 && gridX < (terrain[0]?.length ?? 0)) {
          const cell = terrain[gridZ]?.[gridX];
          // Clone needed: returned position stored as targetPosition
          if (cell?.type === 'forest') return _testPos.clone();
        }
      }
    }

    for (const building of map.buildings) {
      _testPos.set(building.x, 0, building.z);
      _perpDir.subVectors(_testPos, this.simPosition).normalize();
      if (_perpDir.dot(direction) > 0.5) {
        // Clone needed: returned position stored as targetPosition
        return _testPos.clone().addScaledVector(direction, building.width);
      }
    }

    return null;
  }

  private isInCover(): boolean {
    const map = this.context.currentMap;
    if (!map) return false;

    const cellSize = 4;
    const gridX = Math.floor((this.simPosition.x + map.width / 2) / cellSize);
    const gridZ = Math.floor((this.simPosition.z + map.height / 2) / cellSize);

    const terrain = map.terrain;
    if (gridZ >= 0 && gridZ < terrain.length && gridX >= 0 && gridX < (terrain[0]?.length ?? 0)) {
      const cell = terrain[gridZ]?.[gridX];
      if (cell?.type === 'forest') return true;
    }

    for (const building of map.buildings) {
      const dist = Math.sqrt(
        (this.simPosition.x - building.x) ** 2 +
        (this.simPosition.z - building.z) ** 2
      );
      if (dist < building.width + 2) return true;
    }

    return false;
  }

  private hasLOSToAnyEnemy(): boolean {
    const enemies = this.context.getAllUnits(this.team === 'player' ? 'enemy' : 'player');

    for (const enemy of enemies) {
      const dist = this.simPosition.distanceTo(enemy.simPosition);
      if (dist < 50) {
        if (this.context.isFogOfWarEnabled()) {
          const enemyCanSee = this.context.isPositionVisible(this.simPosition.x, this.simPosition.z);
          if (!enemyCanSee) continue;
        }
        return true;
      }
    }

    return false;
  }

  // ─── Separation ──────────────────────────────────────────────

  private applySeparation(): THREE.Vector3 {
    _sepForce.set(0, 0, 0);
    const collisionRadius = this.getCollisionRadius();
    const checkRadius = collisionRadius * 4;

    const nearbyUnits = this.context.getUnitsInRadius(this.simPosition, checkRadius, this.team);

    for (const other of nearbyUnits) {
      if (other.id === this.id) continue;
      if (other.health <= 0 || other.isMounted || other.isGarrisoned) continue;
      if (other.currentCommand.type === UnitCommand.Mount && other.currentCommand.targetUnit === this) continue;

      _toOther.subVectors(this.simPosition, other.simPosition);
      _toOther.y = 0;
      const dist = _toOther.length();

      const otherRadius = other.getCollisionRadius();
      const minDist = collisionRadius + otherRadius + 1.0;

      if (dist < minDist && dist > 0.01) {
        _toOther.normalize();

        if (this.shouldCheckTerrain()) {
          const testDistance = 2.0;
          _testPos.copy(this.simPosition).addScaledVector(_toOther, testDistance);
          const slope = this.calculateSlopeTo(_testPos);

          if (slope > 1.0) {
            // Try perpendicular directions to avoid steep terrain
            // Test right perpendicular
            _perpDir.set(-_toOther.z, 0, _toOther.x);
            _testAlt.copy(this.simPosition).addScaledVector(_perpDir, testDistance);
            const slopeRight = this.calculateSlopeTo(_testAlt);

            // Test left perpendicular
            _testAlt.copy(this.simPosition);
            _testAlt.x += _toOther.z * testDistance;
            _testAlt.z += -_toOther.x * testDistance;
            const slopeLeft = this.calculateSlopeTo(_testAlt);

            if (slopeRight <= 1.0 && slopeRight <= slopeLeft) {
              _toOther.set(-_toOther.z, 0, _toOther.x);
            } else if (slopeLeft <= 1.0) {
              _toOther.set(_toOther.z, 0, -_toOther.x);
            } else {
              continue;
            }
          }
        }

        const ratio = (minDist - dist) / minDist;
        const pushStrength = ratio * ratio;
        _sepForce.addScaledVector(_toOther, pushStrength * 2.0);
      }
    }

    return _sepForce;
  }

  private applyStationarySeparation(dt: number): void {
    const separationForce = this.applySeparation();
    if (separationForce.length() > 0.01) {
      const separationSpeed = this.speed * 0.3 * dt;
      separationForce.normalize().multiplyScalar(separationSpeed);
      if (!this.canStepTo(_nextPos.copy(this.simPosition).add(separationForce))) return;

      this.simPosition.add(separationForce);

      const terrainHeight = this.context.getElevationAt(this.simPosition.x, this.simPosition.z);
      const cat = this.unitData?.category ?? 'INF';
      const isAircraft = cat === 'HEL' || cat === 'AIR';

      if (isAircraft) {
        this.simPosition.y = terrainHeight + 20;
      } else {
        this.simPosition.y = terrainHeight;
      }
    }
  }

  // ─── Terrain Helpers ─────────────────────────────────────────

  private shouldCheckTerrain(): boolean {
    const cat = this.unitData?.category ?? 'INF';
    return cat !== 'HEL' && cat !== 'AIR';
  }

  private canStepTo(target: THREE.Vector3): boolean {
    const map = this.context.currentMap;
    if (map && (Math.abs(target.x) > map.width / 2 || Math.abs(target.z) > map.height / 2)) return false;
    if (!this.shouldCheckTerrain()) return true;
    const garrisoning = this.currentCommand.type === UnitCommand.Garrison;
    return map && (map.countryside || garrisoning || this._isRouting || hasRuralWater(map))
      ? getGroundNavigation(map).canMoveDirectly(this.simPosition, target)
      : this.canCrossWater(target);
  }

  private canCrossWater(target: THREE.Vector3): boolean {
    const map = this.context.currentMap;
    if (!map || !this.shouldCheckTerrain()) return true;
    if (hasValleyChannels(map)) return getGroundNavigation(map).canMoveDirectly(this.simPosition, target);
    return getUrbanRiverAccess(map)?.canTraverse(this.simPosition, target) ?? true;
  }

  private keepVelocityOnGround(direction: THREE.Vector3, distance: number): boolean {
    if (this.canStepTo(_nextPos.copy(this.simPosition).add(this.velocity))) return true;
    // Follow the planned leg if avoidance would steer across a fence or off a bridge.
    this.velocity.copy(direction).multiplyScalar(distance);
    return this.canStepTo(_nextPos.copy(this.simPosition).add(this.velocity));
  }

  private calculateSlopeTo(targetPos: THREE.Vector3): number {
    const currentHeight = this.context.getElevationAt(this.simPosition.x, this.simPosition.z);
    const targetHeight = this.context.getElevationAt(targetPos.x, targetPos.z);
    const horizontalDist = Math.sqrt(
      (targetPos.x - this.simPosition.x) ** 2 +
      (targetPos.z - this.simPosition.z) ** 2
    );
    if (horizontalDist < 0.01) return 0;
    return Math.abs(targetHeight - currentHeight) / horizontalDist;
  }

  // Static escape directions (allocated once, never GC'd)
  private static readonly ESCAPE_DIRS: readonly THREE.Vector3[] = [
    new THREE.Vector3(1, 0, 0),
    new THREE.Vector3(-1, 0, 0),
    new THREE.Vector3(0, 0, 1),
    new THREE.Vector3(0, 0, -1),
    new THREE.Vector3(1, 0, 1).normalize(),
    new THREE.Vector3(-1, 0, 1).normalize(),
    new THREE.Vector3(1, 0, -1).normalize(),
    new THREE.Vector3(-1, 0, -1).normalize(),
  ];

  private findEscapePosition(): THREE.Vector3 | null {
    const escapeDistance = 5;
    const directions = SimUnit.ESCAPE_DIRS;

    for (let offset = 0; offset < directions.length; offset++) {
      const index = (this.nextEscapeDirection + offset) % directions.length;
      _testPos.copy(this.simPosition).addScaledVector(directions[index]!, escapeDistance);
      const slope = this.calculateSlopeTo(_testPos);
      if (slope <= 0.8 && this.canStepTo(_testPos)) {
        this.nextEscapeDirection = (index + 1) % directions.length;
        _testPos.y = this.context.getElevationAt(_testPos.x, _testPos.z);
        return _testPos.clone();
      }
    }

    return null;
  }

  // ─── Command Completion ──────────────────────────────────────

  private finishMovementWaypoint(position: THREE.Vector3): void {
    const next = this.waypoints[this.currentWaypointIndex + 1];
    if (next) {
      this.currentWaypointIndex++;
      this.targetPosition = next.clone();
      return;
    }

    if (!this.canCrossWater(position)) return;
    this.simPosition.copy(position);
    if (this.movementRecovery === 'escaping' && this.currentCommand.target) {
      this.replanBlockedMovement(this.currentCommand.target);
      return;
    }
    this.targetPosition = null;
    this.waypoints = [];
    this.currentWaypointIndex = 0;
    const garrison = this.garrisonTarget;
    if (garrison) {
      this._isEntering = true;
      this._enterTimer = this.getGarrisonDelay(garrison);
      this.velocity.set(0, 0, 0);
      return;
    }
    this.completeCommand();
  }

  private completeCommand(): void {
    this.resetMovementRecovery();
    const next = this.commandQueue.shift();
    if (!next) {
      this.currentCommand = { type: UnitCommand.None };
      return;
    }

    this.currentCommand = next;
    if (!next.target) return;
    switch (next.type) {
      case UnitCommand.Move:
      case UnitCommand.FastMove:
      case UnitCommand.Reverse:
      case UnitCommand.AttackMove:
        this.planMovement(next.target);
        break;
      default:
        this.targetPosition = next.target;
    }
  }
}
