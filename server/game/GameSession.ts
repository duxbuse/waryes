/**
 * GameSession - Manages the lifecycle of a single multiplayer game.
 *
 * Ties a lobby to an AuthoritativeGame, tracks player connections,
 * and handles the full game lifecycle from deployment to victory.
 */

import { AuthoritativeGame, serializeUnitState, type AuthoritativeGameMessage } from './AuthoritativeGame';
import { GamePhase } from '@shared/core/GamePhase';
import type { DeckData, GameMap } from '@shared/data/types';
import { CommandType, type GameCommand } from '@shared/multiplayer/CommandProtocol';
import type {
  AuthoritativeMatchResult,
  AuthoritativePublicState,
  AuthoritativeStateSnapshot,
  AuthoritativeUnitDestroyed,
} from '@shared/multiplayer/AuthoritativeState';

const SNAPSHOT_INTERVAL_TICKS = 6;

export interface SessionPlayer {
  id: string;
  name: string;
  team: 'player' | 'enemy';
  deckId: string | null;
  deck: DeckData;
  ws: any; // WebSocket connection
  connected: boolean;
  lastSeen: number;
}

export interface GameSessionConfig {
  lobbyCode: string;
  mapSeed: number;
  mapSize: 'small' | 'medium' | 'large';
  players: SessionPlayer[];
  victoryPoints?: number;
  battleTimeLimitSeconds?: number;
}

export class GameSession {
  readonly lobbyCode: string;
  readonly mapSeed: number;
  readonly mapSize: 'small' | 'medium' | 'large';
  readonly game: AuthoritativeGame;
  private readonly players: Map<string, SessionPlayer> = new Map();
  private readonly disconnectedPlayers: Set<string> = new Set();
  private readonly deploymentReadyPlayers = new Set<string>();
  private readonly startedAt: number;
  private endedAt: number | null = null;
  private result: AuthoritativeMatchResult | null = null;
  private _isActive = true;
  private live = false;

  /** Callback for when the game ends */
  onGameEnd: ((session: GameSession, result: AuthoritativeMatchResult) => void) | null = null;

  constructor(config: GameSessionConfig) {
    this.lobbyCode = config.lobbyCode;
    this.mapSeed = config.mapSeed;
    this.mapSize = config.mapSize;
    this.startedAt = Date.now();

    // Register players
    for (const player of config.players) {
      this.players.set(player.id, player);
    }

    // Create authoritative game
    this.game = new AuthoritativeGame({
      mapSeed: config.mapSeed,
      mapSize: config.mapSize,
      broadcast: (message) => this.broadcastSimulationMessage(message),
      victoryPoints: config.victoryPoints,
      battleTimeLimitSeconds: config.battleTimeLimitSeconds,
    });

    // Set up player teams
    for (const player of config.players) {
      this.game.setPlayerTeam(player.id, player.team);
      this.game.registerPlayerEconomy(player.id, player.team);
      this.game.registerPlayerDeck(player.id, player.deck);
    }

    console.log(`[GameSession] Created for lobby ${config.lobbyCode} with ${config.players.length} players`);
  }

  /** Initialize with a generated map and start the game */
  startGame(map: GameMap): void {
    this.live = true;
    this.game.initialize(map, { liveMatch: true });
    this.broadcastPlayerSnapshots();
    this.game.start();
    console.log(`[GameSession] Game started for lobby ${this.lobbyCode}`);
  }

  /** Handle a command from a player */
  handleCommand(playerId: string, command: GameCommand): boolean {
    if (!this._isActive || (this.live && this.disconnectedPlayers.size > 0)) return false;

    const player = this.players.get(playerId);
    if (!player) {
      console.warn(`[GameSession] Unknown player ${playerId} sent command`);
      return false;
    }

    // Tag command with player ID
    command.playerId = playerId;
    return this.game.receiveCommand(command);
  }

  markDeploymentReady(playerId: string): boolean {
    if (!this._isActive || this.disconnectedPlayers.size > 0 ||
        this.game.getPhase() !== GamePhase.Setup || !this.players.get(playerId)?.connected) {
      return false;
    }
    this.deploymentReadyPlayers.add(playerId);
    if (this.deploymentReadyPlayers.size === this.players.size) this.game.finishDeployment();
    return true;
  }

  /** Handle player disconnect */
  handleDisconnect(playerId: string, reconnectWindowSeconds = 30): void {
    const player = this.players.get(playerId);
    if (!player || !this._isActive || this.disconnectedPlayers.has(playerId)) return;

    player.connected = false;
    player.lastSeen = Date.now();
    this.disconnectedPlayers.add(playerId);
    console.log(`[GameSession] Player ${player.name} disconnected from ${this.lobbyCode}`);
    if (this.disconnectedPlayers.size === 1) {
      this.game.stop();
      this.broadcastToAll({
        type: 'game_event',
        eventType: 'pause_for_reconnect',
        playerId,
        reconnectWindow: reconnectWindowSeconds,
        publicState: this.game.getPublicMatchState(),
      });
    }
  }

