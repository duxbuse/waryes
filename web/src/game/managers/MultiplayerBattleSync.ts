import * as THREE from 'three';
import { GamePhase } from '@shared/core/GamePhase';
import type { AuthoritativeStateSnapshot } from '@shared/multiplayer/AuthoritativeState';
import type { Game } from '../../core/Game';
import {
  type GameCommand,
  CommandType,
  serializeCommand,
  createMoveCommand,
  createAttackCommand,
  createQueueReinforcementCommand,
} from '../multiplayer/CommandProtocol';

/* Both skirmish workers and remote servers provide player-specific snapshots.
 * Only the destination of outgoing commands differs. */
export class MultiplayerBattleSync {
  private localPlayerId = '';
  private localSubmit: ((command: GameCommand) => void) | undefined;
  private latestStateSnapshot: AuthoritativeStateSnapshot | null = null;
  constructor(private readonly game: Game) {}

  disableMultiplayer(): void {
    this.localSubmit = undefined;
    this.localPlayerId = '';
    this.latestStateSnapshot = null;
  }

  /** A network match also has a lobby and reconnection lifecycle. */
  isActive(): boolean {
    return this.isUsingAuthoritativeSync() && !this.localSubmit;
  }

  enableAuthoritativeSync(playerId: string): void {
    this.disableMultiplayer();
    this.localPlayerId = playerId;
    this.game.multiplayerManager.on('state_snapshot', (snapshot: AuthoritativeStateSnapshot) => {
      this.applyStateSnapshot(snapshot);
    });
  }

  enableLocalAuthority(submit: (command: GameCommand) => void): void {
    this.disableMultiplayer();
    this.localSubmit = submit;
    this.localPlayerId = 'player';
  }

  applyStateSnapshot(snapshot: AuthoritativeStateSnapshot): void {
    if (this.localSubmit && snapshot.lobbyCode !== 'local') return;
    if (!this.isUsingAuthoritativeSync() || snapshot.playerId !== this.localPlayerId || snapshot.tick < this.getServerTick()) {
      return;
    }

    const interval = this.latestStateSnapshot && snapshot.publicState.phase === GamePhase.Battle
      ? Math.min(0.1, (snapshot.tick - this.getServerTick()) / 60) : 0;
    this.latestStateSnapshot = snapshot;
    if (snapshot.destroyedBuildingIds) this.game.buildingManager.applyDestroyedBuildings(snapshot.destroyedBuildingIds);
    if (interval > 0) this.game.unitManager.applyAuthoritativeUnits(snapshot.visibleUnits, snapshot.team, this.localPlayerId, interval);
    else this.game.unitManager.applyAuthoritativeUnits(snapshot.visibleUnits, snapshot.team, this.localPlayerId);

    if (snapshot.publicState.phase === GamePhase.Battle && this.game.phase === GamePhase.Setup) {
      this.game.startBattle();
    }

    const inventory = snapshot.deployment ?? snapshot.reinforcement;
    this.game.economyManager?.applyAuthoritativeState?.(
      snapshot.publicState, snapshot.team, inventory?.credits,
    );
    if (inventory) {
      this.game.deploymentManager.applyAuthoritativeInventory(inventory.credits, inventory.remainingByUnitType, inventory.remainingByCard);
    }

    this.game.applyAuthoritativeMatchState(snapshot);
  }

  /**
   * Send a command to the authoritative server.
   * The server's next snapshots provide the resulting visible state.
   */
  sendCommandToAuthServer(cmd: GameCommand): void {
    if (!this.isUsingAuthoritativeSync() || this.game.isPaused) return;

    cmd.playerId = this.localPlayerId;
    if (this.localSubmit) return this.localSubmit(cmd);
    const serialized = serializeCommand(cmd);
    this.game.multiplayerManager.sendGameCommand(serialized);
  }

  /**
   * Check if using server-authoritative sync
   */
  isUsingAuthoritativeSync(): boolean {
    return this.localPlayerId !== '';
  }

  /**
   * Get the current server tick
   */
  getServerTick(): number {
    return this.latestStateSnapshot?.tick ?? 0;
  }

  /**
   * Send move command for units
   */
  sendMoveCommand(
    unitIds: string[], targetX: number, targetZ: number, queue = false,
    type: CommandType.Move | CommandType.FastMove | CommandType.Reverse | CommandType.AttackMove = CommandType.Move,
  ): void {
    if (this.game.isPaused || !this.isUsingAuthoritativeSync()) return;

    const cmd = createMoveCommand(
      this.getServerTick() + 2,
      this.localPlayerId,
      unitIds,
      targetX,
      targetZ,
      queue
    );

    this.sendCommandToAuthServer({ ...cmd, type });
    if (this.game.pathRenderer) {
      const target = new THREE.Vector3(targetX, this.game.getElevationAt(targetX,targetZ), targetZ);
      const kind = type === CommandType.FastMove ? 'fastMove' : type === CommandType.Reverse ? 'reverse' :
        type === CommandType.AttackMove ? 'attackMove' : 'move';
      for (const id of unitIds) {
        const unit = this.game.unitManager.getUnitById(id);
        if (unit) this.game.pathRenderer.updatePathQueue(unit, [{ type: kind, target }], queue);
      }
    }
  }

  /**
   * Send attack command for units
   */
  sendAttackCommand(unitIds: string[], targetUnitId: string, queue: boolean = false): void {
    const cmd = createAttackCommand(
      this.getServerTick() + 2,
      this.localPlayerId,
      unitIds,
      targetUnitId,
      queue
    );

    this.sendCommandToAuthServer(cmd);
  }

  sendMountCommand(unitIds: string[], targetUnitId: string): void {
    this.sendCommandToAuthServer({
      type: CommandType.Mount,
      tick: this.getServerTick() + 2,
      playerId: this.localPlayerId,
      unitIds,
      targetUnitId,
    });
  }

  sendBuildingCommand(
    type: CommandType.Garrison | CommandType.Ungarrison | CommandType.Attack,
    unitIds: string[],
    buildingId?: string,
    queue?: boolean,
  ): void {
    this.sendCommandToAuthServer({
      type, unitIds, tick: this.getServerTick() + 2, playerId: this.localPlayerId,
      ...(buildingId === undefined ? {} : { buildingId }),
      ...(queue === undefined ? {} : { queue }),
    });
  }

  sendUnloadCommand(unitIds: string[]): void {
    this.sendCommandToAuthServer({
      type: CommandType.Unload,
      tick: this.getServerTick() + 2,
      playerId: this.localPlayerId,
      unitIds,
    });
  }

  sendReturnFireOnlyCommand(unitIds: string[], value: boolean): void {
    this.sendCommandToAuthServer({
      type: CommandType.SetReturnFireOnly,
      tick: this.getServerTick() + 2,
      playerId: this.localPlayerId,
      unitIds,
      value,
    });
  }

  /**
   * Send queue reinforcement command
   */
  sendQueueReinforcementCommand(
    entryPointId: string,
    unitType: string,
    targetX?: number,
    targetZ?: number,
    moveType?: 'normal' | 'attack' | 'reverse' | 'fast' | null,
    cardIndex?: number,
  ): void {
    const cmd = createQueueReinforcementCommand(
      this.getServerTick() + 2,
      this.localPlayerId,
      entryPointId,
      unitType,
      targetX,
      targetZ,
      moveType
    );
    if (cardIndex !== undefined) cmd.cardIndex = cardIndex;
    this.sendCommandToAuthServer(cmd);
  }

  getLatestStateSnapshot(): AuthoritativeStateSnapshot | null {
    return this.latestStateSnapshot;
  }
}
