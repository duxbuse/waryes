import type { BiomeDetailProfile } from './detailProfile';

export const rainforest: BiomeDetailProfile = {
  surface: {
    base: 0x566749,
    dark: 0x3b3827,
    light: 0x927457,
    forest: 0x424a32,
    rock: 0x755744,
    roughness: 0.93,
    grain: 'organic',
  },
  planting: [
    {
      form: 'broadleaf', zone: 'forest', spacing: 12, density: 0.87,
      height: [14, 27], radius: [4.8, 8.2], colors: [0x2a5030, 0x64863e],
    },
    {
      form: 'palm', zone: 'forest', spacing: 28, density: 0.68,
      height: [10, 19], radius: [3.0, 5.1], colors: [0x426b38, 0x819d4c],
    },
    {
      form: 'broadleaf', zone: 'forest-edge', spacing: 15, density: 0.57,
      height: [6, 13], radius: [2.8, 4.8], colors: [0x3e6231, 0x748c44],
    },
    {
      form: 'fern', zone: 'forest-edge', spacing: 7, density: 0.72,
      height: [0.6, 1.7], radius: [0.7, 1.9], colors: [0x427536, 0x819f4b],
    },
    {
      form: 'fern', zone: 'forest', spacing: 9, density: 0.48,
      height: [0.5, 1.5], radius: [0.8, 1.7], colors: [0x35592e, 0x668c43],
    },
    {
      form: 'shrub', zone: 'roadside', spacing: 12, density: 0.52,
      height: [0.6, 1.8], radius: [0.7, 1.9], colors: [0x436532, 0x7e8b42],
    },
    {
      form: 'shrub', zone: 'open', spacing: 23, density: 0.27,
      height: [0.6, 2.2], radius: [0.8, 2.2], colors: [0x446033, 0x778841],
    },
  ],
};
