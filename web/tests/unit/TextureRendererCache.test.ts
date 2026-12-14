import * as THREE from 'three';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { TEXTURE_CACHE_NAME } from '../../src/pwa/pwa';
import { resolveMapTextureBinding } from '../../src/game/textures/mapTextureBindings';
import { loadTextureForBinding } from '../../src/game/textures/mapTextureResolver';
import { TEXTURE_MANIFEST_FIXTURE } from '../../src/game/textures/textureManifest';

describe('loading a texture before the service worker controls the page', () => {
  afterEach(() => vi.unstubAllGlobals());

  it('decodes the cached response and keeps the original URL as texture metadata', async () => {
    const image = new Image();
    const load = vi.fn((url, onLoad) => {
      const texture = new THREE.Texture(image);
      onLoad?.(texture);
      return texture;
    });
    const blob = new Blob();
    const match = vi.fn().mockResolvedValue({ ok: true, blob: async () => blob });
    const createObjectURL = vi.fn().mockReturnValue('blob:cached-texture');
    const revokeObjectURL = vi.fn();
    vi.stubGlobal('caches', { match });
    vi.stubGlobal('URL', Object.assign(class extends URL {}, { createObjectURL, revokeObjectURL }));

    const binding = resolveMapTextureBinding(TEXTURE_MANIFEST_FIXTURE, 'terrain.grass.albedo', 'high');
    const texture = loadTextureForBinding(binding, { load } as unknown as THREE.TextureLoader, new Map());

    await vi.waitFor(() => expect(texture?.image).toBe(image));
    expect(match).toHaveBeenCalledWith(binding.entry?.url, { cacheName: TEXTURE_CACHE_NAME });
    expect(createObjectURL).toHaveBeenCalledWith(blob);
    expect(load).toHaveBeenCalledTimes(1);
    expect(load.mock.calls[0]?.[0]).toBe('blob:cached-texture');
    expect(revokeObjectURL).toHaveBeenCalledWith('blob:cached-texture');
    expect(texture?.userData['sourceUrl']).toBe(binding.entry?.url);
  });
});
