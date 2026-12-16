import { describe, expect, it, vi } from 'vitest';
import { DeterministicRNG, gameRNG } from '@shared/utils/DeterministicRNG';
import { STARTER_DECKS } from '@shared/data/starterDecks';
import { Game } from '../../src/core/Game';

const zone = { minX: 0, maxX: 120, minZ: 0, maxZ: 120 };

function deploy(renderSeed: number) {
  const spawnUnit = vi.fn();
  const commanders = new Map();
  const game: Game = Object.assign(Object.create(Game.prototype), {
    commanders, deploymentRng: new DeterministicRNG(13579),
    unitManager: { spawnUnit }, getElevationAt: () => 0,
  });

  gameRNG.setSeed(renderSeed);
  const deck = game['getAIDeck']();
  game['deployAIUnits'](deck, 800, zone, 'enemy', 'enemy1', 0, 1);

  expect(gameRNG.getState()).toBe(renderSeed);
  expect(spawnUnit).toHaveBeenCalled();
  expect(commanders.get('enemy1')).toMatchObject({ id: 'enemy1', team: 'enemy' });
  return { deck: deck.id, units: spawnUnit.mock.calls, commanders };
}

describe('AI deployment', () => {
  it('opens an empty enemy side with a real deck, mounted infantry and reserves', () => {
    const game = Object.create(Game.prototype);
    const spawnUnit = vi.fn();
    Object.assign(game, {
      currentMap: { deploymentZones: [{ ...zone, team: 'enemy' }] },
      commanders: new Map(), deploymentRng: new DeterministicRNG(13579),
      getAIDeck: () => STARTER_DECKS[0], getElevationAt: () => 0, unitManager: { spawnUnit },
    });
    game.deployCPUs('enemy', []);
    expect(game.commanders.get('enemy1').deck).toBe(STARTER_DECKS[0]);
    expect(spawnUnit.mock.calls.some(([order]) => order.transportId)).toBe(true);
  });

  it('chooses the fallback deck and positions independently of the render RNG', () => {
    const previous = gameRNG.getState();
    try {
      const first = deploy(24680);
      const choice = new DeterministicRNG(13579).next();
      expect(first.deck).toBe(STARTER_DECKS[Math.floor(choice * STARTER_DECKS.length)]!.id);
      expect(deploy(4321)).toEqual(first);
    } finally {
      gameRNG.setState(previous);
    }
  });
});

it.each([1, 3])('reserves the human deployment slot with %i zones per team', count => {
  const game = Object.create(Game.prototype);
  const zones = (team: string) => Array.from({ length: count }, (_, index) => ({ team, index }));
  const cpu = { type: 'CPU', difficulty: 'Medium' };
  const deployAIUnits = vi.fn();
  Object.assign(game, {
    currentMap: { deploymentZones: [...zones('player'), ...zones('enemy')] },
    getAIDeck: vi.fn(), deployAIUnits,
  });
  game.deployCPUs('enemy', [cpu, cpu, cpu]);
  game.deployCPUs('player', [cpu, cpu, cpu]);
  const slots = deployAIUnits.mock.calls.map(([, , zone, , owner, slot, total]) => [owner, zone.index, slot, total]);
  expect(slots).toEqual(count === 1 ? [
    ['enemy1', 0, 0, 3], ['enemy2', 0, 1, 3], ['enemy3', 0, 2, 3],
    ['ally1', 0, 1, 4], ['ally2', 0, 2, 4], ['ally3', 0, 3, 4],
  ] : [
    ['enemy1', 0, 0, 1], ['enemy2', 1, 0, 1], ['enemy3', 2, 0, 1],
    ['ally1', 1, 0, 2], ['ally2', 2, 0, 1], ['ally3', 1, 1, 2],
  ]);
});
