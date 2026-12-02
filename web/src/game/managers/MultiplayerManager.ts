/**
 * MultiplayerManager - Handles multiplayer connections and synchronization
 *
 * Features:
 * - WebSocket connection to server
 * - Lobby creation and joining
 * - Player state synchronization
 * - Game state synchronization during battle
 * - Reconnection support
 */

import type { Game } from '../../core/Game';
import type { AuthoritativeStateSnapshot } from '@shared/multiplayer/AuthoritativeState';
import type { DeckData } from '../../data/types';
import { getAccessToken } from '../../api/ApiClient';
import { WS_URL, API_URL } from '../../config';

export type RandomSource = () => number;

export interface MultiplayerPlayer {
  id: string;
  name: string;
  team: 'team1' | 'team2' | 'spectator';
  deckId: string | null;
  isReady: boolean;
  isHost: boolean;
}

export interface MultiplayerLobby {
  code: string;
  hostId: string;
  players: MultiplayerPlayer[];
  maxPlayers: number;
  mapSize: 'small' | 'medium' | 'large';
  mapSeed: number;
  status: 'waiting' | 'in_progress' | 'finished';
}

export interface MultiplayerMatchSetup {
  lobbyCode: string;
  mapSeed: number;
  mapSize: MultiplayerLobby['mapSize'];
  players: Array<{ id: string; team: 'player' | 'enemy'; deck: DeckData }>;
}

interface ReconnectAccepted {
  type: 'reconnect_accepted';
  playerId: string;
  lobby: MultiplayerLobby;
  session?: MultiplayerMatchSetup;
  snapshot?: AuthoritativeStateSnapshot;
}

type ReconnectResponse = ReconnectAccepted | { type: 'reconnect_rejected'; error: string; retryable?: boolean };

interface LobbySeat {
  code: string;
  playerId: string;
  resumeToken: string;
}

export interface LobbyListItem {
  code: string;
  host: string;
  mapSize: string;
  playerCount: number;
  maxPlayers: number;
  status: string;
}

export class MultiplayerManager {
  private static readonly ACTIVE_MATCH_KEY = 'multiplayerActiveMatch';
  // Game reference (currently unused but kept for future features)
  // private readonly _game: Game;
  private ws: WebSocket | null = null;
  private serverUrl: string;
  private playerId: string;
  private playerName: string;
  private currentLobby: MultiplayerLobby | null = null;
  private seat: LobbySeat | null;
  private reconnectAttempts = 0;
  private maxReconnectAttempts = 5;
  private pendingLobbyCreation: {
    resolve: (lobby: MultiplayerLobby) => void;
    reject: (error: Error) => void;
  } | null = null;
  private pendingReconnect: {
    code: string;
    timeout: ReturnType<typeof setTimeout>;
    resolve: (response: ReconnectResponse) => void;
    reject: (error: Error) => void;
  } | null = null;
  private readonly rng: RandomSource;

  // Callbacks
  private onLobbyCreated: ((lobby: MultiplayerLobby) => void) | null = null;
  private onLobbyJoined: ((lobby: MultiplayerLobby) => void) | null = null;
  private onPlayerJoined: ((player: MultiplayerPlayer) => void) | null = null;
  private onPlayerLeft: ((playerId: string) => void) | null = null;
  private onPlayerUpdated: ((playerId: string, updates: any) => void) | null = null;
  private onGameStarting: ((match: MultiplayerMatchSetup) => void) | null = null;
  private onGameState: ((state: any) => void) | null = null;
  private onKicked: (() => void) | null = null;
  private onError: ((error: string) => void) | null = null;
  private onTickUpdate: ((tick: number, commands: any[], checksum: number, publicState?: any) => void) | null = null;
  private onStateSnapshot: ((snapshot: AuthoritativeStateSnapshot) => void) | null = null;
  private onPhaseChange: ((phase: string, data: any) => void) | null = null;
  private onGameEvent: ((eventType: string, data: any) => void) | null = null;

  constructor(_game: Game, rng: RandomSource) {
    // this._game = game; // Currently unused
    this.serverUrl = WS_URL;
    this.rng = rng;
    this.playerId = this.generatePlayerId();
    this.playerName = this.loadPlayerName();
    this.seat = this.restoreSavedSeat();
  }

  /**
   * Generate a unique player ID
   */
  private generatePlayerId(): string {
    let id = localStorage.getItem('playerId');
    if (!id) {
      const bytes = crypto.getRandomValues(new Uint8Array(16));
      const suffix = Array.from(bytes, (byte) => byte.toString(16).padStart(2, '0')).join('');
      id = `player_${suffix}`;
      localStorage.setItem('playerId', id);
    }
    return id;
  }

