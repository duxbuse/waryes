import type { TextureTier } from '../../textures/textureManifest';

export const COUNTRYSIDE_TEXTURE_SIZES = {
  high: { ground: 512, canopy: 256, hedge: 96 },
  low: { ground: 128, canopy: 64, hedge: 32 },
} as const satisfies Record<TextureTier, { ground: number; canopy: number; hedge: number }>;
