import { TEXTURE_CACHE_NAME } from '../../pwa/pwa';
import {
  planTextureCache,
  type TextureCacheSnapshotEntry,
} from './textureCachePlanner';
import {
  TEXTURE_MANIFEST_FIXTURE,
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

export interface TextureWarmupService {
  warmupLowTierTextures(): Promise<TextureWarmupState>;
}

interface BrowserTextureWarmupEnvironment {
  caches?: CacheStorage;
  fetch?: typeof fetch;
  storage?: {
    estimate(): Promise<{ usage?: number; quota?: number } | undefined>;
  };
}

interface BrowserTextureWarmupOptions {
  manifest?: TextureManifest;
  cacheName?: string;
  environment?: BrowserTextureWarmupEnvironment;
}

function formatBytes(bytes: number): string {
  return `${bytes.toLocaleString('en-US')} bytes`;
}

function buildStateFromPlan(plan: ReturnType<typeof planTextureCache>, manifestVersion: string): TextureWarmupState {
  const state: TextureWarmupStatus =
    plan.status === 'ready'
      ? 'ready'
      : plan.status === 'warming'
        ? 'warming'
        : plan.status === 'failed'
          ? 'failed'
          : 'missing';

  let message = 'Low-tier textures are warming in the background.';
  if (state === 'ready') {
    message = 'Low-tier textures are ready for battle start.';
  } else if (state === 'missing') {
    message = 'Low-tier textures are missing from cache.';
  } else if (state === 'failed') {
    message = plan.errorMessage ?? 'Texture warmup failed.';
  } else if (state === 'warming' && plan.downloadBytes === 0) {
    message = 'Low-tier textures are already cached and warming has completed.';
  }

  return {
    tier: plan.tier,
    status: state,
    manifestVersion,
    requiredBytes: plan.requiredBytes,
    cachedBytes: plan.cachedBytes,
    downloadBytes: plan.downloadBytes,
    message,
  };
}

function buildViewModel(state: TextureWarmupState): TextureWarmupViewModel {
  if (state.status === 'ready') {
    return {
      headline: 'LOW-TIER TEXTURES ARE READY',
      detail: `Manifest ${state.manifestVersion} is fully cached. ${formatBytes(state.cachedBytes)} cached, match can start now.`,
      canStartMatch: true,
      stateClass: 'ready',
    };
  }

  if (state.status === 'warming') {
    return {
      headline: 'WARMING LOW-TIER TEXTURES',
      detail: `Manifest ${state.manifestVersion} is warming in the background. ${formatBytes(state.cachedBytes)} cached so far and ${formatBytes(state.downloadBytes)} still queued.`,
      canStartMatch: false,
      stateClass: 'warming',
    };
  }

  if (state.status === 'failed') {
    return {
      headline: 'LOW-TIER TEXTURE WARMUP FAILED',
      detail: state.message,
      canStartMatch: false,
      stateClass: 'failed',
    };
  }

  return {
    headline: 'LOW-TIER TEXTURES ARE MISSING',
    detail: `${state.message} ${formatBytes(state.downloadBytes)} remain before match start stays blocked.`,
    canStartMatch: false,
    stateClass: 'missing',
  };
}

async function readCachedEntriesFromBrowserCache(cache: Cache): Promise<readonly TextureCacheSnapshotEntry[]> {
  const entries: TextureCacheSnapshotEntry[] = [];
  const requests = await cache.keys();

  for (const request of requests) {
    const response = await cache.match(request);
    if (!response) {
      continue;
    }

    const bytesHeader = response.headers.get('x-texture-bytes');
    let bytes = Number(bytesHeader);
    if (!Number.isFinite(bytes) || bytes < 0) {
      const clone = response.clone();
      bytes = (await clone.arrayBuffer()).byteLength;
    }

    const sha256 = response.headers.get('x-texture-sha256') ?? undefined;
    entries.push({
      url: new URL(request.url).pathname,
      bytes,
      ...(sha256 ? { sha256 } : {}),
    });
  }

  return entries;
}

async function getAvailableBytes(environment: BrowserTextureWarmupEnvironment): Promise<number | undefined> {
  if (!environment.storage?.estimate) {
    return undefined;
  }

  try {
    const estimate = await environment.storage.estimate();
    if (!estimate) {
      return undefined;
    }

    if (typeof estimate.quota !== 'number' || typeof estimate.usage !== 'number') {
      return undefined;
    }

    return Math.max(0, estimate.quota - estimate.usage);
  } catch {
    return undefined;
  }
}

async function buildStateFromBrowserEnvironment(
  manifest: TextureManifest,
  cacheName: string,
  environment: BrowserTextureWarmupEnvironment,
): Promise<TextureWarmupState> {
  if (!environment.caches) {
    return {
      tier: 'low',
      status: 'missing',
      manifestVersion: manifest.version,
      requiredBytes: 0,
      cachedBytes: 0,
      downloadBytes: 0,
      message: 'Texture cache storage is unavailable in this browser.',
    };
  }

  try {
    const cache = await environment.caches.open(cacheName);
    const cachedEntries = await readCachedEntriesFromBrowserCache(cache);
    const availableBytes = await getAvailableBytes(environment);
    return buildStateFromPlan(planTextureCache(manifest, 'low', cachedEntries, availableBytes), manifest.version);
  } catch (error) {
    return {
      tier: 'low',
      status: 'failed',
      manifestVersion: manifest.version,
      requiredBytes: 0,
      cachedBytes: 0,
      downloadBytes: 0,
      message: error instanceof Error ? error.message : 'Unknown texture warmup failure.',
    };
  }
}

async function cacheTextureEntries(
  manifest: TextureManifest,
  cacheName: string,
  environment: BrowserTextureWarmupEnvironment,
): Promise<void> {
  const cache = await environment.caches?.open(cacheName);
  if (!cache || !environment.fetch) {
    return;
  }

  const currentState = await buildStateFromBrowserEnvironment(manifest, cacheName, environment);
  const currentPlan = planTextureCache(
    manifest,
    'low',
    currentState.status === 'ready' || currentState.status === 'warming' || currentState.status === 'missing'
      ? await readCachedEntriesFromBrowserCache(cache)
      : [],
  );

  const entriesToWarm = currentPlan.entries.filter((entry) => entry.state === 'missing' || entry.state === 'changed');

  for (const entry of entriesToWarm) {
    const response = await environment.fetch(entry.url);
    if (!response.ok) {
      throw new Error(`Failed to warm texture ${entry.url}: ${response.status} ${response.statusText}`.trim());
    }

    const headers = new Headers(response.headers);
    headers.set('x-texture-bytes', String(entry.bytes));
    if (entry.manifestSha256) {
      headers.set('x-texture-sha256', entry.manifestSha256);
    }

    const body = await response.clone().arrayBuffer();
    await cache.put(entry.url, new Response(body, {
      status: response.status,
      statusText: response.statusText,
      headers,
    }));
  }
}

export function describeLowTierTextureWarmupState(state: TextureWarmupState): TextureWarmupViewModel {
  return buildViewModel(state);
}

export function createBrowserTextureWarmupService(options: BrowserTextureWarmupOptions = {}): TextureWarmupService {
  const manifest = options.manifest ?? TEXTURE_MANIFEST_FIXTURE;
  const cacheName = options.cacheName ?? TEXTURE_CACHE_NAME;
  const environment: BrowserTextureWarmupEnvironment = options.environment ?? (globalThis as BrowserTextureWarmupEnvironment);

  return {
    async warmupLowTierTextures(): Promise<TextureWarmupState> {
      const initialState = await buildStateFromBrowserEnvironment(manifest, cacheName, environment);

      if (initialState.status === 'ready' || initialState.status === 'failed') {
        return initialState;
      }

      try {
        await cacheTextureEntries(manifest, cacheName, environment);
        return await buildStateFromBrowserEnvironment(manifest, cacheName, environment);
      } catch (error) {
        return {
          tier: 'low',
          status: 'failed',
          manifestVersion: manifest.version,
          requiredBytes: initialState.requiredBytes,
          cachedBytes: initialState.cachedBytes,
          downloadBytes: initialState.downloadBytes,
          message: error instanceof Error ? error.message : 'Unknown texture warmup failure.',
        };
      }
    },
  };
}