  /**
   * Load player name from localStorage or generate default
   */
  private loadPlayerName(): string {
    let name = localStorage.getItem('playerName');
    if (!name) {
      name = `Player${Math.floor(this.rng() * 10000)}`;
      localStorage.setItem('playerName', name);
    }
    return name;
  }

  private restoreSavedSeat(): LobbySeat | null {
    const saved = sessionStorage.getItem(MultiplayerManager.ACTIVE_MATCH_KEY);
    if (!saved) return null;
    try {
      const seat = JSON.parse(saved) as Partial<LobbySeat> | null;
      if (typeof seat?.code === 'string' && seat.playerId === this.playerId &&
          typeof seat.resumeToken === 'string' && seat.resumeToken.length > 0) {
        return { code: seat.code, playerId: seat.playerId, resumeToken: seat.resumeToken };
      }
    } catch {
      // Previous versions stored a code without a credential.
    }
    sessionStorage.removeItem(MultiplayerManager.ACTIVE_MATCH_KEY);
    return null;
  }

  private persistActiveSeat(): void {
    if (this.seat && this.currentLobby?.status === 'in_progress' && this.currentLobby.code === this.seat.code) {
      sessionStorage.setItem(MultiplayerManager.ACTIVE_MATCH_KEY, JSON.stringify(this.seat));
    } else {
      sessionStorage.removeItem(MultiplayerManager.ACTIVE_MATCH_KEY);
    }
  }

  /**
   * Set player name
   */
  setPlayerName(name: string): void {
    this.playerName = name;
    localStorage.setItem('playerName', name);
  }

  /**
   * Get player name
   */
  getPlayerName(): string {
    return this.playerName;
  }

  /**
   * Connect to multiplayer server
   */
  connect(): Promise<void> {
    return new Promise((resolve, reject) => {
      if (this.ws && this.ws.readyState === WebSocket.OPEN) {
        resolve();
        return;
      }

      try {
        // Include JWT token in WS connection for server-side authentication
        const token = getAccessToken();
        const wsUrl = token
          ? `${this.serverUrl}?token=${encodeURIComponent(token)}`
          : this.serverUrl;
        const socket = new WebSocket(wsUrl);
        this.ws = socket;

        socket.onopen = () => {
          console.log('[Multiplayer] Connected to server');
          resolve();
        };

        socket.onmessage = (event) => {
          if (this.ws !== socket) return;
          try {
            const message = JSON.parse(event.data);
            if (typeof message?.type !== 'string') return;
            this.handleMessage(message);
          } catch {
            console.error('[Multiplayer] Invalid message received');
          }
        };

        socket.onerror = (error) => {
          console.error('[Multiplayer] WebSocket error:', error);
          reject(new Error('Failed to connect to server'));
        };

        socket.onclose = () => {
          if (this.ws !== socket) return;
          this.ws = null;
          console.log('[Multiplayer] Disconnected from server');
          this.rejectLobbyCreation('Disconnected before the lobby was created');
          const error = new Error('Connection closed before reconnect completed');
          reject(error);
          this.takePendingReconnect()?.reject(error);
          this.attemptReconnect();
        };
      } catch (error) {
        reject(error);
      }
    });
  }

  async reconnectSavedMatch(): Promise<ReconnectAccepted | null> {
    return this.seat && !this.currentLobby ? this.reconnectLobby(this.seat) : null;
  }

  private async reconnectLobby(seat: LobbySeat): Promise<ReconnectAccepted> {
    let response = await this.requestReconnect(seat);
    for (let retry = 0; response.type === 'reconnect_rejected' && response.retryable && retry < 4; retry++) {
      await new Promise<void>((resolve) => setTimeout(resolve, 400));
      response = await this.requestReconnect(seat);
    }

    if (response.type === 'reconnect_rejected') {
      if (!response.retryable && this.seat === seat) {
        this.seat = null;
        this.persistActiveSeat();
      }
      throw new Error(response.error);
    }

    return response;
  }