  /** Handle player reconnect */
  handleReconnect(
    playerId: string,
    ws: any,
    sendAccepted?: (snapshot: AuthoritativeStateSnapshot) => void,
  ): boolean {
    const player = this.players.get(playerId);
    if (!player || !this._isActive || !this.disconnectedPlayers.has(playerId)) return false;

    const previousSocket = player.ws;
    player.ws = ws;
    player.connected = true;
    this.disconnectedPlayers.delete(playerId);

    // Send the resumption state before emitting any events or restarting ticks.
    const snapshot = this.getPlayerStateSnapshot(playerId);
    try {
      if (sendAccepted) sendAccepted(snapshot);
      else ws.send(JSON.stringify(snapshot));
    } catch {
      player.ws = previousSocket;
      player.connected = false;
      this.disconnectedPlayers.add(playerId);
      return false;
    }
    player.lastSeen = Date.now();

    if (this.disconnectedPlayers.size === 0) {
      this.game.start();
      this.broadcastToAll({
        type: 'game_event',
        eventType: 'reconnect_resumed',
        playerId,
        publicState: this.game.getPublicMatchState(),
      });
    }

    console.log(`[GameSession] Player ${player.name} reconnected to ${this.lobbyCode}`);
    return true;
  }

  /** Handle a reconnect window expiring for a player that has not returned */
  handleReconnectWindowExpired(playerId: string): { expired: boolean; winner?: 'player' | 'enemy' } {
    const player = this.players.get(playerId);
    if (!player || player.connected || !this._isActive) {
      return { expired: false };
    }

    this.disconnectedPlayers.delete(playerId);
    this.broadcastToAll({
      type: 'game_event',
      eventType: 'reconnect_window_expired',
      playerId,
      publicState: this.game.getPublicMatchState(),
    });

    const winner = player.team === 'player' ? 'enemy' : 'player';
    this.endGame(winner, 'disconnect');

    return { expired: true, winner };
  }

  forfeit(playerId: string): boolean {
    const player = this.players.get(playerId);
    if (!this.live || !this._isActive || !player?.connected) return false;
    this.endGame(player.team === 'player' ? 'enemy' : 'player', 'forfeit');
    return true;
  }

  /** End the game with a winner */
  endGame(winner: AuthoritativeMatchResult['winner'], reason: AuthoritativeMatchResult['reason'] = 'score'): void {
    if (!this._isActive) return;

    this._isActive = false;
    this.endedAt = Date.now();
    this.game.finishMatch(winner);

    const result: AuthoritativeMatchResult = {
      winner,
      score: this.game.getScore(),
      duration: this.getDuration(),
      reason,
    };
    this.result = result;
    if (this.live) this.broadcastPlayerSnapshots();
    this.broadcastToAll({
      type: 'game_event',
      eventType: reason === 'score' ? 'victory' : 'game_ended',
      ...result,
    });

    this.onGameEnd?.(this, result);
    console.log(`[GameSession] Game ended for ${this.lobbyCode}. Winner: ${winner}`);
  }

  /** Get game duration in seconds */
  getDuration(): number {
    const end = this.endedAt ?? Date.now();
    return Math.round((end - this.startedAt) / 1000);
  }

  /** Check if the session is still active */
  get isActive(): boolean {
    return this._isActive;
  }

  /** Get all players in this session */
  getPlayers(): SessionPlayer[] {
    return Array.from(this.players.values());
  }

  /** Get the validated match setup used to start this session */
  getMatchSetup(): {
    lobbyCode: string;
    mapSeed: number;
    mapSize: 'small' | 'medium' | 'large';
    players: Array<{
      id: string;
      name: string;
      team: 'player' | 'enemy';
      deckId: string | null;
      deck: DeckData;
    }>;
  } {
    return {
      lobbyCode: this.lobbyCode,
      mapSeed: this.mapSeed,
      mapSize: this.mapSize,
      players: this.getPlayers().map((player) => ({
        id: player.id,
        name: player.name,
        team: player.team,
        deckId: player.deckId,
        deck: player.deck,
      })),
    };
  }

  /** Derive deployment and reinforcement unit availability from the selected decks */
  getDeckLoadouts(): Array<{
    playerId: string;
    deploymentUnits: Array<{ unitId: string; quantity: number }>;
    reinforcementUnits: Array<{ unitId: string; quantity: number }>;
  }> {
    return this.getPlayers().map((player) => {
      const deploymentUnits = player.deck.units.map((unit) => ({
        unitId: unit.unitId,
        quantity: unit.quantity,
      }));

      return {
        playerId: player.id,
        deploymentUnits,
        reinforcementUnits: [...deploymentUnits],
      };
    });
  }

