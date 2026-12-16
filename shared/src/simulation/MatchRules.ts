import { isWideMap, MAP_SIZES } from '../data/mapSizes';
import type { CaptureZone, MapSize } from '../data/types';
import { GAME_CONSTANTS } from '../data/types';

export const TICKS_PER_SECOND = 60;

export interface MatchRules {
  readonly durationSeconds: number;
  readonly overtimeSeconds: number;
  readonly victoryPoints: number | null;
  readonly captureSeconds: number;
  readonly reinforcementProtectionSeconds: number;
  readonly tickSeconds: number;
  readonly waveCredits: number;
  readonly waveSeconds: number;
}

const conquest: MatchRules = {
  durationSeconds: 600,
  overtimeSeconds: 30,
  victoryPoints: GAME_CONSTANTS.VICTORY_THRESHOLD,
  captureSeconds: 3,
  reinforcementProtectionSeconds: 2,
  tickSeconds: GAME_CONSTANTS.TICK_DURATION,
  waveCredits: GAME_CONSTANTS.INCOME_PER_WAVE,
  waveSeconds: GAME_CONSTANTS.WAVE_SECONDS,
};

export const MATCH_MODES = {
  conquest,
  timedConquest: { ...conquest, victoryPoints: null },
} as const;

export function totalValue(zones: readonly CaptureZone[]) {
  return zones.reduce((sum, zone) => sum + zone.pointsPerTick, 0);
}

// Four home sites, four central sites and two isolated flags.
const REFERENCE_BOARD_VP = 18;

/** Full control for a third of regulation time wins, regardless of flag count. */
export function getMatchRules(size: MapSize, overrides: Partial<MatchRules> = {}, zones?: readonly CaptureZone[]): MatchRules {
  const scale = Math.max(1, MAP_SIZES[size].width / 10000);
  const durationSeconds = conquest.durationSeconds * scale;
  const boardValue = zones?.length ? totalValue(zones) : REFERENCE_BOARD_VP;
  const target = isWideMap(size)
    ? Math.round(durationSeconds * boardValue / (3 * conquest.tickSeconds))
    : GAME_CONSTANTS.VICTORY_THRESHOLD;
  const rules = {
    ...conquest,
    durationSeconds,
    victoryPoints: size === 'small' ? null : target,
    ...overrides,
  };
  for (const key of ['durationSeconds', 'captureSeconds', 'tickSeconds', 'waveSeconds'] as const) {
    if (!Number.isFinite(rules[key]) || rules[key] <= 0) throw new RangeError(`${key} must be positive`);
  }
  for (const key of ['overtimeSeconds', 'reinforcementProtectionSeconds', 'waveCredits'] as const) {
    if (!Number.isFinite(rules[key]) || rules[key] < 0) throw new RangeError(`${key} must be nonnegative`);
  }
  if (rules.victoryPoints !== null && (!Number.isSafeInteger(rules.victoryPoints) || rules.victoryPoints < 1)) {
    throw new RangeError('victoryPoints must be a positive integer or null');
  }
  return rules;
}

export function matchTickLimit(size: MapSize): number {
  const { durationSeconds, overtimeSeconds } = getMatchRules(size);
  return (durationSeconds + overtimeSeconds) * TICKS_PER_SECOND;
}

export function insideCaptureZone(zone: CaptureZone, x: number, z: number) {
  return Math.abs(x - zone.x) <= zone.width / 2 && Math.abs(z - zone.z) <= zone.height / 2;
}

export function paysOut(zone: CaptureZone): boolean {
  return zone.owner !== 'neutral' && !zone.isContested && !zone.capturingTeam;
}

/** Award a single extra period when a side still has a plausible comeback at the bell. */
export class MatchClock {
  overtime = false;
  constructor(readonly rules: MatchRules) {}

  get deadline(): number {
    return this.rules.durationSeconds + (this.overtime ? this.rules.overtimeSeconds : 0);
  }

  secondsRemaining(elapsed: number): number {
    return Math.max(0, Math.ceil(this.deadline - elapsed));
  }

  /** Even immediate control of every site through overtime must leave a possible tie. */
  lockedWinner(elapsed: number, score: { player: number; enemy: number }, zones: readonly CaptureZone[], recovery: number) {
    const { durationSeconds, overtimeSeconds, tickSeconds } = this.rules;
    const ticks = Math.floor((durationSeconds + overtimeSeconds) / tickSeconds) - Math.floor(elapsed / tickSeconds);
    const maximum = ticks * totalValue(zones) + recovery;
    if (Math.abs(score.player - score.enemy) <= maximum) return null;
    return score.player > score.enemy ? 'player' : 'enemy';
  }

  checkOvertime(elapsed: number, score: { player: number; enemy: number }, zones: readonly CaptureZone[]): void {
    if (this.overtime || this.rules.overtimeSeconds <= 0 || elapsed < this.rules.durationSeconds) return;

    const trailing = score.player === score.enemy ? null : score.player < score.enemy ? 'player' : 'enemy';
    const available = zones.filter(zone => zone.isContested || (zone.capturingTeam && (!trailing || zone.capturingTeam === trailing)));
    if (!available.length) return;
    const ticks = Math.floor((this.deadline + this.rules.overtimeSeconds) / this.rules.tickSeconds)
      - Math.floor(this.deadline / this.rules.tickSeconds);
    const possiblePoints = zones.reduce((sum, zone) =>
      sum + (zone.owner === trailing || available.includes(zone) ? zone.pointsPerTick : 0), 0);
    this.overtime = ticks * possiblePoints >= Math.abs(score.player - score.enemy);
  }
}

/** Small boards use the listed km/h. Keep the accelerated pace of kilometre-scale boards. */
export function travelMetresPerSecond(kmh: number, size?: MapSize): number {
  return size === 'small' ? kmh / 3.6 : kmh;
}