  private async requestReconnect(seat: LobbySeat): Promise<ReconnectResponse> {
    await this.connect();
    if (this.seat !== seat) throw new Error('The lobby changed');
    if (this.pendingReconnect) throw new Error('Reconnection is already in progress');

    return new Promise((resolve, reject) => {
      const timeout = setTimeout(() => {
        this.takePendingReconnect()?.reject(new Error('The server did not respond to the reconnect request'));
      }, 5000);
      this.pendingReconnect = { code: seat.code, timeout, resolve, reject };
      if (!this.send({ type: 'reconnect', ...seat })) {
        this.takePendingReconnect()?.reject(new Error('Failed to connect to server'));
      }
    });
  }

  private takePendingReconnect() {
    const pending = this.pendingReconnect;
    if (pending) {
      this.pendingReconnect = null;
      clearTimeout(pending.timeout);
    }
    return pending;
  }

  /**
   * Attempt to reconnect to server
   */
  private attemptReconnect(): void {
    const lobby = this.currentLobby;
    const seat = this.seat;
    if (!lobby || lobby.status === 'finished' || !seat || lobby.code !== seat.code) return;

    if (this.reconnectAttempts >= this.maxReconnectAttempts) {
      console.error('[Multiplayer] Max reconnect attempts reached');
      if (this.onError) {
        this.onError('Lost connection to server');
      }
      return;
    }

    this.reconnectAttempts++;
    const delay = Math.min(1000 * Math.pow(2, this.reconnectAttempts), 10000);

    console.log(`[Multiplayer] Reconnecting in ${delay}ms (attempt ${this.reconnectAttempts}/${this.maxReconnectAttempts})`);

    setTimeout(() => {
      if (this.currentLobby !== lobby || lobby.status === 'finished') return;

      this.reconnectLobby(seat).then(({ snapshot }) => {
        if (snapshot) this.onStateSnapshot?.(snapshot);
      }).catch((error: unknown) => {
        if (this.currentLobby === lobby && this.ws?.readyState === WebSocket.OPEN) {
          this.onError?.(error instanceof Error ? error.message : String(error));
        }
      });
    }, delay);
  }

  /**
   * Disconnect from server
   */
  disconnect(): void {
    const socket = this.ws;
    this.ws = null;
    socket?.close();
    this.rejectLobbyCreation('Disconnected');
    this.takePendingReconnect()?.reject(new Error('Disconnected'));
    this.currentLobby = null;
    this.seat = null;
    this.persistActiveSeat();
  }

  /**
   * Create a new lobby
   */
  async createLobby(
    mapSize: MultiplayerLobby['mapSize'],
    deckId: string | null = null,
    mapSeed?: number,
  ): Promise<MultiplayerLobby> {
    await this.connect();

    if (this.pendingLobbyCreation) {
      throw new Error('A lobby is already being created');
    }
    if (this.ws?.readyState !== WebSocket.OPEN) {
      throw new Error('Failed to connect to server');
    }

    return new Promise((resolve, reject) => {
      this.pendingLobbyCreation = { resolve, reject };
      this.send({
        type: 'create_lobby',
        playerId: this.playerId,
        playerName: this.playerName,
        mapSize,
        deckId,
        mapSeed,
      });
    });
  }

  private rejectLobbyCreation(message: string): boolean {
    const pending = this.pendingLobbyCreation;
    if (!pending) return false;

    this.pendingLobbyCreation = null;
    pending.reject(new Error(message));
    return true;
  }

  /**
   * Join an existing lobby by code
   */
  async joinLobby(code: string): Promise<void> {
    await this.connect();

    this.send({
      type: 'join_lobby',
      code: code.toUpperCase(),
      playerId: this.playerId,
      playerName: this.playerName,
    });
  }

  /**
   * Leave current lobby
   */
  leaveLobby(): void {
    if (!this.currentLobby) return;

    this.send({
      type: 'leave_lobby',
      code: this.currentLobby.code,
      playerId: this.playerId,
    });

    this.currentLobby = null;
    this.seat = null;
    this.persistActiveSeat();
    this.takePendingReconnect()?.reject(new Error('Left the lobby'));
  }

  /**
   * Update player state in lobby
   */
  updatePlayerState(updates: { team?: 'team1' | 'team2' | 'spectator'; deckId?: string | null; isReady?: boolean }): void {
    if (!this.currentLobby) return;

    this.send({
      type: 'update_state',
      code: this.currentLobby.code,
      playerId: this.playerId,
      updates,
    });
  }

  /**
   * Kick a player (host only)
   */
  kickPlayer(targetPlayerId: string): void {
    if (!this.currentLobby) return;

    this.send({
      type: 'kick_player',
      code: this.currentLobby.code,
      hostId: this.playerId,
      targetPlayerId,
    });
  }

