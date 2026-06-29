/**
 * Multiplayer WebSocket Server for Stellar Siege
 *
 * Handles:
 * - Lobby creation and management
 * - Game code generation (XXXX-NNNN format)
 * - Player connections and state sync
 * - Game state synchronization during battle
 * - Reconnection support (30 second window)
 */

import { RateLimiter } from './RateLimiter';
import { GameSessionManager } from './game/GameSessionManager';
import { loadGameData } from './game/ServerDataLoader';
import type { DeckData, GameMap } from '@shared/data/types';
import { logger } from './logger';
import { RedisCoordinator } from './RedisCoordinator';
import { verifyToken } from './auth/jwt';
import { MapGenerator } from '../web/src/game/map/MapGenerator';
import { deckService } from './services/DeckService';
import { servePublicAsset } from './webHosting';

interface WsData {
  connectionId: string;
  playerId: string | null;
  username: string | null;
  wsPlayerId?: string | null;
  wsUsername?: string | null;
}

interface Player {
  id: string;
  name: string;
  team: 'team1' | 'team2' | 'spectator';
  deckId: string | null;
  isReady: boolean;
  isHost: boolean;
  connectionId: string;
  lastSeen: number;
  connected: boolean;
}

interface GameLobby {
  code: string;
  hostId: string;
  players: Map<string, Player>;
  maxPlayers: number;
  mapSize: 'small' | 'medium' | 'large';
  mapSeed: number;
  status: 'waiting' | 'in_progress' | 'finished';
  createdAt: number;
}

interface StartLobbyPlayer {
  id: string;
  name: string;
  team: 'player' | 'enemy';
  deckId: string | null;
}

export interface MultiplayerServerOptions {
  startCleanupTask?: boolean;
  reconnectWindowMs?: number;
  resolveDeck?: (playerId: string, deckId: string) => Promise<DeckData | null> | DeckData | null;
}

export class MultiplayerServer {
  readonly lobbies: Map<string, GameLobby> = new Map();
  private playerConnections: Map<string, any> = new Map(); // connectionId -> ws
  private reconnectWindows: Map<string, NodeJS.Timeout> = new Map();
  private cleanupInterval: ReturnType<typeof setInterval> | null = null;
  private readonly reconnectWindowMs: number;

  // Authoritative game sessions
  readonly sessionManager = new GameSessionManager();

  // Redis-based coordination for horizontal scaling
  readonly coordinator: RedisCoordinator;
  private readonly resolveDeck: (playerId: string, deckId: string) => Promise<DeckData | null>;

  // Rate limiters for different message types
  private rateLimitGameCommand: RateLimiter;
  private rateLimitUpdateState: RateLimiter;
  private rateLimitLobbyActions: RateLimiter;
  private rateLimitHostActions: RateLimiter;

  constructor(options: MultiplayerServerOptions = {}) {
    // Initialize rate limiters with different limits per message type
    this.rateLimitGameCommand = new RateLimiter(60, 60000); // 60 commands per minute
    this.rateLimitUpdateState = new RateLimiter(30, 60000); // 30 updates per minute
    this.rateLimitLobbyActions = new RateLimiter(10, 60000); // 10 lobby actions per minute
    this.rateLimitHostActions = new RateLimiter(5, 60000); // 5 host actions per minute

    const maxGames = parseInt(process.env['MAX_CONCURRENT_GAMES'] ?? '20', 10);
    this.reconnectWindowMs = options.reconnectWindowMs ?? 30000;
    this.coordinator = new RedisCoordinator(parseInt(process.env['PORT'] ?? '3001', 10), maxGames);
    this.resolveDeck = async (playerId: string, deckId: string) => {
      if (options.resolveDeck) {
        const deck = await options.resolveDeck(playerId, deckId);
        return deck ? this.normalizeDeckData(deck) : null;
      }

      const result = await deckService.getDeck(deckId, playerId);
      return result.deck ? this.normalizeDeckData(result.deck) : null;
    };

    if (options.startCleanupTask ?? true) {
      this.startCleanupTask();
    }
  }

  /**
   * Generate a unique game code in XXXX-NNNN format
   */
  generateGameCode(): string {
    const letters = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ';
    const numbers = '0123456789';

    let code: string;
    do {
      const letterPart = Array.from({ length: 4 }, () =>
        letters[Math.floor(Math.random() * letters.length)]
      ).join('');

      const numberPart = Array.from({ length: 4 }, () =>
        numbers[Math.floor(Math.random() * numbers.length)]
      ).join('');

      code = `${letterPart}-${numberPart}`;
    } while (this.lobbies.has(code));

    return code;
  }

