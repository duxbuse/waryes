import { existsSync, readFileSync, statSync } from 'node:fs';
import { extname, relative, resolve } from 'node:path';
import { buildRuntimeConfigScript, derivePublicRuntimeConfig } from '@shared/runtime/publicRuntimeConfig';

export { buildRuntimeConfigScript, derivePublicRuntimeConfig } from '@shared/runtime/publicRuntimeConfig';

export interface ServePublicAssetOptions {
  distDir?: string;
  env?: NodeJS.ProcessEnv;
  request: Request;
}

const DEFAULT_DIST_DIR = resolve(import.meta.dir, '../web/dist');

function contentTypeFor(filePath: string): string {
  switch (extname(filePath).toLowerCase()) {
    case '.html':
      return 'text/html; charset=utf-8';
    case '.js':
      return 'application/javascript; charset=utf-8';
    case '.css':
      return 'text/css; charset=utf-8';
    case '.json':
      return 'application/json; charset=utf-8';
    case '.svg':
      return 'image/svg+xml';
    case '.ico':
      return 'image/x-icon';
    case '.png':
      return 'image/png';
    case '.webmanifest':
      return 'application/manifest+json; charset=utf-8';
    default:
      return 'application/octet-stream';
  }
}

function safeResolve(distDir: string, pathname: string): string | null {
  const root = resolve(distDir);
  const resolved = resolve(root, `.${pathname}`);
  const pathRelative = relative(root, resolved);

  if (pathRelative.startsWith('..') || pathRelative.includes('..\\')) {
    return null;
  }

  return resolved;
}

function serveFile(filePath: string): Response {
  const body = readFileSync(filePath);
  return new Response(body, {
    headers: {
      'Content-Type': contentTypeFor(filePath),
    },
  });
}

export function serveRuntimeConfigScript(options: ServePublicAssetOptions): Response {
  const requestUrl = new URL(options.request.url);
  const runtimeConfig = derivePublicRuntimeConfig({
    requestOrigin: requestUrl.origin,
    apiUrl: options.env?.VITE_API_URL ?? null,
    wsUrl: options.env?.VITE_WS_URL ?? null,
  });

  return new Response(buildRuntimeConfigScript(runtimeConfig), {
    headers: {
      'Content-Type': 'application/javascript; charset=utf-8',
      'Cache-Control': 'no-store',
    },
  });
}

export async function servePublicAsset(options: ServePublicAssetOptions): Promise<Response | null> {
  const requestUrl = new URL(options.request.url);
  const method = options.request.method.toUpperCase();

  if (method !== 'GET' && method !== 'HEAD') {
    return null;
  }

  if (
    requestUrl.pathname.startsWith('/api/') ||
    requestUrl.pathname === '/health' ||
    requestUrl.pathname === '/lobbies' ||
    requestUrl.pathname === '/config.js'
  ) {
    if (requestUrl.pathname === '/config.js') {
      return serveRuntimeConfigScript(options);
    }
    return null;
  }

  const distDir = options.distDir ?? DEFAULT_DIST_DIR;
  const normalizedPath = requestUrl.pathname === '/' ? '/index.html' : requestUrl.pathname;
  const resolvedPath = safeResolve(distDir, normalizedPath);

  if (resolvedPath && existsSync(resolvedPath) && statSync(resolvedPath).isFile()) {
    return serveFile(resolvedPath);
  }

  if (normalizedPath !== '/index.html' && !normalizedPath.includes('.')) {
    const indexPath = safeResolve(distDir, '/index.html');
    if (indexPath && existsSync(indexPath) && statSync(indexPath).isFile()) {
      return serveFile(indexPath);
    }
  }

  return null;
}