  /**
   * Start the game (host only)
   */
  startGame(deckId: string | null = null): void {
    if (!this.currentLobby) return;

    this.send({
      type: 'start_game',
      code: this.currentLobby.code,
      hostId: this.playerId,
      deckId,
    });
  }

  /**
   * Get list of open lobbies
   */
  async getOpenLobbies(): Promise<LobbyListItem[]> {
    try {
      const response = await fetch(`${API_URL}/lobbies`);
      return await response.json();
    } catch (error) {
      console.error('[Multiplayer] Failed to fetch lobbies:', error);
      return [];
    }
  }

  /**
   * Send game state update during battle
   */
  broadcastGameState(state: any): void {
    if (!this.currentLobby) return;
    if (this.currentLobby.status !== 'in_progress') return;

    this.send({
      type: 'game_state_update',
      code: this.currentLobby.code,
      state,
    });
  }

  /**
   * Send game command during battle (for lockstep multiplayer)
   */
  sendGameCommand(serializedCommand: string): void {
    if (!this.currentLobby) return;
    if (this.currentLobby.status !== 'in_progress') return;

    this.send({
      type: 'game_command',
      code: this.currentLobby.code,
      playerId: this.playerId,
      command: serializedCommand,
    });
  }

  sendDeploymentReady(): boolean {
    if (this.currentLobby?.status !== 'in_progress') return false;

    return this.send({
      type: 'deployment_ready',
      code: this.currentLobby.code,
      playerId: this.playerId,
    });
  }

  sendForfeit(): boolean {
    if (this.currentLobby?.status !== 'in_progress') return false;
    return this.send({ type: 'forfeit_match', code: this.currentLobby.code, playerId: this.playerId });
  }

  /**
   * Handle incoming messages from server
   */
  private handleMessage(message: any): void {
    const lobbyCode = this.currentLobby?.code;
    if (message.type !== 'state_snapshot' && message.type !== 'tick_update') {
      console.log('[Multiplayer] Received:', message.type);
    }

    switch (message.type) {
      case 'lobby_created':
        this.currentLobby = message.lobby;
        this.reconnectAttempts = 0;
        this.setLobbySeat(message.lobby, message.resumeToken);
        this.pendingLobbyCreation?.resolve(message.lobby);
        this.pendingLobbyCreation = null;
        if (this.onLobbyCreated) {
          this.onLobbyCreated(message.lobby);
        }
        break;

      case 'lobby_joined':
        this.currentLobby = message.lobby;
        this.reconnectAttempts = 0;
        this.setLobbySeat(message.lobby, message.resumeToken);
        if (this.onLobbyJoined) {
          this.onLobbyJoined(message.lobby);
        }
        break;

      case 'player_joined':
        if (this.currentLobby && !this.currentLobby.players.some((player) => player.id === message.player.id)) {
          this.currentLobby.players.push(message.player);
        }
        if (this.onPlayerJoined) {
          this.onPlayerJoined(message.player);
        }
        break;

      case 'player_left':
        if (this.currentLobby) {
          this.currentLobby.players = this.currentLobby.players.filter((player) => player.id !== message.playerId);
          const newHost = this.currentLobby.players[0];
          if (this.currentLobby.hostId === message.playerId && newHost) {
            this.currentLobby.hostId = newHost.id;
            newHost.isHost = true;
          }
        }
        if (this.onPlayerLeft) {
          this.onPlayerLeft(message.playerId);
        }
        break;

      case 'player_updated': {
        const player = this.currentLobby?.players.find((entry) => entry.id === message.playerId);
        if (player) {
          const { team, deckId, isReady } = message.updates as Partial<MultiplayerPlayer>;
          if (team !== undefined) player.team = team;
          if (deckId !== undefined) player.deckId = deckId;
          if (isReady !== undefined) player.isReady = isReady;
        }
        if (this.onPlayerUpdated) {
          this.onPlayerUpdated(message.playerId, message.updates);
        }
        break;
      }

      case 'game_starting': {
        const match = message.session as MultiplayerMatchSetup;
        if (this.currentLobby && this.currentLobby.code === match?.lobbyCode) {
          this.currentLobby.status = 'in_progress';
          this.persistActiveSeat();
          this.onGameStarting?.(match);
        }
        break;
      }

      case 'reconnect_accepted':
        if (this.pendingReconnect && message.lobby?.code === this.pendingReconnect.code &&
            message.playerId === this.playerId) {
          this.currentLobby = message.lobby;
          this.reconnectAttempts = 0;
          this.persistActiveSeat();
          this.takePendingReconnect()?.resolve(message);
        }
        break;

      case 'reconnect_rejected':
        this.takePendingReconnect()?.resolve(message);
        break;

      case 'kicked':
        this.currentLobby = null;
        this.seat = null;
        this.persistActiveSeat();
        if (this.onKicked) {
          this.onKicked();
        }
        break;

      case 'error':
        console.error('[Multiplayer] Server error:', message.error);
        if (this.rejectLobbyCreation(message.error || 'Unknown error')) break;
        if (this.onError) {
          this.onError(message.error || 'Unknown error');
        }
        break;

      case 'command_rejected':
        this.onError?.(message.reason || 'The server rejected the order');
        break;

      case 'rate_limit_exceeded':
        if (message.messageType === 'create_lobby') {
          this.rejectLobbyCreation('Too many lobby requests. Try again shortly.');
        }
        break;

      case 'game_state':
        // Handle game state synchronization during battle
        if (this.onGameState) {
          this.onGameState(message.state);
        }
        break;

      case 'tick_update':
        if (this.onTickUpdate) {
          this.onTickUpdate(message.tick, message.commands, message.checksum, message.publicState);
        }
        break;

      case 'state_snapshot':
        if (lobbyCode && message.lobbyCode === lobbyCode) {
          if (message.result || message.publicState?.victory) this.finishCurrentMatch();
          this.onStateSnapshot?.(message);
        }
        break;

      case 'phase_change':
        if (this.onPhaseChange && (!message.lobbyCode || message.lobbyCode === lobbyCode)) {
          this.onPhaseChange(message.phase, message);
        }
        break;

      case 'game_event':
        if (!message.lobbyCode || message.lobbyCode === lobbyCode) {
          if (message.eventType === 'victory' || message.eventType === 'game_ended') this.finishCurrentMatch();
          this.onGameEvent?.(message.eventType, message);
        }
        break;

      case 'player_disconnected':
        console.log(`[Multiplayer] Player disconnected: ${message.playerId}`);
        // Handle disconnection visually
        break;

      case 'player_reconnected':
        console.log(`[Multiplayer] Player reconnected: ${message.playerId}`);
        // Handle reconnection visually
        break;
    }
  }