  /**
   * Create a new game lobby
   */
  createLobby(
    hostId: string,
    hostName: string,
    mapSize: 'small' | 'medium' | 'large',
    connectionId?: string,
    deckId?: string | null,
  ): { success: boolean; error?: string; lobby?: GameLobby } {
    // Validate player name
    const validation = this.validatePlayerName(hostName);
    if (!validation.valid) {
      return { success: false, error: `Invalid player name: ${validation.error}` };
    }

    const code = this.generateGameCode();
    const lobbyConnectionId = connectionId ?? this.getConnectionIdForPlayer(hostId);

    const lobby: GameLobby = {
      code,
      hostId,
      players: new Map(),
      maxPlayers: 10, // 5v5
      mapSize,
      mapSeed: Math.floor(Math.random() * 1000000),
      status: 'waiting',
      createdAt: Date.now(),
    };

    const hostPlayer: Player = {
      id: hostId,
      name: hostName,
      team: 'team1',
      deckId: typeof deckId === 'string' && deckId.trim().length > 0 ? deckId : null,
      isReady: false,
      isHost: true,
      connectionId: lobbyConnectionId,
      lastSeen: Date.now(),
      connected: true,
    };

    lobby.players.set(hostId, hostPlayer);
    this.lobbies.set(code, lobby);

    console.log(`[Lobby Created] ${code} by ${hostName}`);
    return { success: true, lobby };
  }

  /**
   * Join an existing lobby
   */
  joinLobby(code: string, playerId: string, playerName: string, connectionId?: string): { success: boolean; error?: string; lobby?: GameLobby } {
    // Validate player name
    const validation = this.validatePlayerName(playerName);
    if (!validation.valid) {
      return { success: false, error: `Invalid player name: ${validation.error}` };
    }

    const lobby = this.lobbies.get(code);

    if (!lobby) {
      return { success: false, error: 'Lobby not found' };
    }

    if (lobby.status !== 'waiting') {
      return { success: false, error: 'Game already in progress' };
    }

    if (lobby.players.size >= lobby.maxPlayers) {
      return { success: false, error: 'Lobby is full' };
    }

    const lobbyConnectionId = connectionId ?? this.getConnectionIdForPlayer(playerId);

    const player: Player = {
      id: playerId,
      name: playerName,
      team: 'team1', // Default team, can be changed in lobby
      deckId: null,
      isReady: false,
      isHost: false,
      connectionId: lobbyConnectionId,
      lastSeen: Date.now(),
      connected: true,
    };

    lobby.players.set(playerId, player);

    console.log(`[Player Joined] ${playerName} joined ${code}`);
    this.broadcastToLobby(code, {
      type: 'player_joined',
      player: this.serializePlayer(player),
    });

    return { success: true, lobby };
  }

  /**
   * Leave a lobby
   */
  leaveLobby(code: string, playerId: string): void {
    const lobby = this.lobbies.get(code);
    if (!lobby) return;

    const leavingPlayer = lobby.players.get(playerId);
    if (leavingPlayer) {
      this.broadcastToLobby(code, {
        type: 'player_left',
        playerId,
      });
    }

    lobby.players.delete(playerId);

    // If host left, assign new host or close lobby
    if (lobby.hostId === playerId) {
      const remainingPlayers = Array.from(lobby.players.values());
      if (remainingPlayers.length > 0) {
        const newHost = remainingPlayers[0]!;
        lobby.hostId = newHost.id;
        newHost.isHost = true;
        console.log(`[Host Changed] ${newHost.name} is new host of ${code}`);
      } else {
        // No players left, close lobby and destroy game session
        this.lobbies.delete(code);
        this.sessionManager.destroySession(code);
        console.log(`[Lobby Closed] ${code} - no players remaining`);
        return;
      }
    }

    this.broadcastToLobby(code, {
      type: 'player_left',
      playerId,
    });
  }

  /**
   * Update player state in lobby
   */
  updatePlayerState(code: string, playerId: string, updates: Partial<Pick<Player, 'team' | 'deckId' | 'isReady'>>): void {
    const lobby = this.lobbies.get(code);
    if (!lobby) return;

    const player = lobby.players.get(playerId);
    if (!player) return;

    // Only update allowed fields (prevent prototype pollution / privilege escalation)
    if (updates.team !== undefined && (updates.team === 'team1' || updates.team === 'team2' || updates.team === 'spectator')) {
      player.team = updates.team;
    }
    if (updates.deckId !== undefined) {
      player.deckId = typeof updates.deckId === 'string' ? updates.deckId : null;
    }
    if (updates.isReady !== undefined && typeof updates.isReady === 'boolean') {
      player.isReady = updates.isReady;
    }
    player.lastSeen = Date.now();

    this.broadcastToLobby(code, {
      type: 'player_updated',
      playerId,
      updates,
    });
  }

