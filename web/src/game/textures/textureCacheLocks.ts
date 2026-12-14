import type { TextureTier } from './textureManifest';

interface LocalLockState {
  shared: Set<Promise<void>>;
  exclusive: Promise<void> | undefined;
}

const localLocks = new Map<string, LocalLockState>();

function withLocalLock<T>(name: string, mode: LockMode, operation: () => Promise<T>): Promise<T> {
  const state = localLocks.get(name) ?? { shared: new Set<Promise<void>>(), exclusive: undefined };
  localLocks.set(name, state);

  const preceding = mode === 'exclusive' ? [state.exclusive, ...state.shared] : [state.exclusive];
  const result = Promise.all(preceding).then(operation);
  const finished = result.then(() => undefined, () => undefined);
  if (mode === 'exclusive') {
    state.exclusive = finished;
  } else {
    state.shared.add(finished);
  }

  void finished.then(() => {
    state.shared.delete(finished);
    if (state.exclusive === finished) state.exclusive = undefined;
    if (state.shared.size === 0 && !state.exclusive) localLocks.delete(name);
  });
  return result;
}

async function withLock<T>(name: string, mode: LockMode, operation: () => Promise<T>): Promise<T> {
  let started = false;
  try {
    const locks = globalThis.navigator?.locks;
    if (locks) {
      return await locks.request(name, { mode }, () => {
        started = true;
        return operation();
      });
    }
  } catch (error) {
    if (started) throw error;
  }
  return withLocalLock(name, mode, operation);
}

export function withTextureWarmupLock<T>(cacheName: string, tier: TextureTier, operation: () => Promise<T>): Promise<T> {
  return withLock(`${cacheName}:write`, 'shared', () => withLock(`${cacheName}:tier:${tier}`, 'exclusive', operation));
}

export function withTextureCacheClearLock<T>(cacheName: string, operation: () => Promise<T>): Promise<T> {
  return withLock(`${cacheName}:write`, 'exclusive', operation);
}
