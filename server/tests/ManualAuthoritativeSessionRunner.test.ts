import { describe, expect, it } from 'bun:test';
import { GamePhase } from '@shared/core/GamePhase';
import type { DeckData } from '@shared/data/types';
import { loadGameData } from '../game/ServerDataLoader.ts';
import { ManualAuthoritativeSessionRunner } from '../game/ManualAuthoritativeSessionRunner.ts';

function createDeck(id: string): DeckData {
  return {
    id,
    name: `${id} deck`,
    divisionId: 'division-alpha',
    activationPoints: 0,
    units: [],
  };
}

describe('ManualAuthoritativeSessionRunner', () => {
  it('starts a deterministic small session and advances an explicit number of ticks', async () => {
    await loadGameData();

    const runner = new ManualAuthoritativeSessionRunner({
      lobbyCode: 'manual-step',
      mapSeed: 42,
      mapSize: 'small',
      players: [
        {
          id: 'agent-1',
          name: 'Agent One',
          team: 'player',
          deckId: 'agent-deck',
          deck: createDeck('agent-deck'),
          ws: null,
          connected: true,
          lastSeen: Date.now(),
        },
        {
          id: 'ai-1',
          name: 'AI One',
          team: 'enemy',
          deckId: 'ai-deck',
          deck: createDeck('ai-deck'),
          ws: null,
          connected: true,
          lastSeen: Date.now(),
        },
      ],
    });

    const initialSnapshot = runner.start();
    expect(initialSnapshot.tick).toBe(0);
    expect(initialSnapshot.phase).toBe(GamePhase.Setup);
    expect(initialSnapshot.publicState.tick).toBe(0);
    expect(initialSnapshot.publicState.phase).toBe(GamePhase.Setup);
    expect(initialSnapshot.checksum).toBeNull();

    const steppedSnapshot = runner.advanceTicks(3);
    expect(steppedSnapshot.tick).toBe(3);
    expect(steppedSnapshot.phase).toBe(GamePhase.Setup);
    expect(steppedSnapshot.publicState.tick).toBe(3);
    expect(steppedSnapshot.publicState.phase).toBe(GamePhase.Setup);
    expect(typeof steppedSnapshot.checksum).toBe('number');
  });
});
