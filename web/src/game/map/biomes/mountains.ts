import type { BiomeDetailProfile } from './detailProfile';

export const mountains: BiomeDetailProfile = {
  surface: {
    base: 0x78835b,
    dark: 0x555e43,
    light: 0xa39c69,
    forest: 0x495741,
    rock: 0x777b7d,
    roughness: 0.96,
    grain: 'grit',
    snow: { color: 0xd8dfe2, start: 0.75, end: 0.94 },
  },
  planting: [
    {
      form: 'conifer', zone: 'forest', spacing: 12, density: 0.76,
      height: [12, 22], radius: [2.4, 4.2], colors: [0x304938, 0x567054],
      maxElevation: 0.67,
    },
    {
      form: 'conifer', zone: 'forest-edge', spacing: 15, density: 0.44,
      height: [3.5, 9], radius: [1.5, 2.8], colors: [0x3c5540, 0x647457],
      maxElevation: 0.74,
    },
    {
      form: 'rock', zone: 'slope', spacing: 8, density: 0.56,
      height: [0.28, 1.9], radius: [0.45, 2.3], colors: [0x666767, 0x9c9b93],
      maxElevation: 0.93,
    },
    {
      form: 'tussock', zone: 'open', spacing: 8, density: 0.37,
      height: [0.23, 0.65], radius: [0.3, 0.78], colors: [0x69714c, 0x99946a],
      maxElevation: 0.78,
    },
    {
      form: 'shrub', zone: 'roadside', spacing: 11, density: 0.35,
      height: [0.36, 0.97], radius: [0.55, 1.25], colors: [0x556348, 0x7c8360],
      maxElevation: 0.68,
    },
  ],
};
