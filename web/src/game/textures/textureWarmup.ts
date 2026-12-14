import { TEXTURE_CACHE_NAME } from '../../pwa/pwa';
import { withTextureWarmupLock } from './textureCacheLocks';
import {
  planTextureCache,
  readBrowserTextureCacheEntries,
  type TextureCachePlanEntry,
} from './textureCachePlanner';
import {
  TEXTURE_MANIFEST,
  getTextureTierEntries,
  type TextureManifest,
  type TextureTier,
} from './textureManifest';

export type TextureWarmupStatus = 'ready' | 'warming' | 'missing' | 'failed';

export interface TextureWarmupState {
  tier: TextureTier;
  status: TextureWarmupStatus;
  manifestVersion: string;
  requiredBytes: number;
  cachedBytes: number;
  downloadBytes: number;
  message: string;
}

export interface TextureWarmupViewModel {
  headline: string;
  detail: string;
  canStartMatch: boolean;
  stateClass: string;
}

type ProgressListener = (state: TextureWarmupState) => void;

export interface TextureWarmupService {
  warmupTextureTier(tier: TextureTier, onProgress?: ProgressListener): Promise<TextureWarmupState>;
  warmupLowTierTextures(): Promise<TextureWarmupState>;
}

interface BrowserTextureWarmupEnvironment {
  caches?: CacheStorage;
  fetch?: typeof fetch;
  crypto?: Pick<Crypto, 'subtle'>;
  navigator?: Pick<Navigator, 'storage'>;
  storage?: Pick<StorageManager, 'estimate'>;
}

interface BrowserTextureWarmupOptions {
  manifest?: TextureManifest;
  cacheName?: string;
  environment?: BrowserTextureWarmupEnvironment;
}

interface PendingWarmup {
  promise: Promise<TextureWarmupState>;
  listeners: Set<ProgressListener>;
  latest: TextureWarmupState | undefined;
}

function formatBytes(bytes: number): string {
  return `${bytes.toLocaleString('en-US')} bytes`;
}

export function describeTextureWarmupState(state: TextureWarmupState): TextureWarmupViewModel {
  const tier = state.tier.toUpperCase();
  if (state.status === 'ready') {
    return {
      headline: `${tier}-TIER TEXTURES ARE READY`,
      detail: `${formatBytes(state.cachedBytes)} cached, match can start now.`,
      canStartMatch: true,
      stateClass: 'ready',
    };
  }

  if (state.status === 'warming') {
    return {
      headline: `WARMING ${tier}-TIER TEXTURES`,
      detail: `Textures are warming in the background. ${formatBytes(state.cachedBytes)} cached so far and ${formatBytes(state.downloadBytes)} still queued.`,
      canStartMatch: false,
      stateClass: 'warming',
    };
  }

  if (state.status === 'failed') {
    return {
      headline: `${tier}-TIER TEXTURE WARMUP FAILED`,
      detail: state.message,
      canStartMatch: false,
      stateClass: 'failed',
    };
  }

  return {
    headline: `${tier}-TIER TEXTURES ARE MISSING`,
    detail: `${state.message} ${formatBytes(state.downloadBytes)} remain before match start stays blocked.`,
    canStartMatch: false,
    stateClass: 'missing',
  };
}

export const describeLowTierTextureWarmupState = describeTextureWarmupState;

async function getAvailableBytes(environment: BrowserTextureWarmupEnvironment): Promise<number | undefined> {
  try {
    const storage = environment.storage ?? environment.navigator?.storage;
    const estimate = await storage?.estimate();
    if (typeof estimate?.quota === 'number' && typeof estimate.usage === 'number') {
      return Math.max(0, estimate.quota - estimate.usage);
    }
  } catch {
    // Storage estimates may be unavailable even when Cache Storage works.
  }
}

async function downloadTexture(
  cache: Cache,
  entry: TextureCachePlanEntry,
  environment: BrowserTextureWarmupEnvironment,
): Promise<void> {
  if (!environment.fetch || !environment.crypto?.subtle) {
    throw new Error('Texture downloads and verification are unavailable in this browser.');
  }

  const response = await environment.fetch(entry.url, { cache: 'no-store' });
  if (!response.ok) {
    throw new Error(`Could not download texture ${entry.logicalTextureId} (HTTP ${response.status}).`);
  }

  // Verify and store one file at a time so large packs are never buffered as a whole.
  const body = await response.arrayBuffer();
  const digest = await environment.crypto.subtle.digest('SHA-256', body);
  const sha256 = Array.from(new Uint8Array(digest), (byte) => byte.toString(16).padStart(2, '0')).join('');
  if (body.byteLength !== entry.bytes || sha256 !== entry.manifestSha256) {
    throw new Error(`Texture ${entry.logicalTextureId} failed its integrity check.`);
  }

  const headers = new Headers(response.headers);
  // The body is decoded and this URL identifies one verified variant.
  headers.delete('content-encoding');
  headers.delete('transfer-encoding');
  headers.delete('vary');
  headers.set('content-length', String(body.byteLength));
  headers.set('x-texture-bytes', String(body.byteLength));
  headers.set('x-texture-sha256', sha256);
  await cache.put(entry.url, new Response(body, { headers }));
}

