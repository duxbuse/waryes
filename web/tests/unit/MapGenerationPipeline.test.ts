import { describe, expect, it } from 'vitest';
import { createMapGenerationDraft, runMapGenerationPasses } from '../../src/game/map/MapGenerationPipeline';

describe('MapGenerationPipeline', () => {
  it('creates empty draft collections', () => {
    const draft = createMapGenerationDraft();

    expect(draft.terrain).toEqual([]);
    expect(draft.deploymentZones).toEqual([]);
    expect(draft.settlements).toEqual([]);
    expect(draft.roads).toEqual([]);
    expect(draft.intersections).toEqual([]);
    expect(draft.captureZones).toEqual([]);
    expect(draft.entryPoints).toEqual([]);
    expect(draft.resupplyPoints).toEqual([]);
    expect(draft.waterBodies).toEqual([]);
    expect(draft.bridges).toEqual([]);
    expect(draft.terrainFeatures).toEqual([]);
    expect(draft.settlementBuildings).toEqual([]);
    expect(draft.roadBuildings).toEqual([]);
    expect(draft.buildings).toEqual([]);
  });

  it('runs passes in order against the same draft', () => {
    const visitLog: string[] = [];
    const draft = { visitLog, total: 0 };

    runMapGenerationPasses(draft, [
      (state) => {
        state.visitLog.push('terrain');
        state.total += 1;
      },
      (state) => {
        state.visitLog.push(`water:${state.total}`);
        state.total += 10;
      },
      (state) => {
        state.visitLog.push(`settlements:${state.total}`);
      },
    ]);

    expect(visitLog).toEqual(['terrain', 'water:1', 'settlements:11']);
    expect(draft.total).toBe(11);
  });
});
