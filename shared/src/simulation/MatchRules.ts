import type { CaptureZone, MapSize, ObjectiveType } from '../data/types';
import { GAME_CONSTANTS } from '../data/types';

export interface MatchRules {
  readonly durationSeconds: number;
  readonly overtimeSeconds: number;
  readonly victoryPoints: number | null;
  readonly captureSeconds: number;
  readonly reinforcementProtectionSeconds: number;
  readonly tickSeconds: number;
  readonly baseIncome: number;
}

const conquest: MatchRules = {
  durationSeconds: 600,
  overtimeSeconds: 30,
  victoryPoints: GAME_CONSTANTS.VICTORY_THRESHOLD,
  captureSeconds: 3,
  reinforcementProtectionSeconds: 2,
  tickSeconds: GAME_CONSTANTS.TICK_DURATION,
  baseIncome: GAME_CONSTANTS.INCOME_PER_TICK,
};

export const MATCH_MODES = {
  conquest,
  timedConquest: { ...conquest, victoryPoints: null },
} as const;

/** The score ceiling on a 300 m map is too low for the standard 2,000-point goal. */
export function getMatchRules(size: MapSize, overrides: Partial<MatchRules> = {}): MatchRules {
  const rules = { ...(size === 'small' ? MATCH_MODES.timedConquest : MATCH_MODES.conquest), ...overrides };
  for (const key of ['durationSeconds', 'captureSeconds', 'tickSeconds'] as const) {
    if (!Number.isFinite(rules[key]) || rules[key] <= 0) throw new RangeError(`${key} must be positive`);
  }
  for (const key of ['overtimeSeconds', 'reinforcementProtectionSeconds', 'baseIncome'] as const) {
    if (!Number.isFinite(rules[key]) || rules[key] < 0) throw new RangeError(`${key} must be nonnegative`);
  }
  if (rules.victoryPoints !== null && (!Number.isSafeInteger(rules.victoryPoints) || rules.victoryPoints < 1)) {
    throw new RangeError('victoryPoints must be a positive integer or null');
  }
  return rules;
}

interface ObjectiveReward {
  firstCapture: number;
  extraIncome: number;
  reinforcementDiscount?: number;
}

const rewards: Partial<Record<ObjectiveType, ObjectiveReward>> = {
  supply_cache: { firstCapture: 20, extraIncome: 0 },
  supply_depot: { firstCapture: 0, extraIncome: 2, reinforcementDiscount: 10 },
  processing_plant: { firstCapture: 0, extraIncome: 2 },
  fuel_depot: { firstCapture: 0, extraIncome: 2, reinforcementDiscount: 10 },
};
const ordinaryReward: ObjectiveReward = { firstCapture: 0, extraIncome: 0 };

export function objectiveReward(type?: ObjectiveType): Readonly<ObjectiveReward> {
  return (type && rewards[type]) || ordinaryReward;
}

export function reinforcementCost(price: number, discount = 0): number {
  return Math.max(0, price - discount);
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