  /** Get player by ID */
  getPlayer(playerId: string): SessionPlayer | undefined {
    return this.players.get(playerId);
  }

  /** Build a player-specific snapshot with hidden enemy state omitted */
  getPlayerStateSnapshot(
    playerId: string,
    publicState: AuthoritativePublicState = this.game.getPublicMatchState(),
  ): AuthoritativeStateSnapshot {
    const player = this.players.get(playerId);
    const team = player?.team ?? 'player';
    const friendlyUnits = player ? this.game.getAllUnits(team).filter((unit) => unit.health > 0 && !unit.isMounted) : [];
    const visibleUnits = friendlyUnits.map((unit) => {
      const state = serializeUnitState(unit);
      if (unit.transportCapacity > 0) state.passengerCount = this.game.getPassengerCount(unit);
      if (unit.returnFireOnly) state.returnFireOnly = true;
      return state;
    });

    if (player && publicState.phase !== GamePhase.Setup) {
      for (const unit of this.game.getVisibleEnemyUnits(team)) visibleUnits.push(serializeUnitState(unit));
    }

    const snapshot: AuthoritativeStateSnapshot = {
      type: 'state_snapshot',
      lobbyCode: this.lobbyCode,
      playerId,
      team,
      tick: publicState.tick,
      publicState,
      visibleUnits,
      pausedForReconnect: this._isActive && this.disconnectedPlayers.size > 0,
    };
    if (publicState.phase === GamePhase.Setup) {
      snapshot.deployment = this.game.getPlayerInventory(playerId);
      snapshot.deploymentReady = this.deploymentReadyPlayers.has(playerId);
    }
    if (publicState.phase === GamePhase.Battle) snapshot.reinforcement = this.game.getPlayerInventory(playerId);
    if (this.result) snapshot.result = this.result;
    return snapshot;
  }

  // ─── Communication ────────────────────────────────────────────

  private broadcastSimulationMessage(message: AuthoritativeGameMessage): void {
    if (this.live && message.type === 'game_event') {
      this.endGame(message.winner, message.eventType === 'victory' ? 'score' : 'time_limit');
      return;
    }
    if (!this.live || message.type !== 'tick_update') {
      this.broadcastToAll(message);
      return;
    }

    const destructionViewers = new Set<string>();
    for (const { team, visibleToOpponent, ...unit } of message.destroyedUnits ?? []) {
      const event: AuthoritativeUnitDestroyed = {
        type: 'game_event',
        eventType: 'unit_destroyed',
        lobbyCode: this.lobbyCode,
        tick: message.tick,
        ...unit,
      };
      for (const player of this.players.values()) {
        if (player.team === team || visibleToOpponent) {
          this.sendToPlayer(player.id, event);
          destructionViewers.add(player.id);
        }
      }
    }

    // Confirmed orders and checksums from the full simulation can expose hidden units.
    if (message.tick % SNAPSHOT_INTERVAL_TICKS === 0 || message.reinforcementArrived ||
        message.commands.some((command) => command.type === CommandType.SpawnUnit || command.type === CommandType.QueueReinforcement)) {
      this.broadcastPlayerSnapshots(message.publicState);
    } else {
      for (const playerId of destructionViewers) {
        this.sendToPlayer(playerId, this.getPlayerStateSnapshot(playerId, message.publicState));
      }
    }
  }

  private broadcastPlayerSnapshots(publicState = this.game.getPublicMatchState()): void {
    for (const player of this.players.values()) {
      if (player.connected && player.ws) this.sendToPlayer(player.id, this.getPlayerStateSnapshot(player.id, publicState));
    }
  }

  private broadcastToAll(message: object): void {
    const data = JSON.stringify(this.live ? { ...message, lobbyCode: this.lobbyCode } : message);
    for (const player of this.players.values()) {
      if (player.connected && player.ws) {
        try {
          player.ws.send(data);
        } catch (e) {
          console.warn(`[GameSession] Failed to send to ${player.name}:`, e);
          player.connected = false;
        }
      }
    }
  }

  private sendToPlayer(playerId: string, message: object): void {
    const player = this.players.get(playerId);
    if (player?.connected && player.ws) {
      try {
        player.ws.send(JSON.stringify(message));
      } catch (e) {
        console.warn(`[GameSession] Failed to send to ${player.name}:`, e);
        player.connected = false;
      }
    }
  }

  /** Clean up */
  dispose(): void {
    this.game.dispose();
    this.players.clear();
  }
}
