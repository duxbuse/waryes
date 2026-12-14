/**
 * SimEconomyManager - Pure simulation logic for economy, scoring, and zone capture.
 *
 * No rendering, DOM, or audio dependencies.
 * Used by both client (wrapped in EconomyManager adapter) and server (headless).
 */

import type { CaptureZone } from '../data/types';
import { GAME_CONSTANTS } from '../data/types';
import { MATCH_MODES, objectiveReward, paysOut, reinforcementCost, type MatchRules } from './MatchRules';

export interface TeamScore {
  player: number;
  enemy: number;
}

/** Result of a capture zone update, for the rendering layer to consume */
export interface ZoneCaptureEvent {
  zoneId: string;
  capturedBy: 'player' | 'enemy';
}

/** Describes units inside a zone by team */
export interface ZonePresence {
  zoneId: string;
  playerCount: number;
  enemyCount: number;
  isContested: boolean;
  /** True only on transition into contested state */
  becameContested: boolean;
}

interface ZoneUnit {
  readonly health: number;
  readonly isMounted: boolean;
  readonly position: { x: number; z: number };
}

export type CountUnitsInZoneFn = (zone: CaptureZone, team: 'player' | 'enemy') => number;

/** Read directly from the simulation ownership index. No per-zone copies of units or positions. */
export function countUnitsInZone(zone: CaptureZone, units: readonly ZoneUnit[]): number {
  const halfWidth = zone.width / 2;
  const halfHeight = zone.height / 2;
  let count = 0;
  for (const unit of units) {
    if (unit.health <= 0 || unit.isMounted) continue;
    const { x, z } = unit.position;
    if (Math.abs(x - zone.x) <= halfWidth && Math.abs(z - zone.z) <= halfHeight) count++;
  }
  return count;
}

export class SimEconomyManager {
  // Credits - now per-player instead of per-team
  private playerCredits: Map<string, number> = new Map();
  private playerTeams: Map<string, 'player' | 'enemy'> = new Map();

  // Income
  private tickTimer: number = 0;
  private readonly claimedRewards = new Map<string, Set<string>>();
  private readonly depotClaimed = new Set<'player' | 'enemy'>();
  private readonly reinforcementDiscounts = new Map<string, number>();

  // Capture zones
  private captureZones: CaptureZone[] = [];

  // Scoring
  private score: TeamScore = { player: 0, enemy: 0 };

  // Pending events for rendering layer
  private pendingCaptureEvents: ZoneCaptureEvent[] = [];
  private pendingPresences: ZonePresence[] = [];
  private tickProcessed: boolean = false;
  private victoryWinner: 'player' | 'enemy' | null = null;

  private countUnits: CountUnitsInZoneFn = () => 0;

  readonly rules: MatchRules;

  constructor(rules: MatchRules | number = MATCH_MODES.conquest) {
    this.rules = typeof rules === 'number' ? { ...MATCH_MODES.conquest, victoryPoints: rules } : rules;
    if (!(this.rules.tickSeconds > 0)) throw new RangeError('tickSeconds must be positive');
  }

  initialize(captureZones: CaptureZone[], countUnits: CountUnitsInZoneFn): void {
    this.captureZones = captureZones;
    this.score = { player: 0, enemy: 0 };
    this.tickTimer = 0;
    this.countUnits = countUnits;
    this.claimedRewards.clear();
    this.depotClaimed.clear();
    this.reinforcementDiscounts.clear();
    this.pendingCaptureEvents = [];
    this.pendingPresences = [];
    this.tickProcessed = false;
    this.victoryWinner = null;
    // Note: playerCredits and playerTeams are NOT cleared - they persist across game phases
  }

  /**
   * Register a player and give them starting credits
   */
  registerPlayer(playerId: string, team: 'player' | 'enemy'): void {
    if (!this.playerCredits.has(playerId)) {
      this.playerCredits.set(playerId, GAME_CONSTANTS.STARTING_CREDITS);
    }
    this.playerTeams.set(playerId, team);
  }