async function warmupTier(
  tier: TextureTier,
  manifest: TextureManifest,
  cacheName: string,
  environment: BrowserTextureWarmupEnvironment,
  onProgress: ProgressListener,
): Promise<TextureWarmupState> {
  const label = tier.charAt(0).toUpperCase() + tier.slice(1);
  const requiredBytes = getTextureTierEntries(manifest, tier).reduce((total, entry) => total + entry.bytes, 0);
  let state: TextureWarmupState = {
    tier,
    status: 'warming',
    manifestVersion: manifest.version,
    requiredBytes,
    cachedBytes: 0,
    downloadBytes: requiredBytes,
    message: `Downloading ${tier}-tier textures.`,
  };

  function publish(update: Partial<TextureWarmupState>): TextureWarmupState {
    state = { ...state, ...update };
    onProgress(state);
    return state;
  }

  function ready(): TextureWarmupState {
    return publish({
      status: 'ready',
      cachedBytes: requiredBytes,
      downloadBytes: 0,
      message: `${label}-tier textures are ready for battle start.`,
    });
  }

  try {
    const cache = await environment.caches?.open(cacheName);
    if (!cache) {
      throw new Error('Texture cache storage is unavailable in this browser.');
    }

    const cachedEntries = await readBrowserTextureCacheEntries(cache);
    const plan = planTextureCache(manifest, tier, cachedEntries);
    if (plan.status === 'ready') {
      return ready();
    }

    state = { ...state, cachedBytes: plan.cachedBytes, downloadBytes: plan.downloadBytes };
    const available = await getAvailableBytes(environment);
    if (available !== undefined && available < plan.downloadBytes) {
      throw new Error(`Browser storage needs ${formatBytes(plan.downloadBytes)} free for ${tier}-tier textures.`);
    }

    publish({});
    for (const entry of plan.entries) {
      if (entry.state !== 'missing' && entry.state !== 'changed') {
        continue;
      }

      await downloadTexture(cache, entry, environment);
      const downloadBytes = state.downloadBytes - entry.bytes;
      if (downloadBytes === 0) {
        return ready();
      }
      publish({ cachedBytes: state.cachedBytes + entry.bytes, downloadBytes });
    }

    return ready();
  } catch (error) {
    const message = error instanceof Error ? error.message : 'Unknown texture warmup failure.';
    return publish({
      status: 'failed',
      message: error instanceof Error && error.name === 'QuotaExceededError'
        ? 'The browser ran out of storage for textures.'
        : message,
    });
  }
}

export function createBrowserTextureWarmupService(options: BrowserTextureWarmupOptions = {}): TextureWarmupService {
  const manifest = options.manifest ?? TEXTURE_MANIFEST;
  const cacheName = options.cacheName ?? TEXTURE_CACHE_NAME;
  const environment: BrowserTextureWarmupEnvironment = options.environment ?? globalThis;
  const pending = new Map<TextureTier, PendingWarmup>();

  function warmupTextureTier(tier: TextureTier, onProgress?: ProgressListener): Promise<TextureWarmupState> {
    const existing = pending.get(tier);
    if (existing) {
      if (onProgress) {
        existing.listeners.add(onProgress);
        if (existing.latest) {
          onProgress(existing.latest);
        }
      }
      return existing.promise;
    }

    const task: PendingWarmup = {
      listeners: new Set(onProgress ? [onProgress] : []),
      latest: undefined,
      promise: withTextureWarmupLock(cacheName, tier, async () => {
        try {
          return await warmupTier(tier, manifest, cacheName, environment, (state) => {
            task.latest = state;
            for (const listener of task.listeners) {
              listener(state);
            }
          });
        } finally {
          pending.delete(tier);
        }
      }),
    };
    pending.set(tier, task);
    return task.promise;
  }

  return {
    warmupTextureTier,
    warmupLowTierTextures: () => warmupTextureTier('low'),
  };
}
