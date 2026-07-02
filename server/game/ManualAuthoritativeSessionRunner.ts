import { GamePhase } from '@shared/core/GamePhase';
import type { DeckData, GameMap } from '@shared/data/types';
import { MapGenerator } from '../../web/src/game/map/MapGenerator';
import { GameSession } from './GameSession';
import type { PublicMatchState } from './AuthoritativeGame';

interface RunnerSocket {
  send(data: string): void;
}

interface RunnerMessage {
  type?: string;
  tick?: number;
  checksum?: number;
  publicState?: PublicMatchState;
}

export interface ManualAuthoritativeSessionPlayer {
  id: string;
  name: string;
  team: 'player' | 'enemy';
  deckId: string | null;
  deck: DeckData;
  ws: RunnerSocket | null;
  connected: boolean;
  lastSeen: number;
}

export interface ManualAuthoritativeSessionConfig {
  lobbyCode: string;
  mapSeed: number;
  mapSize: 'small' | 'medium' | 'large';
  players: ManualAuthoritativeSessionPlayer[];
}

export interface ManualAuthoritativeSessionSnapshot {
  tick: number;
  phase: GamePhase;
  publicState: PublicMatchState;
  checksum: number | null;
}

class CapturingSocket implements RunnerSocket {
  constructor(private readonly onMessage: (message: RunnerMessage) => void) {}

  send(data: string): void {
    this.onMessage(JSON.parse(data) as RunnerMessage);
  }
}

export class ManualAuthoritativeSessionRunner {
  readonly session: GameSession;
  private readonly mapSeed: number;
  private readonly mapSize: 'small' | 'medium' | 'large';
  private readonly broadcastMessages: RunnerMessage[] = [];
  private latestTickUpdate: RunnerMessage | null = null;
  private started = false;

  constructor(config: ManualAuthoritativeSessionConfig) {
    this.mapSeed = config.mapSeed;
    this.mapSize = config.mapSize;

    const players = config.players.map((player) => ({
      ...player,
      ws: new CapturingSocket((message) => {
        this.broadcastMessages.push(message);
        if (message.type === 'tick_update') {
          this.latestTickUpdate = message;
        }
      }),
    }));

    this.session = new GameSession({
      lobbyCode: config.lobbyCode,
      mapSeed: config.mapSeed,
      mapSize: config.mapSize,
      players,
    });
  }

  start(): ManualAuthoritativeSessionSnapshot {
    if (!this.started) {
      const map = new MapGenerator(this.mapSeed, this.mapSize).generate();
      this.session.game.initialize(map as GameMap);
      this.started = true;
    }

    return this.getSnapshot();
  }

  advanceTicks(ticks: number): ManualAuthoritativeSessionSnapshot {
    if (!this.started) {
      this.start();
    }

    this.session.game.advanceTicks(ticks);
    return this.getSnapshot();
  }

  getSnapshot(): ManualAuthoritativeSessionSnapshot {
    const publicState = this.session.game.getPublicMatchState();

    return {
      tick: this.session.game.getTick(),
      phase: this.session.game.getPhase(),
      publicState,
      checksum: this.latestTickUpdate?.checksum ?? null,
    };
  }

  getBroadcastMessages(): readonly RunnerMessage[] {
    return this.broadcastMessages;
  }
}
