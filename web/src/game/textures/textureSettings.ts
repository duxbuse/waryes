import { TEXTURE_CACHE_NAME } from '../../pwa/pwa';
import { planTextureCache, type TextureCacheStatus } from './textureCachePlanner';
import {
  TEXTURE_MANIFEST_FIXTURE,
  TEXTURE_TIERS,
  type TextureManifest,
  type TextureTier,
} from './textureManifest';

export type TextureQualitySelection = 'recommended' | TextureTier;

export interface TextureRecommendationSignals {
  preference?: TextureQualitySelection | null | undefined;
  connection?: {
    saveData?: boolean;
    effectiveType?: string | null;
    downlink?: number | null;
  } | null | undefined;
  deviceMemory?: number | null | undefined;
  storage?: {
    usage?: number | null;
    quota?: number | null;
  } | null | undefined;
  cachedTiers?: readonly TextureTier[] | null | undefined;
}

export interface TextureSettingsStorage {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
  removeItem(key: string): void;
}

export interface TextureCacheClearEnvironment {
  caches?: Pick<CacheStorage, 'delete'>;
}

export interface TextureSettingsEnvironment {
  caches?: Pick<CacheStorage, 'open'>;
  storage?: {
    estimate(): Promise<{ usage?: number; quota?: number } | undefined>;
  };
  connection?: {
    saveData?: boolean;
    effectiveType?: string | null;
    downlink?: number | null;
  } | null;
  deviceMemory?: number | null;
  storageAdapter?: TextureSettingsStorage;
}

export interface TextureStorageSummary {
  selection: TextureQualitySelection;
  recommendedTier: TextureTier;
  activeTier: TextureTier;
  cacheHealth: TextureCacheStatus | 'unknown';
  approxDownloadedBytes: number;
  downloadProgressLabel: string;
  statusLabel: string;
}

export interface TextureCacheClearResult {
  cacheName: string;
  deleted: boolean;
  status: 'cleared' | 'missing' | 'failed';
}

const STORAGE_KEY = 'stellarSiegeTextureSettings';
const DEFAULT_RECOMMENDED_TIER: TextureTier = 'low';
const MEDIUM_STORAGE_THRESHOLD = 80_000;
const HIGH_STORAGE_THRESHOLD = 140_000;

function getStorageAdapter(storageAdapter?: TextureSettingsStorage): TextureSettingsStorage | undefined {
  if (storageAdapter) {
    return storageAdapter;
  }

  if (typeof localStorage === 'undefined') {
    return undefined;
  }

  return localStorage;
}

function isTextureTier(value: unknown): value is TextureTier {
  return TEXTURE_TIERS.includes(value as TextureTier);
}

function isTextureQualitySelection(value: unknown): value is TextureQualitySelection {
  return value === 'recommended' || isTextureTier(value);
}

function isFiniteNonNegativeNumber(value: unknown): value is number {
  return typeof value === 'number' && Number.isFinite(value) && value >= 0;
}

function formatTierLabel(tier: TextureTier): string {
  return tier.charAt(0).toUpperCase() + tier.slice(1);
}

function formatBytes(bytes: number): string {
  return `${bytes.toLocaleString('en-US')} bytes`;
}

function getSelectionFromStorage(storageAdapter?: TextureSettingsStorage): TextureQualitySelection {
  const storage = getStorageAdapter(storageAdapter);
  if (!storage) {
    return 'recommended';
  }

  try {
    const raw = storage.getItem(STORAGE_KEY);
    if (!raw) {
      return 'recommended';
    }

    const parsed = JSON.parse(raw) as { selection?: unknown } | unknown;
    if (typeof parsed === 'object' && parsed !== null && isTextureQualitySelection((parsed as { selection?: unknown }).selection)) {
      return (parsed as { selection: TextureQualitySelection }).selection;
    }
  } catch {
    return 'recommended';
  }

  return 'recommended';
}

function saveSelectionToStorage(selection: TextureQualitySelection, storageAdapter?: TextureSettingsStorage): void {
  const storage = getStorageAdapter(storageAdapter);
  if (!storage) {
    return;
  }

  storage.setItem(STORAGE_KEY, JSON.stringify({ selection }));
}