  /**
   * Remove a player (e.g., when they disconnect)
   */
  removePlayer(playerId: string): void {
    this.playerCredits.delete(playerId);
    this.reinforcementDiscounts.delete(playerId);
    this.playerTeams.delete(playerId);
  }

  // ─── Tick-based update ─────────────────────────────────────────

  update(dt: number): void {
    this.tickProcessed = false;
    this.pendingCaptureEvents = [];
    this.pendingPresences = [];
    this.victoryWinner = null;

    // Resolve capture and income in chronological order even on a catch-up frame.
    while (dt > 0 && !this.victoryWinner) {
      const step = Math.min(dt, this.rules.tickSeconds - this.tickTimer);
      this.updateCaptureZones(step);
      dt -= step;
      this.tickTimer += step;
      if (this.tickTimer >= this.rules.tickSeconds - 1e-9) {
        this.tickTimer = 0;
        this.processTick();
        this.tickProcessed = true;
      }
    }
  }

  getIncome(team: 'player' | 'enemy'): number {
    let income = this.rules.baseIncome;
    for (const zone of this.captureZones) {
      if (zone.owner === team && paysOut(zone)) {
        income += zone.pointsPerTick + objectiveReward(zone.objectiveType).extraIncome;
      }
    }
    return income;
  }

  private processTick(): void {
    for (const zone of this.captureZones) {
      if (zone.owner !== 'neutral' && paysOut(zone)) this.score[zone.owner] += zone.pointsPerTick;
    }
    const income = { player: this.getIncome('player'), enemy: this.getIncome('enemy') };
    for (const [playerId, team] of this.playerTeams) this.addCredits(playerId, income[team]);

    const target = this.rules.victoryPoints;
    const { player, enemy } = this.score;
    if (target !== null && Math.max(player, enemy) >= target && player !== enemy) {
      this.victoryWinner = player > enemy ? 'player' : 'enemy';
    }
  }

  // ─── Zone capture logic ────────────────────────────────────────

  private updateCaptureZones(dt: number): void {
    for (const zone of this.captureZones) {
      const playerCount = this.countUnits(zone, 'player');
      const enemyCount = this.countUnits(zone, 'enemy');
      const isContested = playerCount > 0 && enemyCount > 0;
      const becameContested = isContested && !zone.isContested;
      zone.isContested = isContested;
      if (!isContested) {
        const team = playerCount ? 'player' : enemyCount ? 'enemy' : undefined;
        this.advanceCapture(zone, team, dt);
      }

      this.pendingPresences.push({
        zoneId: zone.id,
        playerCount,
        enemyCount,
        isContested,
        becameContested,
      });
    }
  }

  private advanceCapture(zone: CaptureZone, team: CaptureZone['capturingTeam'], dt: number): void {
    if (!team || zone.owner === team) {
      delete zone.capturingTeam;
      zone.captureProgress = zone.owner === 'neutral' ? 0 : 100;
      return;
    }
    if (zone.capturingTeam !== team) {
      zone.capturingTeam = team;
      zone.captureProgress = 0;
    }
    zone.captureProgress += 100 * dt / this.rules.captureSeconds;
    if (zone.captureProgress < 100 - 1e-9) return;

    zone.captureProgress = 100;
    zone.owner = team;
    delete zone.capturingTeam;
    this.pendingCaptureEvents.push({ zoneId: zone.id, capturedBy: team });
    const { firstCapture, reinforcementDiscount } = objectiveReward(zone.objectiveType);
    if (reinforcementDiscount && !this.depotClaimed.has(team)) {
      this.depotClaimed.add(team);
      for (const [playerId, playerTeam] of this.playerTeams) {
        if (playerTeam === team) this.reinforcementDiscounts.set(playerId, reinforcementDiscount);
      }
    }
    if (!firstCapture) return;
    const claims = this.claimedRewards.get(zone.id) ?? new Set<string>();
    if (claims.has(team)) return;
    claims.add(team);
    this.claimedRewards.set(zone.id, claims);
    for (const [playerId, playerTeam] of this.playerTeams) {
      if (playerTeam === team) this.addCredits(playerId, firstCapture);
    }
  }

  // ─── Event queries (for rendering layer) ───────────────────────

