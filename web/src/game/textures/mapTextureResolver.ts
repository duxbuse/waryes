import * as THREE from 'three';
import type { MapTextureBinding } from './mapTextureBindings';

function setMaterialMap(material: THREE.Material, texture: THREE.Texture): void {
  if (!('map' in material)) {
    return;
  }

  (material as THREE.MeshStandardMaterial).map = texture;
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

  const texture = textureLoader.load(binding.entry.url, (loadedTexture) => {
    annotateTexture(loadedTexture, binding);
    loadedTexture.needsUpdate = true;
  });

  annotateTexture(texture, binding);
  texture.needsUpdate = true;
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