function deriveCandidateTier(signals: TextureRecommendationSignals): TextureTier {
  const connection = signals.connection;
  const storage = signals.storage;
  const deviceMemory = signals.deviceMemory;

  if (!connection || connection.saveData) {
    return DEFAULT_RECOMMENDED_TIER;
  }

  const effectiveType = (connection.effectiveType ?? '').toLowerCase();
  if (effectiveType === 'slow-2g' || effectiveType === '2g' || effectiveType === '3g') {
    return DEFAULT_RECOMMENDED_TIER;
  }

  if (isFiniteNonNegativeNumber(deviceMemory) && deviceMemory <= 2) {
    return DEFAULT_RECOMMENDED_TIER;
  }

  if (!storage || !isFiniteNonNegativeNumber(storage.usage) || !isFiniteNonNegativeNumber(storage.quota)) {
    return DEFAULT_RECOMMENDED_TIER;
  }

  const availableBytes = Math.max(0, storage.quota - storage.usage);
  if (availableBytes < MEDIUM_STORAGE_THRESHOLD) {
    return DEFAULT_RECOMMENDED_TIER;
  }

  if (availableBytes < HIGH_STORAGE_THRESHOLD) {
    return 'medium';
  }

  if (!isFiniteNonNegativeNumber(connection.downlink) || connection.downlink < 5) {
    return 'medium';
  }

  if (!isFiniteNonNegativeNumber(deviceMemory) || deviceMemory < 4) {
    return 'medium';
  }

  return 'high';
}

function preferCachedTier(candidate: TextureTier, cachedTiers?: readonly TextureTier[] | null): TextureTier {
  const cached = new Set(cachedTiers ?? []);
  if (cached.has(candidate)) {
    return candidate;
  }

  if (candidate === 'high' && cached.has('medium')) {
    return 'medium';
  }

  if ((candidate === 'high' || candidate === 'medium') && cached.has('low')) {
    return 'low';
  }

  return candidate;
}

async function readCachedEntriesFromBrowserCache(cache: Cache): Promise<Array<{ url: string; bytes: number; sha256?: string }>> {
  const entries: Array<{ url: string; bytes: number; sha256?: string }> = [];
  const requests = await cache.keys();

  for (const request of requests) {
    const response = await cache.match(request);
    if (!response) {
      continue;
    }

    const bytesHeader = response.headers.get('x-texture-bytes');
    let bytes = Number(bytesHeader);
    if (!Number.isFinite(bytes) || bytes < 0) {
      bytes = (await response.clone().arrayBuffer()).byteLength;
    }

    const record: { url: string; bytes: number; sha256?: string } = {
      url: new URL(request.url).pathname,
      bytes,
    };

    const sha256 = response.headers.get('x-texture-sha256');
    if (sha256) {
      record.sha256 = sha256;
    }

    entries.push(record);
  }

  return entries;
}

async function getAvailableBytes(environment: TextureSettingsEnvironment): Promise<number | undefined> {
  if (!environment.storage?.estimate) {
    return undefined;
  }

  try {
    const estimate = await environment.storage.estimate();
    if (!estimate || !isFiniteNonNegativeNumber(estimate.usage) || !isFiniteNonNegativeNumber(estimate.quota)) {
      return undefined;
    }

    return Math.max(0, estimate.quota - estimate.usage);
  } catch {
    return undefined;
  }
}

export function loadTextureQualitySelection(storageAdapter?: TextureSettingsStorage): TextureQualitySelection {
  return getSelectionFromStorage(storageAdapter);
}

export function saveTextureQualitySelection(
  selection: TextureQualitySelection,
  storageAdapter?: TextureSettingsStorage
): void {
  saveSelectionToStorage(selection, storageAdapter);
}

export function resolveRecommendedTextureTier(signals: TextureRecommendationSignals): TextureTier {
  if (signals.preference && signals.preference !== 'recommended' && isTextureTier(signals.preference)) {
    return signals.preference;
  }

  const candidate = deriveCandidateTier(signals);
  return preferCachedTier(candidate, signals.cachedTiers);
}

