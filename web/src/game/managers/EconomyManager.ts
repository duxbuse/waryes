/**
 * EconomyManager - Client adapter wrapping SimEconomyManager
 *
 * Handles DOM updates, audio, and map renderer integration.
 * All economy/scoring logic lives in SimEconomyManager (shared package).
 */

import type { Game } from '../../core/Game';
import type { CaptureZone } from '../../data/types';
import { SimEconomyManager } from '@shared/simulation/SimEconomyManager';
import type { TeamScore } from '@shared/simulation/SimEconomyManager';
import { getMatchRules, paysOut } from '@shared/simulation/MatchRules';
import { CreditTickTimer } from '../ui/CreditTickTimer';

export type { TeamScore } from '@shared/simulation/SimEconomyManager';

export class EconomyManager {
  private sim = new SimEconomyManager();
  private incomeTeam: 'player' | 'enemy' = 'player';

  // UI elements
  private barCreditsEl: HTMLElement | null = null;
  private barIncomeEl: HTMLElement | null = null;
  private playerScoreEl: HTMLElement | null = null;
  private enemyScoreEl: HTMLElement | null = null;
  private tickTimer: CreditTickTimer | null = null;
  private objectivesEl: HTMLElement | null = null;
  private previousProgress = 0;

  constructor(private readonly game: Game) {}


  initialize(captureZones: CaptureZone[]): void {
    this.incomeTeam = 'player';
    this.sim = new SimEconomyManager(getMatchRules(this.game.currentMap?.size ?? 'small'));
    this.previousProgress = 0;
    // Snapshots supply the zone state. Only deployment spends credits on the client.
    this.sim.initialize(captureZones, () => 0);
    this.sim.registerPlayer(this.game.getLocalPlayerId(), 'player');

    this.setupUI();
    this.updateUI();
  }

  private setupUI(): void {
    this.objectivesEl = document.getElementById('objective-status');
    this.playerScoreEl = document.getElementById('score-blue');
    this.enemyScoreEl = document.getElementById('score-red');

    // Also track battle bar elements
    this.barCreditsEl = document.getElementById('bar-credits-value');
    this.barIncomeEl = document.getElementById('bar-income-value');

    // Create tick timer visual next to income display
    this.tickTimer?.destroy();
    this.tickTimer = null;
    const battleInfoPanel = document.getElementById('battle-info-panel');
    if (battleInfoPanel && this.barIncomeEl) {
      // Find the income text element's parent to insert timer after it
      const incomeParent = this.barIncomeEl.parentElement;
      if (incomeParent) {
        this.tickTimer = new CreditTickTimer(incomeParent);
      }
    }
  }

  private updateUI(): void {
    const localPlayerId = this.game.getLocalPlayerId();
    const credits = this.sim.getCredits(localPlayerId);
    const score = this.sim.getScore();
    const captureZones = this.sim.getCaptureZones();

    const set = (element: HTMLElement | null, text: string) => {
      if (element && element.textContent !== text) element.textContent = text;
    };
    const incomeText = `+${this.sim.getIncome(this.incomeTeam)}/tick`;
    set(this.barCreditsEl, String(credits));
    set(this.barIncomeEl, incomeText);
    set(this.playerScoreEl, String(score.player));
    set(this.enemyScoreEl, String(score.enemy));

    if (!this.objectivesEl) return;
    const rates = { player: 0, enemy: 0 };
    let status = '';
    for (const zone of captureZones) {
      if (zone.owner !== 'neutral' && paysOut(zone)) rates[zone.owner] += zone.pointsPerTick;
      if (zone.isContested) {
        status = `${zone.name} contested · scoring paused`;
      } else if (!status && zone.capturingTeam) {
        const side = zone.capturingTeam === 'player' ? 'Blue' : 'Red';
        const seconds = Math.ceil(this.sim.rules.captureSeconds * (1 - zone.captureProgress / 100));
        status = `${side} taking ${zone.name} · ${seconds}s`;
      }
    }
    const gap = score.player - score.enemy;
    const lead = !gap ? 'Tied' : `${gap > 0 ? 'Blue' : 'Red'} leads by ${Math.abs(gap)}`;
    if (!status && !rates.player && !rates.enemy) status = `Hold a zone for ${this.sim.rules.captureSeconds}s to claim it`;
    const discount = this.reinforcementDiscount;
    const depotBonus = discount ? `\nDepot secured · Next reinforcement −${discount} credits` : '';
    set(this.objectivesEl, `${status || lead}   ·   Blue +${rates.player}   Red +${rates.enemy} / ${this.sim.rules.tickSeconds}s${depotBonus}`);
  }


  /** Apply canonical scores and captures, and the receiving player's economy. */
  applyAuthoritativeState(state: {
    score: TeamScore;
    incomeProgress?: number;
    captureZones: Array<{
      id: string;
      owner: CaptureZone['owner'];
      captureProgress: number;
      isContested?: boolean;
      capturingTeam?: 'player' | 'enemy';
    }>;
  }, team: 'player' | 'enemy' = 'player', credits?: number, reinforcementDiscount?: number): void {
    const previousZones = new Map(
      this.sim.getCaptureZones().map((zone, index) => [zone.id, { owner: zone.owner, index }]),
    );

    this.incomeTeam = team;
    if (credits !== undefined) {
      const localPlayerId = this.game.getLocalPlayerId();
      this.sim.applyPlayerInventory(localPlayerId, credits, reinforcementDiscount);
    }
    this.sim.applyAuthoritativeState(state);
    if (state.incomeProgress !== undefined) {
      if (state.incomeProgress < this.previousProgress) this.game.audioManager.playSound('income_tick');
      this.previousProgress = state.incomeProgress;
      this.tickTimer?.update(state.incomeProgress);
    }

    for (const zoneState of state.captureZones) {
      const previous = previousZones.get(zoneState.id);
      if (previous && previous.owner !== zoneState.owner) {
        this.game.fogOfWarRenderer?.updateCaptureZoneOwner(previous.index, zoneState.owner === team);
      }
      if (previous && previous.owner !== zoneState.owner && zoneState.owner !== 'neutral') {
        this.game.audioManager.playSound('zone_capture');
      }

      this.game.mapRenderer?.updateAuthoritativeCaptureZone(
        zoneState.id,
        zoneState.owner,
        zoneState.captureProgress / 100,
        zoneState.isContested ?? false,
        ...(zoneState.capturingTeam ? [zoneState.capturingTeam] as const : []),
      );
    }

    this.updateUI();
  }

  /** Get local player's credits */
  getPlayerCredits(): number {
    const localPlayerId = this.game.getLocalPlayerId();
    return this.sim.getCredits(localPlayerId);
  }

  get reinforcementDiscount(): number {
    return this.sim.getReinforcementDiscount(this.game.getLocalPlayerId());
  }

  /** Spend credits for local player */
  spendCredits(amount: number): boolean {
    const localPlayerId = this.game.getLocalPlayerId();
    const result = this.sim.spendCredits(localPlayerId, amount);
    if (result) this.updateUI();
    return result;
  }

  /** Add credits to local player */
  addPlayerCredits(amount: number): void {
    const localPlayerId = this.game.getLocalPlayerId();
    this.sim.addCredits(localPlayerId, amount);
    this.updateUI();
  }

  getScore(): TeamScore { return this.sim.getScore(); }
  getCaptureZones(): CaptureZone[] { return this.sim.getCaptureZones(); }
}