  /** True if an income tick was processed this frame */
  wasTickProcessed(): boolean { return this.tickProcessed; }

  /** Pending capture events this frame */
  getCaptureEvents(): readonly ZoneCaptureEvent[] { return this.pendingCaptureEvents; }

  /** Zone presence info this frame */
  getZonePresences(): readonly ZonePresence[] { return this.pendingPresences; }

  /** Non-null if victory was triggered this frame */
  getVictoryWinner(): 'player' | 'enemy' | null { return this.victoryWinner; }

  /** Get current progress toward next tick (0.0 to 1.0) */
  getTickProgress(): number {
    return this.tickTimer / this.rules.tickSeconds;
  }

  // ─── Credits ───────────────────────────────────────────────────

  /** Get credits for a specific player */
  getCredits(playerId: string): number {
    return this.playerCredits.get(playerId) ?? 0;
  }

  /** Get all player IDs and their credits (for UI/debugging) */
  getAllPlayerCredits(): Array<{ playerId: string; credits: number; team: 'player' | 'enemy' }> {
    const result: Array<{ playerId: string; credits: number; team: 'player' | 'enemy' }> = [];
    for (const [playerId, credits] of this.playerCredits.entries()) {
      const team = this.playerTeams.get(playerId);
      if (team) {
        result.push({ playerId, credits, team });
      }
    }
    return result;
  }

  getReinforcementDiscount(playerId: string): number {
    return this.reinforcementDiscounts.get(playerId) ?? 0;
  }

  getReinforcementCost(playerId: string, price: number): number {
    return reinforcementCost(price, this.getReinforcementDiscount(playerId));
  }

  /** Only an accepted order consumes the player's first-depot discount. */
  spendReinforcement(playerId: string, price: number): boolean {
    if (!this.spendCredits(playerId, this.getReinforcementCost(playerId, price))) return false;
    this.reinforcementDiscounts.delete(playerId);
    return true;
  }

  applyPlayerInventory(playerId: string, credits: number, reinforcementDiscount = 0): void {
    this.playerCredits.set(playerId, credits);
    if (reinforcementDiscount > 0) this.reinforcementDiscounts.set(playerId, reinforcementDiscount);
    else this.reinforcementDiscounts.delete(playerId);
  }

  /** Spend credits for a specific player */
  spendCredits(playerId: string, amount: number): boolean {
    const currentCredits = this.playerCredits.get(playerId) ?? 0;
    if (currentCredits >= amount) {
      this.playerCredits.set(playerId, currentCredits - amount);
      return true;
    }
    return false;
  }

  /** Spend credits for the first enemy player on the team */
  spendEnemyCredits(amount: number): boolean {
    for (const [playerId, team] of this.playerTeams.entries()) {
      if (team !== 'enemy') continue;
      if (this.spendCredits(playerId, amount)) {
        return true;
      }
    }
    return false;
  }

  /** Add credits to a specific player */
  addCredits(playerId: string, amount: number): void {
    const currentCredits = this.playerCredits.get(playerId) ?? 0;
    this.playerCredits.set(playerId, currentCredits + amount);
  }

  // ─── Score & Zones ─────────────────────────────────────────────

  getScore(): TeamScore { return { ...this.score }; }
  getCaptureZones(): CaptureZone[] { return this.captureZones; }

  /** Apply an authoritative score/capture snapshot from the server */
  applyAuthoritativeState(state: {
    score: TeamScore;
    captureZones: Array<{
      id: string;
      owner: CaptureZone['owner'];
      captureProgress: number;
      capturingTeam?: 'player' | 'enemy';
      isContested?: boolean;
    }>;
  }): void {
    this.score = { ...state.score };

    for (const zoneState of state.captureZones) {
      const zone = this.captureZones.find((candidate) => candidate.id === zoneState.id);
      if (!zone) continue;

      zone.owner = zoneState.owner;
      zone.captureProgress = zoneState.captureProgress;
      zone.isContested = zoneState.isContested ?? false;
      if (zoneState.capturingTeam) zone.capturingTeam = zoneState.capturingTeam;
      else delete zone.capturingTeam;
    }
  }
}
