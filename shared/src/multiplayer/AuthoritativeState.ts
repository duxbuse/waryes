import type { GamePhase } from '../core/GamePhase';

export interface AuthoritativeCaptureZoneState {
  id: string;
  owner: 'neutral' | 'player' | 'enemy';
  captureProgress: number;
  pointsPerTick: number;
  objectiveType?: string;
  isContested: boolean;
}

export interface AuthoritativePublicState {
  tick: number;
  phase: GamePhase | 'deployment' | 'battle' | 'victory';
  score: { player: number; enemy: number };
  captureZones: AuthoritativeCaptureZoneState[];
  victory: 'player' | 'enemy' | null;
  battleSecondsRemaining?: number;
}

export interface AuthoritativeUnitState {
  id: string;
  unitType: string;
  team: 'player' | 'enemy';
  ownerId: string;
  x: number;
  y: number;
  z: number;
  rotationY: number;
  health: number;
  morale: number;
  returnFireOnly?: boolean;
  passengerCount?: number;
}

export interface AuthoritativePlayerInventory {
  credits: number;
  remainingByUnitType: Record<string, number>;
}

export interface AuthoritativeUnitDestroyed {
  type: 'game_event';
  eventType: 'unit_destroyed';
  lobbyCode: string;
  unitId: string;
  tick: number;
  x: number;
  y: number;
  z: number;
}

export interface AuthoritativeMatchResult {
  winner: 'player' | 'enemy' | null;
  score: AuthoritativePublicState['score'];
  duration: number;
  reason: 'score' | 'disconnect' | 'forfeit' | 'time_limit';
}

export interface AuthoritativeStateSnapshot {
  type: 'state_snapshot';
  lobbyCode: string;
  playerId: string;
  team: 'player' | 'enemy';
  tick: number;
  publicState: AuthoritativePublicState;
  visibleUnits: AuthoritativeUnitState[];
  deployment?: AuthoritativePlayerInventory;
  reinforcement?: AuthoritativePlayerInventory;
  pausedForReconnect?: boolean;
  deploymentReady?: boolean;
  result?: AuthoritativeMatchResult;
}