  /**
   * Kick a player (host only)
   */
  kickPlayer(code: string, hostId: string, targetPlayerId: string): { success: boolean; error?: string } {
    const lobby = this.lobbies.get(code);
    if (!lobby) return { success: false, error: 'Lobby not found' };
    if (lobby.hostId !== hostId) return { success: false, error: 'Only host can kick players' };
    if (targetPlayerId === hostId) return { success: false, error: 'Cannot kick yourself' };

    this.leaveLobby(code, targetPlayerId);

    // Notify kicked player
    const ws = this.getConnectionForPlayer(targetPlayerId);
    if (ws) {
      ws.send(JSON.stringify({ type: 'kicked' }));
    }

    return { success: true };
  }

  /**
   * Start the game (host only)
   */
  async startGame(code: string, hostId: string, deckId?: string | null): Promise<{ success: boolean; error?: string }> {
    const lobby = this.lobbies.get(code);
    if (!lobby) return { success: false, error: 'Lobby not found' };
    if (lobby.hostId !== hostId) return { success: false, error: 'Only host can start game' };

    if (deckId !== undefined) {
      const hostPlayer = lobby.players.get(hostId);
      const selectedDeckId = hostPlayer?.deckId ?? null;
      if (typeof deckId === 'string' && deckId.trim().length > 0 && deckId !== selectedDeckId) {
        return { success: false, error: 'Start game deck selection does not match lobby state' };
      }
    }

    const validation = this.validateStartGameLobby(lobby);
    if (!validation.valid || !validation.sessionPlayers) {
      return { success: false, error: validation.error ?? 'Lobby is not ready to start' };
    }

    // Check server capacity
    if (!this.sessionManager.hasCapacity()) {
      return { success: false, error: 'Server is at maximum game capacity' };
    }

    lobby.status = 'in_progress';
    const resolvedPlayers = await Promise.all(validation.sessionPlayers.map(async (player) => {
      if (!player.deckId) {
        return { error: `Player ${player.name} has no selected deck` } as const;
      }

      const deck = await this.resolveDeck(player.id, player.deckId);
      if (!deck) {
        return { error: `Failed to load selected deck for ${player.name}` } as const;
      }

      return {
        ...player,
        ws: this.playerConnections.get(lobby.players.get(player.id)?.connectionId ?? ''),
        connected: true,
        lastSeen: Date.now(),
        deck,
      };
    }));

    const unresolvedPlayer = resolvedPlayers.find((entry) => 'error' in entry) as { error: string } | undefined;
    if (unresolvedPlayer) {
      lobby.status = 'waiting';
      return { success: false, error: unresolvedPlayer.error };
    }

    const sessionPlayers = resolvedPlayers as Array<StartLobbyPlayer & { ws: any; connected: boolean; lastSeen: number; deck: DeckData }>;
    const map = this.createMatchMap(lobby.mapSeed, lobby.mapSize);

    const session = this.sessionManager.createSession({
      lobbyCode: code,
      mapSeed: lobby.mapSeed,
      mapSize: lobby.mapSize,
      players: sessionPlayers,
    });

    if (!session) {
      lobby.status = 'waiting';
      return { success: false, error: 'Failed to create game session' };
    }

    this.broadcastToLobby(code, {
      type: 'game_starting',
      mapSeed: lobby.mapSeed,
      mapSize: lobby.mapSize,
      lobbyCode: code,
      session: session.getMatchSetup(),
      loadouts: session.getDeckLoadouts(),
    });

    session.startGame(map);

    console.log(`[Game Started] ${code} (authoritative session running)`);
    return { success: true };
  }

  /**
   * Get all open lobbies
   */
  getOpenLobbies(): any[] {
    return Array.from(this.lobbies.values())
      .filter(lobby => lobby.status === 'waiting')
      .map(lobby => ({
        code: lobby.code,
        host: Array.from(lobby.players.values()).find(p => p.isHost)?.name || 'Unknown',
        mapSize: lobby.mapSize,
        playerCount: lobby.players.size,
        maxPlayers: lobby.maxPlayers,
        status: lobby.status,
      }));
  }