export async function readTextureStorageSummary(
  environment: TextureSettingsEnvironment = {},
  manifest: TextureManifest = TEXTURE_MANIFEST_FIXTURE,
  cacheName: string = TEXTURE_CACHE_NAME
): Promise<TextureStorageSummary> {
  const selection = loadTextureQualitySelection(environment.storageAdapter);
  const cacheHealthFallback: TextureCacheStatus | 'unknown' = 'unknown';

  if (!environment.caches?.open) {
    const recommendedTier = resolveRecommendedTextureTier({
      preference: selection,
      connection: environment.connection,
      deviceMemory: environment.deviceMemory,
      cachedTiers: [],
    });

    return {
      selection,
      recommendedTier,
      activeTier: selection === 'recommended' ? recommendedTier : selection,
      cacheHealth: cacheHealthFallback,
      approxDownloadedBytes: 0,
      downloadProgressLabel: 'Texture cache status is unavailable.',
      statusLabel: 'Texture cache status unavailable.',
    };
  }

  try {
    const cache = await environment.caches.open(cacheName);
    const cachedEntries = await readCachedEntriesFromBrowserCache(cache);
    const availableBytes = await getAvailableBytes(environment);

    const cachedTiers = TEXTURE_TIERS.filter((tier) => {
      const plan = planTextureCache(manifest, tier, cachedEntries, availableBytes);
      return plan.downloadBytes === 0;
    });

    const recommendedTier = resolveRecommendedTextureTier({
      preference: selection,
      connection: environment.connection,
      deviceMemory: environment.deviceMemory,
      storage: availableBytes === undefined ? undefined : { usage: 0, quota: availableBytes },
      cachedTiers,
    });

    const activeTier = selection === 'recommended' ? recommendedTier : selection;
    const plan = planTextureCache(manifest, activeTier, cachedEntries, availableBytes);

    return {
      selection,
      recommendedTier,
      activeTier,
      cacheHealth: plan.status,
      approxDownloadedBytes: plan.cachedBytes,
      downloadProgressLabel:
        plan.status === 'warming'
          ? `${formatBytes(plan.downloadBytes)} still queued.`
          : plan.status === 'storage-limited'
            ? 'Storage is too tight for the selected tier.'
            : plan.status === 'incomplete'
              ? 'Cache health is incomplete.'
              : 'Texture cache is available.',
      statusLabel:
        plan.status === 'ready'
          ? `Texture cache is available for ${formatTierLabel(activeTier)}.`
          : plan.status === 'warming'
            ? `Texture cache is warming for ${formatTierLabel(activeTier)}.`
            : plan.status === 'storage-limited'
              ? `Texture cache is storage-limited for ${formatTierLabel(activeTier)}.`
              : `Texture cache is ${plan.status} for ${formatTierLabel(activeTier)}.`,
    };
  } catch {
    const recommendedTier = resolveRecommendedTextureTier({
      preference: selection,
      connection: environment.connection,
      deviceMemory: environment.deviceMemory,
      cachedTiers: [],
    });

    return {
      selection,
      recommendedTier,
      activeTier: selection === 'recommended' ? recommendedTier : selection,
      cacheHealth: 'failed',
      approxDownloadedBytes: 0,
      downloadProgressLabel: 'Texture cache status failed to load.',
      statusLabel: 'Texture cache status failed to load.',
    };
  }
}

export async function clearDownloadedTextureCache(
  environment: TextureCacheClearEnvironment = {},
  cacheName: string = TEXTURE_CACHE_NAME
): Promise<TextureCacheClearResult> {
  if (!environment.caches?.delete) {
    return {
      cacheName,
      deleted: false,
      status: 'failed',
    };
  }

  try {
    const deleted = await environment.caches.delete(cacheName);
    return {
      cacheName,
      deleted,
      status: deleted ? 'cleared' : 'missing',
    };
  } catch {
    return {
      cacheName,
      deleted: false,
      status: 'failed',
    };
  }
}
