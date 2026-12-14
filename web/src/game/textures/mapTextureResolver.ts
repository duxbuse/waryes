import * as THREE from 'three';
import { TEXTURE_CACHE_NAME } from '../../pwa/pwa';
import type { MapTextureBinding } from './mapTextureBindings';

async function getCachedImageUrl(url: string): Promise<string | undefined> {
  try {
    const response = await globalThis.caches.match(url, { cacheName: TEXTURE_CACHE_NAME });
    if (response?.ok) return URL.createObjectURL(await response.blob());
  } catch {
    // Direct network loading is still available when browser storage is blocked.
  }
}

function loadTextureImage(url: string, loader: THREE.TextureLoader): THREE.Texture {
  if (!url.startsWith('/assets/textures/') || !globalThis.caches ||
      typeof URL.createObjectURL !== 'function' || globalThis.navigator?.serviceWorker?.controller) {
    return loader.load(url);
  }

  // A new page can read the pack even before the service worker takes control.
  const texture = new THREE.Texture();
  let disposed = false;
  texture.addEventListener('dispose', () => { disposed = true; });
  void getCachedImageUrl(url).then((cachedUrl) => {
    const release = () => {
      if (cachedUrl) URL.revokeObjectURL(cachedUrl);
    };
    const onLoad = (loadedTexture: THREE.Texture) => {
      if (!disposed) {
        texture.image = loadedTexture.image;
        texture.needsUpdate = true;
      }
    };

    if (disposed) {
      release();
    } else if (cachedUrl) {
      loader.load(cachedUrl, (loadedTexture) => {
        release();
        onLoad(loadedTexture);
      }, undefined, () => {
        release();
        if (!disposed) loader.load(url, onLoad);
      });
    } else {
      loader.load(url, onLoad);
    }
  });
  return texture;
}

function setMaterialMap(material: THREE.Material, texture: THREE.Texture): void {
  if (!('map' in material)) {
    return;
  }

  texture.wrapS = THREE.RepeatWrapping;
  texture.wrapT = THREE.RepeatWrapping;
  texture.repeat.set(1.0, 1.0);
  texture.offset.set(0, 0);
  texture.rotation = 0;
  texture.center.set(0.5, 0.5);

  const standardMaterial = material as THREE.MeshStandardMaterial;
  standardMaterial.map = texture;
  standardMaterial.color.setHex(0xffffff);
  standardMaterial.roughness = Math.min(standardMaterial.roughness ?? 0.9, 0.95);
  standardMaterial.metalness = 0;
  material.needsUpdate = true;
}

function annotateTexture(texture: THREE.Texture, binding: MapTextureBinding): void {
  texture.colorSpace = THREE.SRGBColorSpace;
  texture.userData['logicalTextureId'] = binding.logicalTextureId;
  texture.userData['resolvedTier'] = binding.resolvedTier;
  if (binding.entry) {
    texture.userData['sourceUrl'] = binding.entry.url;
  }
}

export function loadTextureForBinding(
  binding: MapTextureBinding,
  textureLoader: THREE.TextureLoader,
  textureCache: Map<string, THREE.Texture>
): THREE.Texture | undefined {
  if (binding.status !== 'resolved' || !binding.entry) {
    return undefined;
  }

  const cachedTexture = textureCache.get(binding.entry.url);
  if (cachedTexture) {
    return cachedTexture;
  }

  const texture = loadTextureImage(binding.entry.url, textureLoader);
  annotateTexture(texture, binding);
  textureCache.set(binding.entry.url, texture);

  return texture;
}

export function applyTextureBindingToMaterial(
  material: THREE.Material | THREE.Material[],
  binding: MapTextureBinding,
  textureLoader: THREE.TextureLoader,
  textureCache: Map<string, THREE.Texture>
): THREE.Texture | undefined {
  const texture = loadTextureForBinding(binding, textureLoader, textureCache);
  if (!texture) {
    return undefined;
  }

  const materials = Array.isArray(material) ? material : [material];
  for (const singleMaterial of materials) {
    setMaterialMap(singleMaterial, texture);
  }

  return texture;
}
