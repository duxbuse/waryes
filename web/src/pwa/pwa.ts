export const PWA_MANIFEST_PATH = '/manifest.webmanifest';
export const SERVICE_WORKER_PATH = '/service-worker.js';

export const APP_SHELL_CACHE_NAME = 'stellar-siege-app-shell-v1';
export const TEXTURE_CACHE_NAME = 'stellar-siege-texture-pack-v1';

export interface PwaServiceWorkerRegistration {
  scope: string;
}

export interface PwaServiceWorkerContainer {
  register(scriptUrl: string, options?: { scope?: string }): Promise<PwaServiceWorkerRegistration>;
}

export interface PwaRegistrationEnvironment {
  isProductionLike: boolean;
  serviceWorkerContainer?: PwaServiceWorkerContainer | undefined;
}

export interface PwaRegistrationResult {
  registered: boolean;
  reason?: 'development' | 'unsupported' | 'failed';
  scope?: string;
  errorMessage?: string;
}

export async function registerPwaServiceWorker(
  environment: PwaRegistrationEnvironment
): Promise<PwaRegistrationResult> {
  if (!environment.isProductionLike) {
    return {
      registered: false,
      reason: 'development',
    };
  }

  if (!environment.serviceWorkerContainer) {
    return {
      registered: false,
      reason: 'unsupported',
    };
  }

  try {
    const registration = await environment.serviceWorkerContainer.register(SERVICE_WORKER_PATH, { scope: '/' });

    return {
      registered: true,
      scope: registration.scope,
    };
  } catch (error) {
    return {
      registered: false,
      reason: 'failed',
      errorMessage: error instanceof Error ? error.message : 'Unknown service worker registration failure.',
    };
  }
}
