import type { BiomeDetailProfile } from './detailProfile';

export const tundra: BiomeDetailProfile = {
  surface: {
    base: 0x939580,
    dark: 0x585348,
    light: 0xbabeb0,
    forest: 0x707a59,
    rock: 0x777e80,
    roughness: 0.96,
    grain: 'frost',
    snow: { color: 0xdbe2e1, start: 0.70, end: 0.96 },
  },
  planting: [
    // Low willow and dwarf birch in sheltered pockets.
    {
      form: 'shrub', zone: 'forest', spacing: 4, density: 0.72,
      height: [0.38, 0.95], radius: [0.48, 1.35], colors: [0x586443, 0x899167],
      maxElevation: 0.73,
    },
    // Tawny cottongrass on the margins of the moister ground.
    {
      form: 'tussock', zone: 'forest-edge', spacing: 4.8, density: 0.74,
      height: [0.15, 0.36], radius: [0.22, 0.55], colors: [0x77794e, 0xb2a26d],
      maxElevation: 0.82,
    },
    {
      form: 'tussock', zone: 'open', spacing: 7.6, density: 0.62,
      height: [0.12, 0.31], radius: [0.18, 0.43], colors: [0x797b55, 0xa99a6f],
      maxElevation: 0.67,
    },
    {
      form: 'rock', zone: 'slope', spacing: 10, density: 0.54,
      height: [0.22, 0.92], radius: [0.35, 1.38], colors: [0x636b6d, 0xa3a79a],
    },
    {
      form: 'rock', zone: 'roadside', spacing: 6.5, density: 0.72,
      height: [0.12, 0.42], radius: [0.22, 0.66], colors: [0x6d7371, 0x95988e],
    },
    {
      form: 'tussock', zone: 'roadside', spacing: 5.5, density: 0.58,
      height: [0.14, 0.33], radius: [0.20, 0.54], colors: [0x717650, 0xa59b67],
      maxElevation: 0.72,
    },
  ],
};
