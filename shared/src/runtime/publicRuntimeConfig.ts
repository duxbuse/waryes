export interface PublicRuntimeConfig {
  API_URL: string;
  WS_URL: string;
}

export interface PublicRuntimeConfigInput {
  requestOrigin?: string | URL | null;
  apiUrl?: string | null;
  wsUrl?: string | null;
}

function normalizeUrl(value: string | null | undefined): string | null {
  if (typeof value !== 'string') return null;
  const trimmed = value.trim();
  return trimmed.length > 0 ? trimmed : null;
}

function normalizeOrigin(origin: string | URL): string {
  return typeof origin === 'string' ? new URL(origin).origin : origin.origin;
}

function toWebSocketUrl(origin: string): string {
  if (origin.startsWith('https://')) {
    return origin.replace(/^https:/, 'wss:');
  }

  if (origin.startsWith('http://')) {
    return origin.replace(/^http:/, 'ws:');
  }

  return origin;
}

export function derivePublicRuntimeConfig(input: PublicRuntimeConfigInput): PublicRuntimeConfig {
  const explicitApiUrl = normalizeUrl(input.apiUrl);
  const explicitWsUrl = normalizeUrl(input.wsUrl);

  if (explicitApiUrl && explicitWsUrl) {
    return {
      API_URL: explicitApiUrl,
      WS_URL: explicitWsUrl,
    };
  }

  if (input.requestOrigin) {
    const origin = normalizeOrigin(input.requestOrigin);
    return {
      API_URL: origin,
      WS_URL: toWebSocketUrl(origin),
    };
  }

  throw new Error('Unable to derive public runtime config without a request origin or explicit URLs');
}

export function buildRuntimeConfigScript(config: PublicRuntimeConfig): string {
  return `window.APP_CONFIG = ${JSON.stringify(config, null, 2)};\n`;
}
