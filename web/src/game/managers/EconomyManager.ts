/**
 * EconomyManager - Client adapter wrapping SimEconomyManager
 *
 * Handles DOM updates, audio, and map renderer integration.
 * All economy/scoring logic lives in SimEconomyManager (shared package).
 */

import type { RelayState } from '@shared/simulation/LostTransmission';
import type { Game } from '../../core/Game';
import type { CaptureZone } from '../../data/types';
import { SimEconomyManager } from '@shared/simulation/SimEconomyManager';
import type { TeamScore } from '@shared/simulation/SimEconomyManager';
import { getMatchRules, paysOut } from '@shared/simulation/MatchRules';
import { CreditTickTimer } from '../ui/CreditTickTimer';

export type { TeamScore } from '@shared/simulation/SimEconomyManager';

export class EconomyManager {
  private sim = new SimEconomyManager();
  private relayButton: HTMLButtonElement | undefined;
  wavesRemaining = this.initialWaves();

  // UI elements
  private barCreditsEl: HTMLElement | null = null;
  private barIncomeEl: HTMLElement | null = null;
  private playerScoreEl: HTMLElement | null = null;
  private enemyScoreEl: HTMLElement | null = null;
  private tickTimer: CreditTickTimer | null = null;
  private objectivesEl: HTMLElement | null = null;
  private previousProgress = 0;

  constructor(private readonly game: Game) {}

  private initialWaves() {
    return Math.ceil(this.sim.rules.durationSeconds / this.sim.rules.waveSeconds) - 1;
  }

  initialize(captureZones: CaptureZone[]): void {
    this.sim = new SimEconomyManager(getMatchRules(this.game.currentMap?.size ?? 'small', {}, captureZones));
    this.wavesRemaining = this.initialWaves();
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
    if (battleInfoPanel) {
      this.relayButton?.remove();
      const button = document.createElement('button');
      button.id = 'relay-call';
      button.hidden = true;
      button.title = 'Centre camera on the relay. Hold alone for 15 seconds to recover up to 30 points, capped at a tie.';
      battleInfoPanel.append(button);
      this.relayButton = button;
    }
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
    const { waveCredits, waveSeconds } = this.sim.rules;
    const seconds = Math.ceil(waveSeconds * (1 - this.previousProgress) - 1e-7);
    const incomeText = this.wavesRemaining === 0 ? 'Final wave paid' : `+${waveCredits} in ${seconds}s`;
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
    set(this.objectivesEl, `${status || lead}   ·   Blue +${rates.player}   Red +${rates.enemy} / ${this.sim.rules.tickSeconds}s`);
  }


  private showRelay(relay?: RelayState) {
    const button = this.relayButton;
    if (!button) return;
    const visible = relay?.phase !== 'resolved' ? relay : undefined;
    if (this.game.minimapRenderer) this.game.minimapRenderer.relay = visible;
    if (this.game.currentMap) this.game.mapRenderer?.showRelay?.(this.game.currentMap, visible);
    button.hidden = !relay;
    if (!relay) return;
    button.onclick = () => this.game.cameraController.setPosition(relay.x, relay.z);
    const team = relay.side === 'player' ? 'Blue' : 'Red';
    const status = relay.phase === 'warning' ? `Opens in ${relay.seconds}s · Recover up to 30 pts`
      : relay.phase === 'resolved' ? relay.recovered ? `${team} recovered ${relay.recovered} pts` : `${team} denied recovery`
      : `${relay.contested ? 'Contested' : relay.side ? team : 'Hold'} ${Math.floor(relay.held)}/15s · ${relay.seconds}s left`;
    const text = '◆ Lost transmission · ' + status;
    if (button.textContent !== text) button.textContent = text;
  }

  /** Apply canonical scores and captures, and the receiving player's economy. */
  applyAuthoritativeState(state: {
    score: TeamScore;
    incomeProgress?: number;
    relay?: RelayState;
    battleSecondsRemaining?: number;
    captureZones: Array<{
      id: string;
      owner: CaptureZone['owner'];
      captureProgress: number;
      isContested?: boolean;
      capturingTeam?: 'player' | 'enemy';
    }>;
  }, team: 'player' | 'enemy' = 'player', credits?: number): void {
    const previousZones = new Map(
      this.sim.getCaptureZones().map((zone, index) => [zone.id, { owner: zone.owner, index }]),
    );

    if (state.incomeProgress === 1 || state.battleSecondsRemaining !== undefined) {
      this.wavesRemaining = state.incomeProgress === 1 ? 0 :
        Math.max(0, Math.ceil(state.battleSecondsRemaining! / this.sim.rules.waveSeconds) - 1);
    }
    if (credits !== undefined) {
      const localPlayerId = this.game.getLocalPlayerId();
      this.sim.applyPlayerInventory(localPlayerId, credits);
    }
    this.sim.applyAuthoritativeState(state);
    this.showRelay(state.relay);
    if (state.incomeProgress !== undefined) {
      if (state.incomeProgress < this.previousProgress || (state.incomeProgress === 1 && this.previousProgress < 1))
        this.game.audioManager.playSound('income_tick');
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
