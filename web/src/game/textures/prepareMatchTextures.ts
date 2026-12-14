import type { TextureTier } from './textureManifest';
import type { TextureStorageSummary } from './textureSettings';
import type { TextureWarmupService, TextureWarmupState } from './textureWarmup';

export async function prepareMatchTextures(
  tier: TextureTier,
  service: Pick<TextureWarmupService, 'warmupTextureTier'>,
  onProgress?: (state: TextureWarmupState) => void,
): Promise<{ state: TextureWarmupState; notice?: string }> {
  const selected = await service.warmupTextureTier(tier, onProgress);
  if (selected.status === 'ready') return { state: selected };

  const low = tier === 'low' ? selected : await service.warmupTextureTier('low', onProgress);
  const fallback = low.status === 'ready' ? 'Using cached Low textures.' : 'Using Low textures on demand.';
  return { state: low, notice: `${selected.message} ${fallback}` };
}

export function prepareLiveMatchTextures(
  { activeTier, cacheHealth }: Pick<TextureStorageSummary, 'activeTier' | 'cacheHealth'>,
  service: Pick<TextureWarmupService, 'warmupTextureTier'>,
): { tier: TextureTier; notice?: string } {
  if (cacheHealth === 'ready' || activeTier === 'low') return { tier: activeTier };

  void service.warmupTextureTier(activeTier);
  return { tier: 'low', notice: 'High textures are still needed. Using Low for this match.' };
}
