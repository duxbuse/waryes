import type { UnitCategory } from '../../data/types';
import {
  resolveTextureEntry,
  type ResolvedTextureEntry,
  type TextureManifest,
  type TextureTier,
} from './textureManifest';

export type UnitTextureBindingStatus = 'resolved' | 'missing';

export type UnitTextureBindingSource = 'exact-unit' | 'category' | 'fallback';

export interface UnitTextureBindingOverrides {
  exactUnitTextureIds?: Record<string, string>;
}

export interface UnitTextureBinding {
  logicalTextureId: string;
  requestedTier: TextureTier;
  requestedCategory: string;
  bindingSource: UnitTextureBindingSource;
  status: UnitTextureBindingStatus;
  resolvedTier?: TextureTier;
  entry?: ResolvedTextureEntry['entry'];
}

const UNIT_CATEGORY_TEXTURE_IDS: Record<string, string> = {
  INF: 'unit.infantry.albedo',
  TNK: 'unit.tank.albedo',
  APC: 'unit.apc.albedo',
  ART: 'unit.artillery.albedo',
  AIR: 'unit.aircraft.albedo',
  HEL: 'unit.aircraft.albedo',
  REC: 'unit.recon.albedo',
  LOG: 'unit.transport.albedo',
  SUP: 'unit.support.albedo',
  TRN: 'unit.transport.albedo',
  AA: 'unit.anti-air.albedo',
};

const FALLBACK_UNIT_TEXTURE_ID = 'unit.infantry.albedo';

function isNonEmptyString(value: unknown): value is string {
  return typeof value === 'string' && value.trim().length > 0;
}

export function getUnitCategoryTextureId(category: UnitCategory | string): string {
  return UNIT_CATEGORY_TEXTURE_IDS[category] ?? FALLBACK_UNIT_TEXTURE_ID;
}

export function resolveUnitTextureBinding(
  manifest: TextureManifest,
  unit: { category: UnitCategory | string; unitDataId?: string },
  requestedTier: TextureTier,
  overrides: UnitTextureBindingOverrides = {}
): UnitTextureBinding {
  const exactUnitTextureId = unit.unitDataId ? overrides.exactUnitTextureIds?.[unit.unitDataId] : undefined;
  const categoryTextureId = getUnitCategoryTextureId(unit.category);
  const logicalTextureId = isNonEmptyString(exactUnitTextureId) ? exactUnitTextureId : categoryTextureId;
  const bindingSource: UnitTextureBindingSource = isNonEmptyString(exactUnitTextureId)
    ? 'exact-unit'
    : categoryTextureId === FALLBACK_UNIT_TEXTURE_ID && !(unit.category in UNIT_CATEGORY_TEXTURE_IDS)
      ? 'fallback'
      : 'category';

  const resolved = resolveTextureEntry(manifest, logicalTextureId, requestedTier);
  if (!resolved) {
    return {
      logicalTextureId,
      requestedTier,
      requestedCategory: unit.category,
      bindingSource,
      status: 'missing',
    };
  }

  return {
    logicalTextureId,
    requestedTier,
    requestedCategory: unit.category,
    bindingSource,
    status: 'resolved',
    resolvedTier: resolved.resolvedTier,
    entry: resolved.entry,
  };
}