  /**
   * Handle player disconnect with reconnection window
   */
  handleDisconnect(playerId: string): void {
    console.log(`[Disconnect] Player ${playerId}`);

    // Find lobbies this player is in
    for (const [code, lobby] of this.lobbies) {
      const player = lobby.players.get(playerId);
      if (!player) continue;

      // Notify game session of disconnect
      const session = this.sessionManager.getSession(code);
      if (session) {
        session.handleDisconnect(playerId, Math.ceil(this.reconnectWindowMs / 1000));
      }

      // Start reconnection window
      const timeoutId = setTimeout(() => {
        console.log(`[Timeout] Player ${playerId} did not reconnect to ${code}`);

        if (lobby.status === 'in_progress') {
          const reconnectSession = this.sessionManager.getSession(code);
          const expired = reconnectSession?.handleReconnectWindowExpired(playerId);
          if (!expired?.expired) {
            this.broadcastToLobby(code, {
              type: 'player_disconnected',
              playerId,
              reconnectWindowExpired: true,
            });
          }
        } else {
          // Remove from lobby
          this.leaveLobby(code, playerId);
        }

        this.reconnectWindows.delete(playerId);
      }, this.reconnectWindowMs);

      this.reconnectWindows.set(playerId, timeoutId);

      this.broadcastToLobby(code, {
        type: 'player_disconnected',
        playerId,
        reconnectWindow: 30,
      });
    }
  }

  /**
   * Handle player reconnection
   */
  handleReconnect(code: string, connectionId: string, playerId?: string | null): { success: boolean; error?: string } {
    const lobby = this.lobbies.get(code);
    if (!lobby) {
      return { success: false, error: 'Lobby not found for reconnect' };
    }

    const session = this.sessionManager.getSession(code);
    const resolvedPlayerId = session?.getReconnectablePlayerId(playerId)
      ?? this.resolveReconnectPlayerId(lobby, playerId);
    if (!resolvedPlayerId) {
      return { success: false, error: 'Reconnect window has expired' };
    }

    const player = lobby.players.get(resolvedPlayerId);
    if (!player) {
      return { success: false, error: 'Player not found in lobby' };
    }

    const timeout = this.reconnectWindows.get(resolvedPlayerId);
    if (timeout) {
      clearTimeout(timeout);
      this.reconnectWindows.delete(resolvedPlayerId);
      console.log(`[Reconnect] Player ${resolvedPlayerId} reconnected`);
    } else if (!player.connected) {
      return { success: false, error: 'Reconnect window has expired' };
    }

    const ws = this.playerConnections.get(connectionId);
    if (session && ws && !session.handleReconnect(resolvedPlayerId, ws)) {
      return { success: false, error: 'Reconnect window has expired' };
    }

    player.connectionId = connectionId;
    player.lastSeen = Date.now();
    player.connected = true;

    this.broadcastToLobby(code, {
      type: 'player_reconnected',
      playerId: resolvedPlayerId,
    });

    return { success: true };
  }

  /**
   * Broadcast game state update during battle
   */
  broadcastGameState(code: string, state: any): void {
    this.broadcastToLobby(code, {
      type: 'game_state',
      state,
    });
  }

  /**
   * Handle incoming game command and broadcast to all players
   * Returns true if command was valid and broadcast
   */
  handleGameCommand(code: string, playerId: string, command: string): { success: boolean; error?: string } {
    const lobby = this.lobbies.get(code);
    if (!lobby) return { success: false, error: 'Lobby not found' };
    if (lobby.status !== 'in_progress') return { success: false, error: 'Game not in progress' };

    // Parse and validate command
    let cmd: any;
    try {
      cmd = JSON.parse(command);
    } catch {
      return { success: false, error: 'Invalid command format' };
    }

    // Validate command structure
    if (!this.validateCommand(lobby, playerId, cmd)) {
      return { success: false, error: 'Command validation failed' };
    }

    // Route through authoritative game session if available
    const session = this.sessionManager.getSession(code);
    if (session) {
      const accepted = session.handleCommand(playerId, cmd);
      if (!accepted) {
        return { success: false, error: 'Command rejected by authoritative server' };
      }
      // The AuthoritativeGame broadcasts tick updates itself
      return { success: true };
    }

    // Fallback: relay mode (no authoritative session)
    this.broadcastToLobby(code, {
      type: 'game_command',
      playerId,
      command,
    });

    return { success: true };
  }

