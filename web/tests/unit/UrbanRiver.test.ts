import { describe, expect, it } from 'vitest';
import { isUrbanRiverPoint, sampleUrbanRiver } from '@shared/maps/urban/urbanRiver';
import type { UrbanRiver } from '@shared/data/types';

const river: UrbanRiver = {
  stage: 2,
  sections: [
    { x: -50, north: -9, south: 3 },
    { x: 0, north: 1, south: 19 },
    { x: 70, north: 0, south: 14 },
  ],
};

describe('Urban river channel', () => {
  it('interpolates both banks between independently sampled cross sections', () => {
    expect(sampleUrbanRiver(river, -25)).toEqual({ north: -4, south: 11 });
    expect(sampleUrbanRiver(river, 35)).toEqual({ north: 0.5, south: 16.5 });
    expect(sampleUrbanRiver(river, 70)).toEqual({ north: 0, south: 14 });
  });

  it('contains only locations between the two banks and inside the surveyed river length', () => {
    expect(isUrbanRiverPoint(river, -25, 4)).toBe(true);
    expect(isUrbanRiverPoint(river, -25, 12)).toBe(false);
    expect(isUrbanRiverPoint(river, 70, 14)).toBe(true);
    expect(isUrbanRiverPoint(river, 71, 4)).toBe(false);
    expect(sampleUrbanRiver({ ...river, sections: [] }, 0)).toBeUndefined();
  });
});
