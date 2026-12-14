import { TEXTURE_CACHE_NAME } from '../../pwa/pwa';
import { withTextureCacheClearLock } from './textureCacheLocks';
import { planTextureCache, readBrowserTextureCacheEntries, type TextureCacheStatus } from './textureCachePlanner';
import {
  TEXTURE_MANIFEST,
  TEXTURE_TIERS,
  type TextureManifest,
  type TextureTier,
} from './textureManifest';

export interface TextureSettingsStorage {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
  removeItem(key: string): void;
}

export interface TextureCacheClearEnvironment {
  caches?: Pick<CacheStorage, 'delete'> | undefined;
}

export interface TextureSettingsEnvironment {
  caches?: Pick<CacheStorage, 'open'> | undefined;
  storage?: {
    estimate(): Promise<{ usage?: number; quota?: number } | undefined>;
  } | undefined;
  storageAdapter?: TextureSettingsStorage;
  selection?: TextureTier;
}

export interface TextureStorageSummary {
  selection: TextureTier;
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
export const DEFAULT_TEXTURE_TIER: TextureTier = 'high';
let sessionSelection: TextureTier | undefined;

function getBrowserCacheStorage(): CacheStorage | undefined {
  try {
    return globalThis.caches;
  } catch {
    return undefined;
  }
}

function isTextureTier(value: unknown): value is TextureTier {
  return TEXTURE_TIERS.includes(value as TextureTier);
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

function getSelectionFromStorage(storageAdapter?: TextureSettingsStorage): TextureTier {
  if (!storageAdapter && sessionSelection) return sessionSelection;
  try {
    const raw = (storageAdapter ?? globalThis.localStorage)?.getItem(STORAGE_KEY);
    if (!raw) return DEFAULT_TEXTURE_TIER;

    const parsed = JSON.parse(raw) as { selection?: unknown } | null;
    const selection = parsed?.selection;
    if (selection === 'medium' || selection === 'recommended') {
      saveSelectionToStorage(DEFAULT_TEXTURE_TIER, storageAdapter);
      return DEFAULT_TEXTURE_TIER;
    }
    if (isTextureTier(selection)) {
      return selection;
    }
  } catch {
    // A new session can use the default without browser storage.
  }

  return DEFAULT_TEXTURE_TIER;
}

function saveSelectionToStorage(selection: TextureTier, storageAdapter?: TextureSettingsStorage): void {
  try {
    const storage = storageAdapter ?? globalThis.localStorage;
    if (storage) {
      storage.setItem(STORAGE_KEY, JSON.stringify({ selection }));
      if (!storageAdapter) sessionSelection = undefined;
      return;
    }
  } catch {
    // Keep the player's selection for this session if browser storage is read-only.
  }
  if (!storageAdapter) sessionSelection = selection;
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

export function loadTextureQualitySelection(storageAdapter?: TextureSettingsStorage): TextureTier {
  return getSelectionFromStorage(storageAdapter);
}

export function saveTextureQualitySelection(
  selection: TextureTier,
  storageAdapter?: TextureSettingsStorage
): void {
  saveSelectionToStorage(selection, storageAdapter);
}

export function requestPersistentTextureStorage(): void {
  try {
    void globalThis.navigator?.storage?.persist?.().catch(() => undefined);
  } catch {
    // A denied persistence request does not prevent the current download.
  }
}

export async function readTextureStorageSummary(
  environment: TextureSettingsEnvironment = {},
  manifest: TextureManifest = TEXTURE_MANIFEST,
  cacheName: string = TEXTURE_CACHE_NAME
): Promise<TextureStorageSummary> {
  const selection = environment.selection ?? loadTextureQualitySelection(environment.storageAdapter);
  const withoutCache: TextureStorageSummary = {
    selection,
    activeTier: selection,
    cacheHealth: 'unknown',
    approxDownloadedBytes: 0,
    downloadProgressLabel: 'Texture cache status is unavailable.',
    statusLabel: 'Texture cache status unavailable.',
  };

  if (!environment.caches?.open) {
    return withoutCache;
  }

  try {
    const cache = await environment.caches.open(cacheName);
    const [cachedEntries, availableBytes] = await Promise.all([
      readBrowserTextureCacheEntries(cache),
      getAvailableBytes(environment),
    ]);

    const plan = planTextureCache(manifest, selection, cachedEntries, availableBytes);

    return {
      selection,
      activeTier: selection,
      cacheHealth: plan.status,
      approxDownloadedBytes: plan.cachedBytes,
      downloadProgressLabel:
        plan.downloadBytes === 0
          ? 'Download complete.'
          : `${formatBytes(plan.downloadBytes)} to download.`,
      statusLabel:
        plan.status === 'ready'
          ? `${formatTierLabel(selection)} textures are saved for later visits.`
          : plan.status === 'storage-limited'
            ? `Free up browser storage to download ${formatTierLabel(selection)} textures.`
            : `Apply to download ${formatTierLabel(selection)} textures.`,
    };
  } catch {
    return {
      ...withoutCache,
      cacheHealth: 'failed',
      downloadProgressLabel: 'Texture cache status failed to load.',
      statusLabel: 'Texture cache status failed to load.',
    };
  }
}

export function readBrowserTextureStorageSummary(selection: TextureTier): Promise<TextureStorageSummary> {
  return readTextureStorageSummary({
    caches: getBrowserCacheStorage(),
    storage: globalThis.navigator?.storage,
    selection,
  });
}

export async function getPreferredTextureTier(): Promise<TextureTier> {
  return loadTextureQualitySelection();
}

export async function clearDownloadedTextureCache(
  environment: TextureCacheClearEnvironment = { caches: getBrowserCacheStorage() },
  cacheName: string = TEXTURE_CACHE_NAME
): Promise<TextureCacheClearResult> {
  const caches = environment.caches;
  if (!caches?.delete) {
    return {
      cacheName,
      deleted: false,
      status: 'failed',
    };
  }

  try {
    const deleted = await withTextureCacheClearLock(cacheName, () => caches.delete(cacheName));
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