  private finishCurrentMatch(): void {
    if (this.currentLobby?.status === 'in_progress') {
      this.currentLobby.status = 'finished';
      this.seat = null;
      this.persistActiveSeat();
    }
  }

  private setLobbySeat(lobby: MultiplayerLobby, resumeToken: unknown): void {
    this.seat = typeof resumeToken === 'string' && resumeToken.length > 0
      ? { code: lobby.code, playerId: this.playerId, resumeToken }
      : null;
    this.persistActiveSeat();
  }

  /**
   * Send message to server
   */
  private send(data: any): boolean {
    if (!this.ws || this.ws.readyState !== WebSocket.OPEN) {
      console.error('[Multiplayer] Cannot send - not connected');
      return false;
    }

    this.ws.send(JSON.stringify(data));
    return true;
  }

  /**
   * Register callbacks for multiplayer events
   */
  on(event: string, callback: any): void {
    switch (event) {
      case 'lobby_created':
        this.onLobbyCreated = callback;
        break;
      case 'lobby_joined':
        this.onLobbyJoined = callback;
        break;
      case 'player_joined':
        this.onPlayerJoined = callback;
        break;
      case 'player_left':
        this.onPlayerLeft = callback;
        break;
      case 'player_updated':
        this.onPlayerUpdated = callback;
        break;
      case 'game_starting':
        this.onGameStarting = callback;
        break;
      case 'game_state':
        this.onGameState = callback;
        break;
      case 'kicked':
        this.onKicked = callback;
        break;
      case 'error':
        this.onError = callback;
        break;
      case 'tick_update':
        this.onTickUpdate = callback;
        break;
      case 'state_snapshot':
        this.onStateSnapshot = callback;
        break;
      case 'phase_change':
        this.onPhaseChange = callback;
        break;
      case 'game_event':
        this.onGameEvent = callback;
        break;
    }
  }

  /**
   * Get current lobby
   */
  getCurrentLobby(): MultiplayerLobby | null {
    return this.currentLobby;
  }

  /**
   * Check if player is host
   */
  isHost(): boolean {
    return this.currentLobby?.hostId === this.playerId;
  }

  /**
   * Get current player ID
   */
  getPlayerId(): string {
    return this.playerId;
  }
}
