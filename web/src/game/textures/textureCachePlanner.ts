import { getTextureTierEntries, type TextureManifest, type TextureTier } from './textureManifest';

export interface TextureCacheSnapshotEntry {
  url: string;
  bytes: number;
  sha256?: string;
}

export async function readBrowserTextureCacheEntries(cache: Cache): Promise<TextureCacheSnapshotEntry[]> {
  const entries: TextureCacheSnapshotEntry[] = [];

  for (const request of await cache.keys()) {
    const response = await cache.match(request);
    const bytes = Number(response?.headers.get('x-texture-bytes'));
    const sha256 = response?.headers.get('x-texture-sha256');
    if (!Number.isSafeInteger(bytes) || bytes <= 0 || !sha256) {
      continue;
    }

    const url = new URL(request.url);
    entries.push({ url: url.pathname + url.search, bytes, sha256 });
  }

  return entries;
}

export interface TextureCacheSource {
  listCachedEntries(): readonly TextureCacheSnapshotEntry[];
  getAvailableBytes?(): number | undefined;
}

export type TextureCacheEntryState = 'missing' | 'cached' | 'changed' | 'obsolete';
export type TextureCacheStatus = 'ready' | 'warming' | 'incomplete' | 'failed' | 'storage-limited';

export interface TextureCachePlanEntry {
  logicalTextureId?: string;
  url: string;
  bytes: number;
  state: TextureCacheEntryState;
  manifestSha256?: string;
  cachedSha256?: string;
  cachedBytes?: number;
}

export interface TextureCachePlan {
  tier: TextureTier;
  status: TextureCacheStatus;
  requiredBytes: number;
  cachedBytes: number;
  downloadBytes: number;
  obsoleteBytes: number;
  entries: readonly TextureCachePlanEntry[];
  errorMessage?: string;
}

function isFiniteNumber(value: unknown): value is number {
  return typeof value === 'number' && Number.isFinite(value) && value >= 0;
}

function indexCachedEntries(entries: readonly TextureCacheSnapshotEntry[]): Map<string, TextureCacheSnapshotEntry> {
  const indexed = new Map<string, TextureCacheSnapshotEntry>();

  for (const entry of entries) {
    indexed.set(entry.url, entry);
  }

  return indexed;
}

function sumBytes(entries: readonly { bytes: number }[]): number {
  return entries.reduce((total, entry) => total + entry.bytes, 0);
}

function determineStatus(plan: Pick<TextureCachePlan, 'downloadBytes'>, availableBytes: number | undefined): TextureCacheStatus {
  if (plan.downloadBytes === 0) {
    return 'ready';
  }

  if (!isFiniteNumber(availableBytes)) {
    return 'incomplete';
  }

  if (availableBytes < plan.downloadBytes) {
    return 'storage-limited';
  }

  return 'warming';
}

export function planTextureCache(
  manifest: TextureManifest,
  tier: TextureTier,
  cachedEntries: readonly TextureCacheSnapshotEntry[],
  availableBytes?: number | null
): TextureCachePlan {
  const manifestEntries = getTextureTierEntries(manifest, tier);
  const cachedByUrl = indexCachedEntries(cachedEntries);
  const plannedEntries: TextureCachePlanEntry[] = [];
  const matchedCachedUrls = new Set<string>();

  for (const entry of manifestEntries) {
    const cachedEntry = cachedByUrl.get(entry.url);

    if (!cachedEntry) {
      plannedEntries.push({
        logicalTextureId: entry.id,
        url: entry.url,
        bytes: entry.bytes,
        state: 'missing',
        manifestSha256: entry.sha256,
      });
      continue;
    }

    matchedCachedUrls.add(entry.url);

    if (cachedEntry.sha256 !== entry.sha256 || cachedEntry.bytes !== entry.bytes) {
      const changedEntry: TextureCachePlanEntry = {
        logicalTextureId: entry.id,
        url: entry.url,
        bytes: entry.bytes,
        state: 'changed',
        manifestSha256: entry.sha256,
        cachedBytes: cachedEntry.bytes,
      };

      if (cachedEntry.sha256) {
        changedEntry.cachedSha256 = cachedEntry.sha256;
      }

      plannedEntries.push(changedEntry);
      continue;
    }

    const cachedPlanEntry: TextureCachePlanEntry = {
      logicalTextureId: entry.id,
      url: entry.url,
      bytes: entry.bytes,
      state: 'cached',
      manifestSha256: entry.sha256,
      cachedBytes: cachedEntry.bytes,
    };

    if (cachedEntry.sha256) {
      cachedPlanEntry.cachedSha256 = cachedEntry.sha256;
    }

    plannedEntries.push(cachedPlanEntry);
  }

  for (const cachedEntry of cachedEntries) {
    if (matchedCachedUrls.has(cachedEntry.url)) {
      continue;
    }

    const obsoleteEntry: TextureCachePlanEntry = {
      url: cachedEntry.url,
      bytes: cachedEntry.bytes,
      state: 'obsolete',
      cachedBytes: cachedEntry.bytes,
    };

    if (cachedEntry.sha256) {
      obsoleteEntry.cachedSha256 = cachedEntry.sha256;
    }

    plannedEntries.push(obsoleteEntry);
  }

  const requiredBytes = sumBytes(manifestEntries);
  const cachedBytes = sumBytes(plannedEntries.filter((entry) => entry.state === 'cached'));
  const downloadBytes = sumBytes(plannedEntries.filter((entry) => entry.state === 'missing' || entry.state === 'changed'));
  const obsoleteBytes = sumBytes(plannedEntries.filter((entry) => entry.state === 'obsolete'));

  return {
    tier,
    status: determineStatus({ downloadBytes }, availableBytes ?? undefined),
    requiredBytes,
    cachedBytes,
    downloadBytes,
    obsoleteBytes,
    entries: plannedEntries,
  };
}

export function planTextureCacheFromSource(
  manifest: TextureManifest,
  tier: TextureTier,
  source: TextureCacheSource
): TextureCachePlan {
  try {
    const cachedEntries = source.listCachedEntries();
    const availableBytes = source.getAvailableBytes?.();
    return planTextureCache(manifest, tier, cachedEntries, availableBytes);
  } catch (error) {
    return {
      tier,
      status: 'failed',
      requiredBytes: 0,
      cachedBytes: 0,
      downloadBytes: 0,
      obsoleteBytes: 0,
      entries: [],
      errorMessage: error instanceof Error ? error.message : 'Unknown cache planner failure.',
    };
  }
}