  /**
   * Validate a player name for security
   * Checks: length (1-64 chars), rejects HTML tags, rejects script keywords,
   * allows alphanumeric + basic punctuation only
   */
  private validatePlayerName(name: string): { valid: boolean; error?: string } {
    // Check if name exists
    if (!name || typeof name !== 'string') {
      return { valid: false, error: 'Player name is required' };
    }

    // Trim whitespace
    const trimmedName = name.trim();

    // Check length (1-64 characters)
    if (trimmedName.length < 1) {
      return { valid: false, error: 'Player name cannot be empty' };
    }
    if (trimmedName.length > 64) {
      return { valid: false, error: 'Player name must be 64 characters or less' };
    }

    // Reject HTML tags (< and > characters)
    if (trimmedName.includes('<') || trimmedName.includes('>')) {
      return { valid: false, error: 'Player name cannot contain HTML tags' };
    }

    // Reject script keywords (case-insensitive)
    const dangerousKeywords = ['script', 'javascript:', 'onerror', 'onload', 'onclick', 'onmouseover', 'svg', 'iframe', 'embed', 'object'];
    const lowerName = trimmedName.toLowerCase();
    for (const keyword of dangerousKeywords) {
      if (lowerName.includes(keyword)) {
        return { valid: false, error: 'Player name contains prohibited keywords' };
      }
    }

    // Allow only ASCII alphanumeric + basic punctuation (spaces, hyphens, underscores, periods, apostrophes)
    // Excludes Unicode to prevent homoglyph attacks (e.g., Cyrillic 'а' posing as Latin 'a')
    const allowedPattern = /^[a-zA-Z0-9\s\-_.']+$/;
    if (!allowedPattern.test(trimmedName)) {
      return { valid: false, error: 'Player name contains invalid characters. Use letters, numbers, spaces, hyphens, underscores, periods, or apostrophes only' };
    }

    // Name is valid
    return { valid: true };
  }

  /**
   * Validate a game command
   * Checks: player exists, command structure valid, tick is reasonable
   */
  private validateCommand(lobby: GameLobby, playerId: string, cmd: any): boolean {
    // Check player is in the lobby
    const commandPlayer = lobby.players.get(playerId);
    if (!commandPlayer) {
      logger.warn({ playerId }, 'Command rejected: player not in lobby');
      return false;
    }

    // Spectators cannot send game commands
    if (commandPlayer.team === 'spectator') {
      logger.warn({ playerId }, 'Command rejected: spectators cannot send commands');
      return false;
    }

    // Check basic command structure
    if (typeof cmd.type !== 'number' || typeof cmd.tick !== 'number') {
      console.log(`[Command Rejected] Invalid command structure`);
      return false;
    }

    // Check command type is valid (1-14 based on CommandType enum, includes QueueReinforcement=14)
    if (cmd.type < 1 || cmd.type > 14) {
      console.log(`[Command Rejected] Invalid command type ${cmd.type}`);
      return false;
    }

    // Check unitIds is an array
    if (!Array.isArray(cmd.unitIds)) {
      console.log(`[Command Rejected] unitIds must be array`);
      return false;
    }

    // Command is valid
    return true;
  }

  /**
   * Broadcast message to all players in a lobby
   */
  private broadcastToLobby(code: string, message: any): void {
    const lobby = this.lobbies.get(code);
    if (!lobby) return;

    const messageStr = JSON.stringify(message);

    for (const player of lobby.players.values()) {
      const ws = this.playerConnections.get(player.connectionId);
      if (ws && ws.readyState === 1) { // OPEN
        ws.send(messageStr);
      }
    }
  }

  /**
   * Helper to get connection for player
   */
  private getConnectionForPlayer(playerId: string): any {
    for (const lobby of this.lobbies.values()) {
      const player = lobby.players.get(playerId);
      if (player) {
        return this.playerConnections.get(player.connectionId);
      }
    }
    return null;
  }

  /**
   * Helper to get connection ID for player
   */
  private getConnectionIdForPlayer(playerId: string): string {
    // In a real implementation, this would come from the WebSocket connection
    // For now, return a placeholder
    return `conn_${playerId}_${Date.now()}`;
  }

  /**
   * Serialize player for sending over network
   */
  private serializePlayer(player: Player): any {
    return {
      id: player.id,
      name: player.name,
      team: player.team,
      deckId: player.deckId,
      isReady: player.isReady,
      isHost: player.isHost,
    };
  }

  /**
   * Periodic cleanup of stale lobbies
   */
  private startCleanupTask(): void {
    this.cleanupInterval = setInterval(() => {
      const now = Date.now();
      const staleThreshold = 3600000; // 1 hour

      for (const [code, lobby] of this.lobbies) {
        if (lobby.status === 'waiting' && now - lobby.createdAt > staleThreshold) {
          console.log(`[Cleanup] Removing stale lobby ${code}`);
          this.lobbies.delete(code);
          this.sessionManager.destroySession(code);
        }
      }
    }, 300000); // Check every 5 minutes
  }

  private validateStartGameLobby(lobby: GameLobby): { valid: boolean; error?: string; sessionPlayers?: StartLobbyPlayer[] } {
    if (lobby.players.size !== 2) {
      return { valid: false, error: 'Lobby must have exactly 2 players to start' };
    }

    const players = Array.from(lobby.players.values());

    if (players.some((player) => player.team === 'spectator')) {
      return { valid: false, error: 'Spectators cannot start a game' };
    }

    const team1Players = players.filter((player) => player.team === 'team1');
    const team2Players = players.filter((player) => player.team === 'team2');

    if (team1Players.length !== 1 || team2Players.length !== 1) {
      return { valid: false, error: 'Lobby must have exactly one player on each team' };
    }

    if (players.some((player) => !player.isReady)) {
      return { valid: false, error: 'All players must be ready to start' };
    }

    if (players.some((player) => typeof player.deckId !== 'string' || player.deckId.trim().length === 0)) {
      return { valid: false, error: 'All players must select a legal deck before starting' };
    }

    for (const player of players) {
      const ws = this.playerConnections.get(player.connectionId);
      if (!ws || ws.readyState !== 1) {
        return { valid: false, error: 'All players must remain connected to start the game' };
      }
    }

    return {
      valid: true,
      sessionPlayers: players.map((player) => ({
        id: player.id,
        name: player.name,
        team: (player.team === 'team1' ? 'player' : 'enemy') as 'player' | 'enemy',
        deckId: player.deckId,
      })),
    };
  }

  private createMatchMap(mapSeed: number, mapSize: 'small' | 'medium' | 'large'): GameMap {
    return new MapGenerator(mapSeed, mapSize).generate();
  }

  private resolveReconnectPlayerId(lobby: GameLobby, requestedPlayerId?: string | null): string | null {
    if (typeof requestedPlayerId === 'string' && requestedPlayerId.length > 0) {
      const player = lobby.players.get(requestedPlayerId);
      if (player && !player.connected && this.reconnectWindows.has(requestedPlayerId)) {
        return requestedPlayerId;
      }
      return null;
    }

    for (const player of lobby.players.values()) {
      if (!player.connected && this.reconnectWindows.has(player.id)) {
        return player.id;
      }
    }

    return null;
  }

  private normalizeDeckData(deck: {
    id: string;
    name: string;
    divisionId: string;
    activationPoints: number;
    units: Array<{
      unitId: string;
      veterancy: number;
      quantity: number;
      transportId?: string | null;
    }>;
  }): DeckData {
    return {
      ...deck,
      units: deck.units.map((unit) => ({
        ...unit,
        transportId: unit.transportId ?? undefined,
      })),
    };
  }

  /**
   * Check rate limit for a connection and message type
   * @returns true if allowed, false if rate limited
   */
  checkRateLimit(connectionId: string, messageType: string): boolean {
    switch (messageType) {
      case 'game_command':
        return this.rateLimitGameCommand.tryConsume(connectionId);

      case 'update_state':
      case 'game_state_update':
        return this.rateLimitUpdateState.tryConsume(connectionId);

      case 'create_lobby':
      case 'join_lobby':
      case 'leave_lobby':
        return this.rateLimitLobbyActions.tryConsume(connectionId);

      case 'kick_player':
      case 'start_game':
        return this.rateLimitHostActions.tryConsume(connectionId);

      case 'reconnect':
        // Don't rate limit reconnection attempts
        return true;

      default:
        // Unknown message types use lobby action limit as default
        return this.rateLimitLobbyActions.tryConsume(connectionId);
    }
  }

  /**
   * Get retry-after time for a connection and message type
   * @returns milliseconds to wait before retrying
   */
  getRetryAfter(connectionId: string, messageType: string): number {
    switch (messageType) {
      case 'game_command':
        return this.rateLimitGameCommand.getRetryAfter(connectionId);

      case 'update_state':
      case 'game_state_update':
        return this.rateLimitUpdateState.getRetryAfter(connectionId);

      case 'create_lobby':
      case 'join_lobby':
      case 'leave_lobby':
        return this.rateLimitLobbyActions.getRetryAfter(connectionId);

      case 'kick_player':
      case 'start_game':
        return this.rateLimitHostActions.getRetryAfter(connectionId);

      case 'reconnect':
        return 0;

      default:
        return this.rateLimitLobbyActions.getRetryAfter(connectionId);
    }
  }

  /**
   * Clear rate limit data for a connection (called on disconnect)
   */
  clearRateLimits(connectionId: string): void {
    this.rateLimitGameCommand.clear(connectionId);
    this.rateLimitUpdateState.clear(connectionId);
    this.rateLimitLobbyActions.clear(connectionId);
    this.rateLimitHostActions.clear(connectionId);
  }

  /**
   * Register a WebSocket connection
   */
  registerConnection(connectionId: string, ws: any): void {
    this.playerConnections.set(connectionId, ws);
  }

  /**
   * Unregister a WebSocket connection
   */
  unregisterConnection(connectionId: string): void {
    this.playerConnections.delete(connectionId);
    this.clearRateLimits(connectionId);
  }

  dispose(): void {
    if (this.cleanupInterval) {
      clearInterval(this.cleanupInterval);
      this.cleanupInterval = null;
    }

    for (const timeout of this.reconnectWindows.values()) {
      clearTimeout(timeout);
    }
    this.reconnectWindows.clear();
    this.sessionManager.dispose();
    this.lobbies.clear();
    this.playerConnections.clear();
  }
}

import { isOriginAllowed, getCorsHeaders, getAllowedOrigins } from './utils/cors';

const corsHeaders = getCorsHeaders;
const ALLOWED_ORIGINS = getAllowedOrigins();

if (import.meta.main) {
  const mpServer = new MultiplayerServer();

  await loadGameData();

  const [{ createAuthRouter }, { handleDeckRoute }, { handleMatchRoute }] = await Promise.all([
    import('./routes/auth'),
    import('./routes/decks'),
    import('./routes/matches'),
  ]);

  const authRateLimiter = new RateLimiter(5, 60000);
  const handleAuthRoute = createAuthRouter(authRateLimiter);

  let activeConnectionCount = 0;
  const MAX_CONNECTIONS = parseInt(process.env.MAX_WS_CONNECTIONS ?? '500', 10);
  const PORT = process.env.PORT || 3001;

  Bun.serve<WsData>({
    port: PORT,
    async fetch(req, server) {
      const url = new URL(req.url);
      const origin = req.headers.get('origin');

      if (req.method === 'OPTIONS') {
        return new Response(null, { status: 204, headers: corsHeaders(origin) });
      }

      if (req.headers.get('upgrade') === 'websocket') {
        if (origin && !isOriginAllowed(origin)) {
          logger.warn({ origin, allowedOrigins: ALLOWED_ORIGINS }, 'WebSocket upgrade rejected: invalid origin');
          return new Response('Forbidden', { status: 403 });
        }

        if (activeConnectionCount >= MAX_CONNECTIONS) {
          logger.warn({ count: activeConnectionCount }, 'WebSocket upgrade rejected: max connections reached');
          return new Response('Service Unavailable', { status: 503 });
        }

        const token = url.searchParams.get('token');
        let wsPlayerId: string | null = null;
        let wsUsername: string | null = null;
        if (token) {
          try {
            const payload = await verifyToken(token);
            if (payload.type === 'access' && payload.sub) {
              wsPlayerId = payload.sub;
              wsUsername = payload.username;
            }
          } catch {
            logger.warn('WebSocket upgrade rejected: invalid JWT');
            return new Response('Unauthorized', { status: 401 });
          }
        }

        if (server.upgrade(req, { data: { wsPlayerId, wsUsername } as unknown as WsData })) {
          return;
        }
      }

      const publicResponse = await servePublicAsset({
        request: req,
        env: process.env,
      });
      if (publicResponse) {
        return publicResponse;
      }

      if (url.pathname === '/health') {
        return new Response(JSON.stringify({ status: 'ok' }), {
          headers: { 'Content-Type': 'application/json', ...corsHeaders(origin) },
        });
      }

      try {
        if (url.pathname.startsWith('/api/auth/')) {
          return await handleAuthRoute(req, url.pathname);
        }

        if (url.pathname.startsWith('/api/decks')) {
          return await handleDeckRoute(req, url.pathname);
        }

        if (url.pathname.startsWith('/api/matches')) {
          return await handleMatchRoute(req, url.pathname);
        }

        if (url.pathname === '/lobbies') {
          const lobbies = mpServer.getOpenLobbies();
          return new Response(JSON.stringify(lobbies), {
            headers: { 'Content-Type': 'application/json', ...corsHeaders(origin) },
          });
        }
      } catch (error) {
        logger.error({ err: error }, 'API request error');
        return new Response(JSON.stringify({ error: 'Internal server error' }), {
          status: 500,
          headers: { 'Content-Type': 'application/json', ...corsHeaders(origin) },
        });
      }

      return new Response(JSON.stringify({ error: 'Not found' }), {
        status: 404,
        headers: { 'Content-Type': 'application/json', ...corsHeaders(origin) },
      });
    },
    websocket: {
      maxPayloadLength: 65536,
      open(ws) {
        const connectionId = crypto.randomUUID();
        const { wsPlayerId, wsUsername } = ws.data ?? {};
        ws.data = { connectionId, playerId: wsPlayerId ?? null, username: wsUsername ?? null };
        mpServer.registerConnection(connectionId, ws);
        activeConnectionCount++;
        logger.info({ connectionId, authenticated: !!wsPlayerId }, 'WebSocket connection opened');
      },
      message(ws, message) {
        try {
          const data = JSON.parse(message as string);
          const { connectionId } = ws.data;

          if (!mpServer.checkRateLimit(connectionId, data.type)) {
            const retryAfter = mpServer.getRetryAfter(connectionId, data.type);
            ws.send(JSON.stringify({
              type: 'rate_limit_exceeded',
              messageType: data.type,
              retryAfter,
            }));
            return;
          }

          switch (data.type) {
            case 'create_lobby': {
              const result = mpServer.createLobby(data.playerId, data.playerName, data.mapSize, connectionId, data.deckId);
              if (result.success && result.lobby) {
                ws.send(JSON.stringify({
                  type: 'lobby_created',
                  code: result.lobby.code,
                  lobby: {
                    ...result.lobby,
                    players: Array.from(result.lobby.players.values()),
                  },
                }));
              } else {
                ws.send(JSON.stringify({
                  type: 'error',
                  error: result.error,
                }));
              }
              break;
            }

            case 'join_lobby': {
              const result = mpServer.joinLobby(data.code, data.playerId, data.playerName, connectionId);
              ws.send(JSON.stringify({
                type: result.success ? 'lobby_joined' : 'error',
                ...result,
              }));
              break;
            }

            case 'leave_lobby':
              mpServer.leaveLobby(data.code, data.playerId);
              break;

            case 'update_state':
              mpServer.updatePlayerState(data.code, data.playerId, data.updates);
              break;

            case 'kick_player': {
              const result = mpServer.kickPlayer(data.code, data.hostId, data.targetPlayerId);
              ws.send(JSON.stringify({
                type: result.success ? 'kick_success' : 'error',
                ...result,
              }));
              break;
            }

            case 'start_game': {
              void (async () => {
                const result = await mpServer.startGame(data.code, data.hostId, data.deckId);
                ws.send(JSON.stringify({
                  type: result.success ? 'start_success' : 'error',
                  ...result,
                }));
              })();
              break;
            }

            case 'game_command': {
              const result = mpServer.handleGameCommand(data.code, data.playerId, data.command);
              if (!result.success) {
                ws.send(JSON.stringify({
                  type: 'command_rejected',
                  reason: result.error,
                }));
              }
              break;
            }

            case 'reconnect':
              {
                const result = mpServer.handleReconnect(data.code, connectionId, data.playerId);
                if (!result.success) {
                  ws.send(JSON.stringify({
                    type: 'error',
                    error: result.error,
                  }));
                }
              }
              break;
          }
        } catch (error) {
          logger.error({ err: error }, 'WebSocket message handling error');
          ws.send(JSON.stringify({ type: 'error', message: 'Invalid message format' }));
        }
      },
      close(ws) {
        const { connectionId } = ws.data;
        activeConnectionCount = Math.max(0, activeConnectionCount - 1);
        logger.info({ connectionId }, 'WebSocket connection closed');

        for (const lobby of mpServer.lobbies.values()) {
          for (const player of lobby.players.values()) {
            if (player.connectionId === connectionId) {
              mpServer.handleDisconnect(player.id);
              break;
            }
          }
        }

        mpServer.unregisterConnection(connectionId);
      },
    },
  });

  logger.info({ port: PORT }, 'Stellar Siege Multiplayer Server started');
  logger.info(`Lobby browser at http://localhost:${PORT}/lobbies`);
  logger.info(`Auth API at http://localhost:${PORT}/api/auth/`);
  logger.info(`Deck API at http://localhost:${PORT}/api/decks/`);
  logger.info(`Match API at http://localhost:${PORT}/api/matches/`);
  logger.info(`Health check at http://localhost:${PORT}/health`);

  mpServer.coordinator
    .connect(() => mpServer.sessionManager.getLoadInfo())
    .catch(err => logger.warn({ err }, 'Redis coordinator startup failed (non-fatal)'));

  // Graceful shutdown
  const shutdown = async () => {
    logger.info('Shutting down...');
    mpServer?.sessionManager.dispose();
    if (mpServer) {
      await mpServer.coordinator.dispose();
    }
    process.exit(0);
  };
  process.on('SIGINT', shutdown);
  process.on('SIGTERM', shutdown);
}
