import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { Game } from '../../src/core/Game';
import { MultiplayerManager } from '../../src/game/managers/MultiplayerManager';
import { MultiplayerBattleSync } from '../../src/game/managers/MultiplayerBattleSync';
import { clearTokens } from '../../src/api/ApiClient';

const TEST_DIR = dirname(fileURLToPath(import.meta.url));

function createLocalStorage(initialValues: Record<string, string> = {}) {
  const values = new Map(Object.entries(initialValues));

  return {
    getItem: vi.fn((key: string) => values.get(key) ?? null),
    setItem: vi.fn((key: string, value: string) => {
      values.set(key, value);
    }),
    removeItem: vi.fn((key: string) => {
      values.delete(key);
    }),
    clear: vi.fn(() => {
      values.clear();
    }),
  };
}

class WebSocketStub {
  static readonly OPEN = 1;

  readonly url: string;
  readyState = WebSocketStub.OPEN;
  readonly sentMessages: string[] = [];
  onopen: (() => void) | null = null;
  onmessage: ((event: { data: string }) => void) | null = null;
  onerror: ((event: unknown) => void) | null = null;
  onclose: (() => void) | null = null;

  constructor(url: string) {
    this.url = url;
    queueMicrotask(() => {
      this.onopen?.();
    });
  }

  send(message: string): void {
    this.sentMessages.push(message);
  }

  close(): void {
    this.readyState = 3;
    this.onclose?.();
  }
}

function compactSource(source: string): string {
  return source.replace(/\s+/g, ' ').trim();
}

describe('multiplayer friend-test path characterization', () => {
  beforeEach(() => {
    vi.stubGlobal('WebSocket', WebSocketStub);
    vi.stubGlobal('localStorage', createLocalStorage({
      playerId: 'player_123',
      playerName: 'Player 123',
    }));
    clearTokens();
    vi.stubGlobal('fetch', vi.fn(async () => new Response('[]', {
      headers: { 'Content-Type': 'application/json' },
    })));
  });

  it('shows that lobby player slots are assigned generated connection ids instead of live socket identity', () => {
    const serverSource = compactSource(
      readFileSync(resolve(TEST_DIR, '../../../server/server.ts'), 'utf8'),
    );

    expect(serverSource).toContain('const lobbyConnectionId = connectionId ?? this.getConnectionIdForPlayer(hostId);');
    expect(serverSource).toContain('const lobbyConnectionId = connectionId ?? this.getConnectionIdForPlayer(playerId);');
    expect(serverSource).toContain('return `conn_${playerId}_${Date.now()}`;');
  });

  it('shows that start-game validation now requires deck identity in the payload and still does not launch the authoritative loop', () => {
    const serverSource = compactSource(
      readFileSync(resolve(TEST_DIR, '../../../server/server.ts'), 'utf8'),
    );

    expect(serverSource).toContain('Start game deck selection does not match lobby state');
    expect(serverSource).toContain('All players must select a legal deck before starting');
    expect(serverSource).toContain('this.sessionManager.createSession({');
    expect(serverSource).not.toMatch(/\n\s*session\.startGame\(/);
    expect(serverSource).not.toMatch(/\n\s*this\.sessionManager\.startSession\(/);
  });

  it('shows that authoritative commands carry player identity in the serialized command but the multiplayer envelope still omits top-level player identity', async () => {
    const manager = new MultiplayerManager({} as Game, () => 0.1234);
    await manager.connect();

    const ws = (manager as any).ws as WebSocketStub;
    (manager as any).currentLobby = {
      code: 'ABCD-1234',
      hostId: 'player_123',
      players: [],
      maxPlayers: 10,
      mapSize: 'small',
      mapSeed: 1,
      status: 'in_progress',
    };

    const sync = new MultiplayerBattleSync({
      multiplayerManager: manager,
      unitManager: {
        getUnitById: vi.fn(() => null),
        getAllUnits: vi.fn(() => []),
      },
      reinforcementManager: {
        processReinforcementCommand: vi.fn(),
      },
    } as any);

    sync.enableAuthoritativeSync('player_123');
    sync.sendMoveCommand(['unit-1'], 100, 200);

    const serializedCommand = (manager as any).ws.sentMessages.at(-1) as string;
    const envelope = JSON.parse(serializedCommand);
    const command = JSON.parse(envelope.command);

    expect(command.playerId).toBe('player_123');
    expect(envelope.type).toBe('game_command');
    expect(envelope.code).toBe('ABCD-1234');
    expect(envelope.playerId).toBe('player_123');
    expect(ws.sentMessages).toHaveLength(1);
  });
});
