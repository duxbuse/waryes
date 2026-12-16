import type { GamePhase } from '../core/GamePhase';

export interface AuthoritativeCaptureZoneState {
  id: string;
  owner: 'neutral' | 'player' | 'enemy';
  captureProgress: number;
  capturingTeam?: 'player' | 'enemy';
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
  overtime?: boolean;
  incomeProgress?: number;
  relay?: import('../simulation/LostTransmission').RelayState;
}

// Visible pose only. Never send target identities or positions through fog of war.
export interface AimPose {
  yaw: number;
  from: number;
  pitch: number;
  elapsed: number;
}

export interface ShotPose {
  tick: number;
  slot: number;
  yaw: number;
  pitch: number;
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
  aim?: AimPose;
  shots?: ShotPose[];
  fireTick?: number;
  health: number;
  morale: number;
  veterancy?: number;
  isRouting?: boolean;
  returnFireOnly?: boolean;
  passengerCount?: number;
  passengerTypes?: string[];
  returning?: boolean;
  resupplying?: boolean;
  garrisonedBuildingId?: string;
  garrisonIntegrity?: number;
}

export interface AuthoritativePlayerInventory {
  credits: number;
  remainingByCard?: number[];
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
  destroyedBuildingIds?: string[];
  deployment?: AuthoritativePlayerInventory;
  reinforcement?: AuthoritativePlayerInventory;
  pausedForReconnect?: boolean;
  deploymentReady?: boolean;
  result?: AuthoritativeMatchResult;
}
