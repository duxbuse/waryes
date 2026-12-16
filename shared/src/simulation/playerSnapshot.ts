import { GamePhase } from '../core/GamePhase';
import type { AuthoritativeStateSnapshot } from '../multiplayer/AuthoritativeState';
import type { AuthoritativeGame } from './AuthoritativeGame';

/** This is the only view of the match a player should receive. */
export function playerSnapshot(
  game: AuthoritativeGame,
  lobbyCode: string,
  playerId: string,
  team: 'player' | 'enemy' | undefined,
  publicState = game.getPublicMatchState(),
): AuthoritativeStateSnapshot {
  const visibleUnits = team
    ? game
        .getAllUnits(team)
        .filter((u) => u.health > 0 && !u.isMounted)
        .map((unit) => {
          const state = game.serializeUnitState(unit);
          if (unit.transportCapacity > 0) {
            if (game.isReturning(unit)) state.returning = true;
            state.passengerCount = game.getPassengerCount(unit);
            if (state.passengerCount && unit.ownerId === playerId) state.passengerTypes = game.getPassengerTypes(unit);
          }
          if (unit.resupplying) state.resupplying = true;
          if (unit.returnFireOnly) state.returnFireOnly = true;
          return state;
        })
    : [];
  if (team && publicState.phase !== GamePhase.Setup) {
    for (const unit of game.getVisibleEnemyUnits(team)) visibleUnits.push(game.serializeUnitState(unit));
  }
  const snapshot: AuthoritativeStateSnapshot = {
    type: 'state_snapshot',
    lobbyCode,
    playerId,
    team: team ?? 'player',
    tick: publicState.tick,
    publicState,
    visibleUnits,
  };
  const destroyed = game.getDestroyedBuildingIds();
  if (destroyed.length) snapshot.destroyedBuildingIds = [...destroyed];
  if (publicState.phase === GamePhase.Setup) snapshot.deployment = game.getPlayerInventory(playerId);
  if (publicState.phase === GamePhase.Battle) snapshot.reinforcement = game.getPlayerInventory(playerId);
  return snapshot;
}
