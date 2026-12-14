import { MathUtils, Vector3, type DirectionalLight } from 'three';
import type { TerrainSampler, WorldPoint } from './types';

const sunDirection = new Vector3(-0.79, 0.54, 0.29).normalize();
const shadowCeiling = 520;

export function countrysidePixelRatio(width: number, height: number, deviceRatio: number): number {
  const pixelBudget = 4_000_000;
  return Math.max(1, Math.min(deviceRatio, 1.5, Math.sqrt(pixelBudget / (width * height))));
}

export function countrysideNearPlane(height: number): number {
  // A wider near plane separates draped surfaces and bridge decks in the depth buffer at altitude.
  return MathUtils.clamp(Math.floor(height / 75), 0.35, 50);
}

export function updateCountrysideSun(
  light: DirectionalLight, focus: WorldPoint, height: number, aspect: number, groundAt: TerrainSampler,
): boolean {
  const wasCasting = light.castShadow;
  light.castShadow = height < shadowCeiling;
  if (!light.castShadow) {
    light.target.position.set(0, 0, 0);
    light.position.copy(sunDirection).multiplyScalar(500);
    return false;
  }

  light.shadow.intensity = 1 - MathUtils.smoothstep(height, 340, shadowCeiling);
  const extent = Math.max(85, Math.ceil(height * Math.max(1.52, aspect * 1.08) / 45) * 45);
  const snap = Math.max(8, extent / 32);
  const x = Math.round(focus.x / snap) * snap;
  // The oblique camera sees farther across the ground beyond its aim point.
  const z = Math.round((focus.z - height * 0.38) / snap) * snap;
  const target = light.target.position;
  const camera = light.shadow.camera;
  if (wasCasting && target.x === x && target.z === z && camera.right === extent) return false;

  target.set(x, groundAt(x, z), z);
  light.position.copy(target).addScaledVector(sunDirection, extent + 270);
  camera.left = camera.bottom = -extent;
  camera.right = camera.top = extent;
  camera.near = 10;
  camera.far = extent * 2 + 550;
  camera.updateProjectionMatrix();
  return true;
}
