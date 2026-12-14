/**
 * @stellar-siege/shared - Shared game logic package
 *
 * Pure game logic, data types, and utilities used by both
 * the web client and the authoritative game server.
 */

// Core
export { GamePhase } from './core/GamePhase';
export type { SimGameContext } from './core/SimGameContext';

// Data types (re-export everything from types)
export * from './data/types';
export {
  FACTIONS,
  DIVISIONS,
  UNITS,
  WEAPONS,
  getDivisionById,
  getDivisionsByFaction,
  getFactionById,
  getUnitById,
  getUnitsByCategory,
  getUnitsByFaction,
  getWeaponById,
} from './data/gameData';
export {
  STARTER_DECKS,
  getStarterDecksByFaction,
  getStarterDeckById,
  getStarterDeckByDivision,
} from './data/starterDecks';
export { BIOME_CONFIGS, selectBiomeFromSeed } from './data/biomeConfigs';

// Multiplayer protocol
export {
  CommandType,
  serializeCommand,
  deserializeCommand,
  serializeCommands,
  deserializeCommands,
  createMoveCommand,
  createAttackCommand,
  createQueueReinforcementCommand,
  isValidCommand,
} from './multiplayer/CommandProtocol';
export type { GameCommand } from './multiplayer/CommandProtocol';
export {
  computeGameStateChecksum,
  computePositionChecksum,
  compareChecksums,
  formatChecksum,
} from './multiplayer/StateChecksum';
export type { ChecksumUnit } from './multiplayer/StateChecksum';

// Simulation
export { AuthoritativeGame } from './simulation/AuthoritativeGame';
export type {
  AuthoritativeGameConfig, AuthoritativeGameMessage, SimulationData, SimulationEvent, SimulationImpact,
} from './simulation/AuthoritativeGame';
export { SkirmishSimulation } from './simulation/SkirmishSimulation';
export type { BattleEvent, BattleFrame, Commander, SkirmishSetup } from './simulation/SkirmishSimulation';
export { playerSnapshot } from './simulation/playerSnapshot';
export { getMatchRules, MatchClock, MATCH_MODES, objectiveReward, paysOut, reinforcementCost } from './simulation/MatchRules';
export type { MatchRules } from './simulation/MatchRules';
export { SimUnit, UnitCommand } from './simulation/SimUnit';
export type { SimUnitConfig, SimCommandData, SimUnitEvent } from './simulation/SimUnit';
export { SimUnitOwnershipManager } from './simulation/SimUnitOwnershipManager';
export { SimEconomyManager, countUnitsInZone } from './simulation/SimEconomyManager';
export type { TeamScore, ZoneCaptureEvent, ZonePresence, CountUnitsInZoneFn } from './simulation/SimEconomyManager';
export { SimSmokeManager } from './simulation/SimSmokeManager';
export type { SimSmokeCloud, SmokeEvent, SmokeType } from './simulation/SimSmokeManager';
export { SimTransportManager } from './simulation/SimTransportManager';
export type { TransportEvent } from './simulation/SimTransportManager';
export { SimBuildingManager } from './simulation/SimBuildingManager';
export type { BuildingEvent } from './simulation/SimBuildingManager';
export { calculateHitChance, calculateKineticScale, resolveDamage } from './simulation/CombatMath';
export type { DamageResult, DamageResolutionInput, HitChanceInput, KineticScaleInput } from './simulation/CombatMath';
export {
  resolveCombatAttack,
  resolveCombatImpact,
  resolveCombatLaunch,
} from './simulation/CombatResolution';
export type {
  CombatAttackInput,
  CombatAttackResult,
  CombatArmorProfile,
  CombatImpactInput,
  CombatImpactResult,
  CombatLaunchInput,
  CombatLaunchResult,
  CombatPosition,
  CombatRng,
} from './simulation/CombatResolution';
export { findGridPath, gridToWorld, worldToGrid } from './simulation/GridPathfinding';
export type { GridCoordinate, GridPathSearchOptions } from './simulation/GridPathfinding';

// Utils
export {
  DeterministicRNG,
  gameRNG,
  setGameSeed,
  getGameRNGState,
} from './utils/DeterministicRNG';
export { VectorPool } from './utils/VectorPool';
export { SpatialHashGrid } from './utils/SpatialHashGrid';
export { QuaternionPool } from './utils/QuaternionPool';
