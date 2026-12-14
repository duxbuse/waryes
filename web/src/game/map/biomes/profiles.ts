import type { BiomeType } from '../../../data/types';
import type { BiomeDetailProfile } from './detailProfile';
import { cities } from './cities';
import { mesa } from './mesa';
import { mountains } from './mountains';
import { rainforest } from './rainforest';
import { tundra } from './tundra';

export const BIOME_DETAIL: Record<BiomeType, BiomeDetailProfile> = {
  cities,
  mesa,
  mountains,
  rainforest,
  tundra,
  plains: {
    surface: {
      base: 0x879758, dark: 0x687b48, light: 0xb4a86d,
      forest: 0x596747, rock: 0x807663, roughness: 0.95, grain: 'organic',
    },
    planting: [
      {
        form: 'broadleaf', zone: 'forest', spacing: 11, density: 0.76,
        height: [8, 16], radius: [2.6, 5.2], colors: [0x45613a, 0x778a4a],
      },
      {
        form: 'shrub', zone: 'forest-edge', spacing: 6, density: 0.62,
        height: [0.5, 1.7], radius: [0.6, 1.6], colors: [0x556e40, 0x818a50],
      },
      {
        form: 'tussock', zone: 'roadside', spacing: 6, density: 0.65,
        height: [0.3, 0.8], radius: [0.32, 0.85], colors: [0x758848, 0xa39c5e],
      },
    ],
  },
};
