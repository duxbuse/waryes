/**
 * GameSession - Manages the lifecycle of a single multiplayer game.
 *
 * Ties a lobby to an AuthoritativeGame, tracks player connections,
 * and handles the full game lifecycle from deployment to victory.
 */

import { AuthoritativeGame } from './AuthoritativeGame';
import type { GameCommand } from '@shared/multiplayer/CommandProtocol';
import type { DeckData, GameMap } from '@shared/data/types';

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
}

export class GameSession {
  readonly lobbyCode: string;
  readonly mapSeed: number;
  readonly mapSize: 'small' | 'medium' | 'large';
  readonly game: AuthoritativeGame;
  private readonly players: Map<string, SessionPlayer> = new Map();
  private readonly disconnectedPlayers: Set<string> = new Set();
  private readonly startedAt: number;
  private endedAt: number | null = null;
  private _isActive = true;

  /** Callback for when the game ends */
  onGameEnd: ((session: GameSession, winner: 'player' | 'enemy') => void) | null = null;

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
      broadcast: (msg) => this.broadcastToAll(msg),
    });

    // Set up player teams
    for (const player of config.players) {
      this.game.setPlayerTeam(player.id, player.team);
      this.game.registerPlayerEconomy(player.id, player.team);
    }

    console.log(`[GameSession] Created for lobby ${config.lobbyCode} with ${config.players.length} players`);
  }

  /** Initialize with a generated map and start the game */
  startGame(map: GameMap): void {
    this.game.initialize(map);
    this.game.start();
    console.log(`[GameSession] Game started for lobby ${this.lobbyCode}`);
  }

  /** Handle a command from a player */
  handleCommand(playerId: string, command: GameCommand): boolean {
    if (!this._isActive) return false;

    const player = this.players.get(playerId);
    if (!player) {
      console.warn(`[GameSession] Unknown player ${playerId} sent command`);
      return false;
    }

    // Tag command with player ID
    command.playerId = playerId;
    return this.game.receiveCommand(command);
  }

  /** Handle player disconnect */
  handleDisconnect(playerId: string, reconnectWindowSeconds = 30): void {
    const player = this.players.get(playerId);
    if (player) {
      player.connected = false;
      player.lastSeen = Date.now();
      this.disconnectedPlayers.add(playerId);
      console.log(`[GameSession] Player ${player.name} disconnected from ${this.lobbyCode}`);
    }

    if (!this.disconnectedPlayers.size || !this._isActive) {
      return;
    }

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
  handleReconnect(playerId: string, ws: any): boolean {
    const player = this.players.get(playerId);
    if (!player || !this._isActive) return false;

    player.ws = ws;
    player.connected = true;
    player.lastSeen = Date.now();
    this.disconnectedPlayers.delete(playerId);

    // Send a player-specific snapshot for resync
    const snapshot = this.getPlayerStateSnapshot(playerId);
    this.sendToPlayer(playerId, snapshot);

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
    this.endGame(winner);

    return { expired: true, winner };
  }

  /** End the game with a winner */
  endGame(winner: 'player' | 'enemy'): void {
    if (!this._isActive) return;

    this._isActive = false;
    this.endedAt = Date.now();
    this.game.stop();

    this.broadcastToAll({
      type: 'game_event',
      eventType: 'game_ended',
      winner,
      score: this.game.getScore(),
      duration: this.getDuration(),
    });

    this.onGameEnd?.(this, winner);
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

  /** Find the disconnected player that can currently reclaim this session */
  getReconnectablePlayerId(requestedPlayerId?: string | null): string | null {
    if (typeof requestedPlayerId === 'string' && requestedPlayerId.length > 0) {
      const player = this.players.get(requestedPlayerId);
      if (player && !player.connected && this.disconnectedPlayers.has(requestedPlayerId)) {
        return requestedPlayerId;
      }
      return null;
    }

    for (const playerId of this.disconnectedPlayers) {
      const player = this.players.get(playerId);
      if (player && !player.connected) {
        return playerId;
      }
    }

    return null;
  }

  /** Build a player-specific snapshot with hidden enemy state omitted */
  getPlayerStateSnapshot(playerId: string): object {
    const player = this.players.get(playerId);
    const team = player?.team ?? 'player';
    const visibleUnits = this.game.getAllUnits(team)
      .filter((unit) => unit.health > 0)
      .map((unit) => ({
        id: unit.id,
        unitType: unit.unitType,
        team: unit.team,
        ownerId: unit.ownerId,
        x: unit.simPosition.x,
        y: unit.simPosition.y,
        z: unit.simPosition.z,
        health: unit.health,
        morale: unit.morale,
        rotationY: unit.simRotationY,
      }));

    return {
      type: 'state_snapshot',
      playerId,
      team,
      tick: this.game.getTick(),
      publicState: this.game.getPublicMatchState(),
      visibleUnits,
    };
  }

  // ─── Communication ────────────────────────────────────────────

  private broadcastToAll(message: object): void {
    const data = JSON.stringify(message);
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
