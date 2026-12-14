import { Color } from 'three';
import { getUrbanCityProfile, type UrbanCityProfile } from '@shared/maps/urban/urbanCityProfiles';

export interface UrbanCityAppearance {
  masonry: number;
  roof: number;
  grass: number;
  courtyard: number;
  trees: number;
}

const appearances: Record<NonNullable<UrbanCityProfile['palette']>, UrbanCityAppearance> = {
  humid: { masonry: 0xd2b696, roof: 0xa76046, grass: 0x517d4b, courtyard: 0x9f9f8d, trees: 0x557840 },
  arid: { masonry: 0xd5b17c, roof: 0x977f63, grass: 0xaba072, courtyard: 0xc9b187, trees: 0x828e51 },
  cool: { masonry: 0xa7afb2, roof: 0x637178, grass: 0x7e8e6e, courtyard: 0xa5aeb1, trees: 0x66845a },
  highland: { masonry: 0xcaa484, roof: 0x9d5a45, grass: 0x8c9065, courtyard: 0xb99c83, trees: 0x668257 },
};

export function getUrbanCityAppearance(id: string | undefined): UrbanCityAppearance | undefined {
  const palette = id && getUrbanCityProfile(id)?.palette;
  return palette ? appearances[palette] : undefined;
}

const color = new Color();
const sample = new Color();

export function blendUrbanCityColor(base: number, tint: number | undefined, weight = 0.60): number {
  if (tint === undefined) return base;
  return color.setHex(base).lerp(sample.setHex(tint), weight).getHex();
}
