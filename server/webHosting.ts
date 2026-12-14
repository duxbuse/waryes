import { statSync } from 'node:fs';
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

function preferredEncodings(header: string | null): string[] {
  const weights = new Map<string, number>();
  for (const part of (header ?? '').toLowerCase().split(',')) {
    const [name, parameter] = part.trim().split(/\s*;\s*/);
    const quality = parameter ? Number(parameter.replace(/^q\s*=\s*/, '')) : 1;
    if (name && quality >= 0 && quality <= 1) weights.set(name, quality);
  }
  const wildcard = weights.get('*');
  const quality = (name: string) => weights.get(name) ?? wildcard ?? 0;
  const choices = ['br', 'gzip', 'identity'].filter(name => quality(name) > 0)
    .sort((a, b) => quality(b) - quality(a));
  // When omitted, identity is a fallback unless explicitly excluded by *;q=0.
  if (!weights.has('identity') && wildcard === undefined) choices.push('identity');
  return choices;
}

function serveFile(filePath: string, request: Request): Response | null {
  const source = statSync(filePath, { throwIfNoEntry: false });
  if (!source?.isFile()) return null;
  const headers = new Headers({ 'Content-Type': contentTypeFor(filePath) });
  let path = filePath;
  let size = source.size;
  if (/\.(js|css)$/.test(filePath)) {
    headers.set('Vary', 'Accept-Encoding');
    const encodings = preferredEncodings(request.headers.get('Accept-Encoding'));
    for (const encoding of encodings) {
      if (encoding === 'identity') break;
      const candidate = filePath + (encoding === 'br' ? '.br' : '.gz');
      const compressed = statSync(candidate, { throwIfNoEntry: false });
      if (!compressed?.isFile() || compressed.mtimeMs < source.mtimeMs) continue;
      path = candidate;
      size = compressed.size;
      headers.set('Content-Encoding', encoding);
      break;
    }
    if (path === filePath && !encodings.includes('identity')) {
      return new Response(null, { status: 406, headers });
    }
    if (/\/assets\/[^/]+-[a-zA-Z0-9_-]{8}\.(js|css)$/.test(filePath)) {
      headers.set('Cache-Control', 'public, max-age=31536000, immutable');
    }
  }
  headers.set('Content-Length', String(size));
  return new Response(request.method === 'HEAD' ? null : Bun.file(path), { headers });
}

export function serveRuntimeConfigScript(options: ServePublicAssetOptions): Response {
  const requestUrl = new URL(options.request.url);
  const runtimeConfig = derivePublicRuntimeConfig({
    requestOrigin: requestUrl.origin,
    apiUrl: options.env?.VITE_API_URL ?? null,
    wsUrl: options.env?.VITE_WS_URL ?? null,
  });

  const script = buildRuntimeConfigScript(runtimeConfig);
  return new Response(options.request.method === 'HEAD' ? null : script, {
    headers: {
      'Content-Type': 'application/javascript; charset=utf-8',
      'Content-Length': String(Buffer.byteLength(script)),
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

  if (resolvedPath && (normalizedPath.startsWith('/assets/textures/') || normalizedPath.startsWith('/assets/presentation/'))) {
    const file = Bun.file(resolvedPath);
    if (await file.exists()) {
      return new Response(method === 'HEAD' ? null : file, {
        headers: {
          'Content-Type': file.type,
          'Content-Length': String(file.size),
        },
      });
    }
  } else if (resolvedPath) {
    const asset = serveFile(resolvedPath, options.request);
    if (asset) return asset;
  }

  if (normalizedPath !== '/index.html' && !normalizedPath.includes('.')) {
    const indexPath = safeResolve(distDir, '/index.html');
    if (indexPath) return serveFile(indexPath, options.request);
  }

  return null;
}
