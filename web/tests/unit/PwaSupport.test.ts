import { describe, expect, it, vi } from 'vitest';
import {
  APP_SHELL_CACHE_NAME,
  TEXTURE_CACHE_NAME,
  registerPwaServiceWorker,
} from '../../src/pwa/pwa';

describe('PWA support', () => {
  it('registers the service worker in production-like supported environments', async () => {
    const register = vi.fn().mockResolvedValue({ scope: '/' });

    const result = await registerPwaServiceWorker({
      isProductionLike: true,
      serviceWorkerContainer: {
        register,
      },
    });

    expect(register).toHaveBeenCalledWith('/service-worker.js', { scope: '/' });
    expect(result).toEqual({
      registered: true,
      scope: '/',
    });
  });

  it('skips service worker registration in development-like environments', async () => {
    const register = vi.fn();

    const result = await registerPwaServiceWorker({
      isProductionLike: false,
      serviceWorkerContainer: {
        register,
      },
    });

    expect(register).not.toHaveBeenCalled();
    expect(result).toEqual({
      registered: false,
      reason: 'development',
    });
  });

  it('skips service worker registration when the browser does not support it', async () => {
    const result = await registerPwaServiceWorker({
      isProductionLike: true,
    });

    expect(result).toEqual({
      registered: false,
      reason: 'unsupported',
    });
  });

  it('keeps app shell and texture cache names distinct', () => {
    expect(APP_SHELL_CACHE_NAME).not.toBe(TEXTURE_CACHE_NAME);
  });
});
