import { describe, expect, it } from 'vitest';
import { deploymentBudget, planDeployment } from '@shared/ai/Deployment';
import { planOrders, chooseReinforcement } from '@shared/ai/PlayerAI';
import { STARTER_DECKS } from '@shared/data/starterDecks';
import { getUnitById } from '@shared/data/gameData';
import { DeterministicRNG } from '@shared/utils/DeterministicRNG';
import { CommandType } from '@shared/multiplayer/CommandProtocol';
import type { CaptureZone } from '@shared/data/types';

const zone = { minX: -85, maxX: 85, minZ: 105, maxZ: 145 };
function opening(divisionId: string, difficulty: keyof typeof deploymentBudget = 'Medium') {
  const deck = STARTER_DECKS.find(deck => deck.divisionId === divisionId)!;
  const args = { deck, budget: deploymentBudget[difficulty], difficulty, getUnitById, team: 'enemy' as const,
    ownerId: 'enemy1', zone, slotIndex: 0, totalSlots: 1, rng: new DeterministicRNG(42) };
  return planDeployment(args);
}

describe('CPU deck play', () => {
  it.each(STARTER_DECKS)('$name spends only its own cards and credits, without empty transports', deck => {
    for (const difficulty of ['Easy', 'Medium', 'Hard'] as const) {
      const { commander, units } = opening(deck.divisionId, difficulty);
      const stock: Record<string, number> = {};
      for (const card of deck.units) stock[card.unitId] = (stock[card.unitId] ?? 0) + card.quantity;
      let cost = 0;
      for (const { unitType, x, z } of units) {
        const data = getUnitById(unitType)!;
        expect(data.weapons.length, unitType).toBeGreaterThan(0);
        expect(stock[unitType]).toBeGreaterThan(0);
        stock[unitType] = stock[unitType]! - 1;
        cost += data.cost;
        expect(x).toBeGreaterThanOrEqual(zone.minX);
        expect(x).toBeLessThanOrEqual(zone.maxX);
        expect(z).toBeGreaterThanOrEqual(zone.minZ);
        expect(z).toBeLessThanOrEqual(zone.maxZ);
      }
      expect(commander.remaining).toEqual(stock);
      expect(commander.credits).toBeGreaterThanOrEqual(0);
      expect(commander.credits + cost).toBe(deploymentBudget[difficulty]);
    }
  });

  it('opens with mechanized infantry, specialist armour and fast scouts in the corresponding divisions', () => {
    const picks = (division: string) => opening(division).units.map(u => u.unitType);
    expect(picks('sdf_7th_mechanized')).toContain('sdf_centurion_apc');
    expect(picks('sdf_212th_heavy_armor')).toContain('sdf_bastion_mbt_hunter');
    expect(picks('vanguard_10th_scout')).toContain('vanguard_recon_bike');
    expect(picks('vanguard_8th_assault')).toContain('vanguard_swift_skimmer_fusion');
  });

  it('restores missing specialties from affordable stock without buying empty transports', () => {
    const truck = getUnitById('sdf_transport_truck')!;
    const scout = getUnitById('sdf_scout_walker')!;
    const specialist = getUnitById('sdf_centurion_apc')!;
    const available = [truck, scout, specialist];
    expect(chooseReinforcement(available, [], 'sdf_7th_mechanized')).toBe(specialist);
    expect(chooseReinforcement(available, [{ unitType: specialist.id }], 'sdf_7th_mechanized')).toBe(scout);
    expect(chooseReinforcement([truck], [], 'sdf_7th_mechanized')).toBeUndefined();
  });

  it('sends the quickest arrival to an empty objective and gives the rest a supporting order', () => {
    const zone = { x: 0, z: 0, objectiveX: 2, objectiveZ: 1, width: 5, height: 5, owner: 'neutral', pointsPerTick: 3 } as CaptureZone;
    const { orders } = planOrders({
      team: 'enemy', id: 'cpu', difficulty: 'Medium', zones: [zone],
      units: [{ ownerId: 'cpu', id: 'slow', x: 5, z: 0, speed: 1 }, { ownerId: 'cpu', id: 'fast', x: 10, z: 0, speed: 12 }],
    });
    expect(orders[0]).toMatchObject({ type: CommandType.Move, unitIds: ['fast'], targetX: 2, targetZ: 1 });
    expect(orders[1]).toMatchObject({ type: CommandType.AttackMove, unitIds: ['slow'] });
  });
});
