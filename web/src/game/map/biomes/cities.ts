import type { BiomeDetailProfile } from './detailProfile';

export const cities: BiomeDetailProfile = {
  surface: {
    base: 0x787b70,
    dark: 0x565852,
    light: 0xa39b89,
    forest: 0x626b44,
    rock: 0x807e74,
    roughness: 0.91,
    grain: 'paving',
  },
  planting: [
    {
      form: 'broadleaf', zone: 'forest', spacing: 13, density: 0.74,
      height: [7, 14], radius: [2.6, 4.9], colors: [0x4d6640, 0x7b8a4e],
    },
    {
      form: 'broadleaf', zone: 'roadside', spacing: 22, density: 0.54,
      height: [5, 10], radius: [1.8, 3.4], colors: [0x526d45, 0x85934f],
    },
    {
      form: 'shrub', zone: 'forest-edge', spacing: 8, density: 0.49,
      height: [0.5, 1.4], radius: [0.55, 1.25], colors: [0x53683d, 0x828747],
    },
    {
      form: 'tussock', zone: 'roadside', spacing: 8, density: 0.31,
      height: [0.15, 0.45], radius: [0.22, 0.55], colors: [0x777d47, 0x9a8e5d],
    },
    {
      form: 'tussock', zone: 'open', spacing: 14, density: 0.24,
      height: [0.18, 0.55], radius: [0.28, 0.7], colors: [0x717849, 0xa19865],
    },
  ],
};
