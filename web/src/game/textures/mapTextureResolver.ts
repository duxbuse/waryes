import * as THREE from 'three';
import type { MapTextureBinding } from './mapTextureBindings';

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
