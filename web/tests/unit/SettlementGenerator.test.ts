import { afterEach, describe, expect, it, vi } from 'vitest';
import { BUILDING_SPECS, type Settlement } from '../../src/data/types';
import { SettlementGenerator } from '../../src/game/map/SettlementGenerator';

describe('SettlementGenerator', () => {
  afterEach(() => {
    vi.restoreAllMocks();
  });

  it('does not use ambient Math.random for diagnostic placement logging', () => {
    const generator = new SettlementGenerator(42);
    const randomSpy = vi.spyOn(Math, 'random').mockImplementation(() => {
      throw new Error('ambient random should not be used');
    });
    vi.spyOn(console, 'log').mockImplementation(() => undefined);

    (generator as any).random = vi.fn(() => 0.5);

    const spec = BUILDING_SPECS.find(
      (entry) => entry.category === 'residential' && entry.allowedIn.includes('village')
    );

    expect(spec).toBeTruthy();

    const settlement = {
      id: 'settlement-1',
      name: 'Teststead',
      position: { x: 0, z: 0 },
      size: 'village',
      layoutType: 'organic',
      bounds: {
        minX: -200,
        maxX: 200,
        minZ: -200,
        maxZ: 200,
      },
      radius: 80,
      focalPoint: { x: 0, z: 0 },
      mainAxis: 0,
      entryPoints: [],
      buildings: [],
      streets: [],
      blockPool: [],
    } as Settlement;

    const building = (generator as any).placeBuilding(
      settlement,
      spec,
      'residential',
      [],
      'organic',
      1,
      settlement.bounds,
      undefined
    );

    expect(building).toBeTruthy();
    expect(randomSpy).not.toHaveBeenCalled();
  });
});
