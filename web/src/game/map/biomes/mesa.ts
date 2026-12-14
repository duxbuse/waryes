import type { BiomeDetailProfile } from './detailProfile';

export const mesa: BiomeDetailProfile = {
  surface: {
    base: 0xd1a676,
    dark: 0x996747,
    light: 0xe8c792,
    forest: 0xb3986f,
    rock: 0xac694a,
    roughness: 0.94,
    grain: 'striated',
  },
  planting: [
    // Low juniper crowns anchor the sparse woodland patches.
    {
      form: 'shrub',
      zone: 'forest',
      spacing: 8,
      density: 0.78,
      height: [1.35, 3.6],
      radius: [1.1, 2.4],
      colors: [0x535b3b, 0x777d59],
    },
    {
      form: 'shrub',
      zone: 'forest-edge',
      spacing: 7,
      density: 0.60,
      height: [0.35, 1.05],
      radius: [0.45, 1.15],
      colors: [0x747b62, 0x939774],
    },
    {
      form: 'tussock',
      zone: 'open',
      spacing: 12,
      density: 0.29,
      height: [0.27, 0.74],
      radius: [0.25, 0.64],
      colors: [0xa88b52, 0xccaf76],
    },
    {
      form: 'rock',
      zone: 'slope',
      spacing: 8,
      density: 0.54,
      height: [0.40, 2.4],
      radius: [0.55, 2.1],
      colors: [0x8b5138, 0xc49973],
    },
    {
      form: 'tussock',
      zone: 'roadside',
      spacing: 6,
      density: 0.51,
      height: [0.22, 0.48],
      radius: [0.20, 0.46],
      colors: [0x98834f, 0xb9a36e],
    },
  ],
};
