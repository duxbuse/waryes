/**
 * TerrainZoneShader - Injects zone/LOS coloring into the terrain fragment shader
 *
 * Uses material.onBeforeCompile to tint terrain fragments for:
 * - Deployment zones (solid team-colored rectangles with borders)
 * - LOS preview (circular vision preview with blocked shadows)
 *
 * This eliminates floating PlaneGeometry overlays that cause parallax artifacts
 * on hilly terrain, since the coloring becomes part of the terrain surface itself.
 */

import * as THREE from 'three';
import { MAX_PLAYABLE_ZONES } from '@shared/data/mapSizes';
import type { GameMap } from '../../data/types';
import { LAYERS } from '../utils/LayerConstants';
import { fitPaddockTriangles } from './countryside/paddockDrape';
import { sampleBiomeMeshElevation } from './biomes/biomeGround';

const MAX_DEPLOYMENT_ZONES = 8;
export const MAX_CAPTURE_ZONES = MAX_PLAYABLE_ZONES;
const CAPTURE_ATLAS_SLOT_SIZE = 128;
const LOS_TEXTURE_SIZE = 128;
const MAX_LOS_RINGS = 6;

export class TerrainZoneShader {
  // Textures
  private captureAtlas: THREE.DataTexture;
  private losTexture: THREE.DataTexture;

  // Uniform values stored for runtime updates
  private uniforms: {
    numDeploymentZones: { value: number };
    deploymentZoneBounds: { value: Float32Array };
    deploymentZoneColors: { value: Float32Array };
    deploymentZonesVisible: { value: number };

    captureZoneBorderColors: { value: Float32Array };
    captureZoneContested: { value: Float32Array };
    captureZoneFillAtlas: { value: THREE.DataTexture };
    captureAtlasSlots: { value: number };

    losActive: { value: number };
    losCenter: { value: Float32Array };
    losRadius: { value: number };
    losTexture: { value: THREE.DataTexture };
    numLosRings: { value: number };
    losRingRadii: { value: Float32Array };
    losRingColors: { value: Float32Array };

    zoneTime: { value: number };
  };

  constructor(zoneCount = MAX_CAPTURE_ZONES) {
    // Only allocate and upload the slots needed by the current map.
    const slots = THREE.MathUtils.clamp(zoneCount, 1, MAX_CAPTURE_ZONES);
    const atlasWidth = CAPTURE_ATLAS_SLOT_SIZE * slots;
    const atlasHeight = CAPTURE_ATLAS_SLOT_SIZE;
    const atlasData = new Uint8Array(atlasWidth * atlasHeight * 4);
    this.captureAtlas = new THREE.DataTexture(
      atlasData, atlasWidth, atlasHeight,
      THREE.RGBAFormat, THREE.UnsignedByteType
    );
    this.captureAtlas.minFilter = THREE.LinearFilter;
    this.captureAtlas.magFilter = THREE.LinearFilter;
    this.captureAtlas.needsUpdate = true;

    // Create LOS texture: 128x128 Cartesian map
    const losData = new Uint8Array(LOS_TEXTURE_SIZE * LOS_TEXTURE_SIZE * 4);
    this.losTexture = new THREE.DataTexture(
      losData, LOS_TEXTURE_SIZE, LOS_TEXTURE_SIZE,
      THREE.RGBAFormat, THREE.UnsignedByteType
    );
    this.losTexture.minFilter = THREE.LinearFilter;
    this.losTexture.magFilter = THREE.LinearFilter;
    this.losTexture.needsUpdate = true;

    // Initialize uniforms
    this.uniforms = {
      numDeploymentZones: { value: 0 },
      deploymentZoneBounds: { value: new Float32Array(MAX_DEPLOYMENT_ZONES * 4) },
      deploymentZoneColors: { value: new Float32Array(MAX_DEPLOYMENT_ZONES * 3) },
      deploymentZonesVisible: { value: 0.0 },

      captureZoneBorderColors: { value: new Float32Array(MAX_CAPTURE_ZONES * 3) },
      captureZoneContested: { value: new Float32Array(MAX_CAPTURE_ZONES) },
      captureZoneFillAtlas: { value: this.captureAtlas },
      captureAtlasSlots: { value: slots },

      losActive: { value: 0.0 },
      losCenter: { value: new Float32Array(2) },
      losRadius: { value: 50.0 },
      losTexture: { value: this.losTexture },
      numLosRings: { value: 0 },
      losRingRadii: { value: new Float32Array(MAX_LOS_RINGS) },
      losRingColors: { value: new Float32Array(MAX_LOS_RINGS * 3) },

      zoneTime: { value: 0.0 },
    };
  }

  /**
   * Inject zone tinting into the terrain material's shader
   */
  applyToMaterial(material: THREE.MeshStandardMaterial | THREE.MeshBasicMaterial): void {
    const self = this;

    material.onBeforeCompile = (shader) => {
      // Add all uniforms to the shader
      shader.uniforms['numDeploymentZones'] = self.uniforms.numDeploymentZones;
      shader.uniforms['deploymentZoneBounds'] = self.uniforms.deploymentZoneBounds;
      shader.uniforms['deploymentZoneColors'] = self.uniforms.deploymentZoneColors;
      shader.uniforms['deploymentZonesVisible'] = self.uniforms.deploymentZonesVisible;

      shader.uniforms['losActive'] = self.uniforms.losActive;
      shader.uniforms['losCenter'] = self.uniforms.losCenter;
      shader.uniforms['losRadius'] = self.uniforms.losRadius;
      shader.uniforms['losTexture'] = self.uniforms.losTexture;
      shader.uniforms['numLosRings'] = self.uniforms.numLosRings;
      shader.uniforms['losRingRadii'] = self.uniforms.losRingRadii;
      shader.uniforms['losRingColors'] = self.uniforms.losRingColors;

      // --- Vertex shader injection ---
      // Add varying for world position
      shader.vertexShader = shader.vertexShader.replace(
        'void main() {',
        `varying vec3 vZoneWorldPos;
void main() {`
      );

      // Compute world position in vertex shader
      shader.vertexShader = shader.vertexShader.replace(
        '#include <worldpos_vertex>',
        `#include <worldpos_vertex>
vZoneWorldPos = (modelMatrix * vec4(transformed, 1.0)).xyz;`
      );

      // --- Fragment shader injection ---
      // Add uniforms and varying declarations
      shader.fragmentShader = shader.fragmentShader.replace(
        'void main() {',
        `varying vec3 vZoneWorldPos;

// Deployment zone uniforms
uniform int numDeploymentZones;
uniform vec4 deploymentZoneBounds[${MAX_DEPLOYMENT_ZONES}];
uniform vec3 deploymentZoneColors[${MAX_DEPLOYMENT_ZONES}];
uniform float deploymentZonesVisible;

// LOS preview uniforms
uniform float losActive;
uniform vec2 losCenter;
uniform float losRadius;
uniform sampler2D losTexture;
uniform int numLosRings;
uniform float losRingRadii[${MAX_LOS_RINGS}];
uniform vec3 losRingColors[${MAX_LOS_RINGS}];

void main() {`
      );

      // Inject zone tinting after standard color computation
      // We insert before the final output_fragment include
      shader.fragmentShader = shader.fragmentShader.replace(
        '#include <dithering_fragment>',
        `// === Zone tinting ===
{
  vec2 fragXZ = vZoneWorldPos.xz;

  // 1. Deployment zones
  if (deploymentZonesVisible > 0.5) {
    vec2 metresPerPixel = fwidth(fragXZ);
    float border = max(0.72, 1.4 * max(metresPerPixel.x, metresPerPixel.y));
    for (int i = 0; i < ${MAX_DEPLOYMENT_ZONES}; i++) {
      if (i >= numDeploymentZones) break;
      vec4 bounds = deploymentZoneBounds[i]; // minX, minZ, maxX, maxZ
      if (fragXZ.x >= bounds.x && fragXZ.x <= bounds.z &&
          fragXZ.y >= bounds.y && fragXZ.y <= bounds.w) {
        // Inside deployment zone
        float edgeDistX = min(fragXZ.x - bounds.x, bounds.z - fragXZ.x);
        float edgeDistZ = min(fragXZ.y - bounds.y, bounds.w - fragXZ.y);
        float edgeDist = min(edgeDistX, edgeDistZ);

        vec3 zoneColor = deploymentZoneColors[i];

        // Screen-space hatching avoids moiré when several metres fit inside a pixel.
        float stripe = 1.0 - smoothstep(0.09, 0.18, abs(fract((gl_FragCoord.x + gl_FragCoord.y) / 16.0) - 0.5));
        bool corner = edgeDistX < 6.0 * border && edgeDistZ < 6.0 * border;
        float tint = edgeDist < border ? (corner ? 0.95 : 0.70) : 0.19 + stripe * 0.15;
        gl_FragColor.rgb = mix(gl_FragColor.rgb, zoneColor, tint);
      }
    }
  }

  // 2. LOS preview
  if (losActive > 0.5) {
    float dist = distance(fragXZ, losCenter);
    float ringMargin = 2.0;
    if (dist < losRadius + ringMargin) {
      // Compute UV into LOS texture (Cartesian mapping)
      vec2 offset = fragXZ - losCenter;
      vec2 losUV = offset / losRadius * 0.5 + 0.5;

      if (dist < losRadius) {
        vec4 losSample = texture2D(losTexture, losUV);
        if (losSample.a > 0.01) {
          gl_FragColor.rgb = mix(gl_FragColor.rgb, losSample.rgb, losSample.a * 0.5);
        }
      }

      // Smooth outer border ring
      float outerRingDist = abs(dist - losRadius);
      float outerRingAlpha = smoothstep(1.5, 0.0, outerRingDist) * 0.5;
      gl_FragColor.rgb = mix(gl_FragColor.rgb, vec3(0.29, 0.62, 1.0), outerRingAlpha);

      // Smooth optics threshold rings (GPU-rendered for anti-aliasing)
      for (int i = 0; i < ${MAX_LOS_RINGS}; i++) {
        if (i >= numLosRings) break;
        float rDist = abs(dist - losRingRadii[i]);
        float rAlpha = smoothstep(1.5, 0.0, rDist) * 0.7;
        gl_FragColor.rgb = mix(gl_FragColor.rgb, losRingColors[i], rAlpha);
      }
    }
  }
}
#include <dithering_fragment>`
      );
    };

    // Force material recompilation
    material.needsUpdate = true;
  }

  // --- Deployment zones ---

  setDeploymentZones(zones: { minX: number; minZ: number; maxX: number; maxZ: number; team: 'player' | 'enemy' }[]): void {
    const count = Math.min(zones.length, MAX_DEPLOYMENT_ZONES);
    this.uniforms.numDeploymentZones.value = count;

    const bounds = this.uniforms.deploymentZoneBounds.value;
    const colors = this.uniforms.deploymentZoneColors.value;

    for (let i = 0; i < count; i++) {
      const z = zones[i]!;
      const base4 = i * 4;
      bounds[base4] = z.minX;
      bounds[base4 + 1] = z.minZ;
      bounds[base4 + 2] = z.maxX;
      bounds[base4 + 3] = z.maxZ;

      const base3 = i * 3;
      if (z.team === 'player') {
        colors[base3] = 0.44;
        colors[base3 + 1] = 0.74;
        colors[base3 + 2] = 0.90;
      } else {
        colors[base3] = 0.94;
        colors[base3 + 1] = 0.34;
        colors[base3 + 2] = 0.24;
      }
    }

    this.uniforms.deploymentZonesVisible.value = 1.0;
  }

  setDeploymentVisible(visible: boolean): void {
    this.uniforms.deploymentZonesVisible.value = visible ? 1.0 : 0.0;
  }

  // --- Capture zones ---

  /** Drape only the real contest rectangles on the terrain. One transparent
   * batch keeps borders visible across tree crowns, bridge decks and water. */
  createCaptureAreas(map: GameMap) {
    const count = Math.min(map.captureZones.length, this.uniforms.captureAtlasSlots.value);
    const grid = { x: -map.width / 2, z: -map.height / 2, stepX: map.cellSize, stepZ: map.cellSize };
    const positions: number[] = [], areas: number[] = [];
    for (let i = 0; i < count; i++) {
      const { x, z, width, height } = map.captureZones[i]!;
      const left = x - width / 2, top = z - height / 2;
      const a = { x: left, z: top }, b = { x: left + width, z: top };
      const c = { x: left, z: top + height }, d = { x: left + width, z: top + height };
      for (const triangle of fitPaddockTriangles([[a, c, b], [b, c, d]], grid)) {
        for (const p of triangle) {
          const h = sampleBiomeMeshElevation(map, Math.min(p.x, map.width / 2 - 0.001), Math.min(p.z, map.height / 2 - 0.001));
          positions.push(p.x, h, p.z);
          areas.push((p.x - left) / width, (p.z - top) / height, i);
        }
      }
    }
    const geometry = new THREE.BufferGeometry();
    geometry.setAttribute('position', new THREE.Float32BufferAttribute(positions, 3));
    geometry.setAttribute('area', new THREE.Float32BufferAttribute(areas, 3));
    const material = new THREE.ShaderMaterial({
      transparent: true, depthTest: false, depthWrite: false,
      uniforms: this.uniforms,
      vertexShader: `
        attribute vec3 area;
        varying vec3 vArea;
        void main() {
          vArea = area;
          gl_Position = projectionMatrix * modelViewMatrix * vec4(position, 1.0);
        }
      `,
      fragmentShader: `
        varying vec3 vArea;
        uniform vec3 captureZoneBorderColors[${MAX_CAPTURE_ZONES}];
        uniform float captureZoneContested[${MAX_CAPTURE_ZONES}];
        uniform sampler2D captureZoneFillAtlas;
        uniform float captureAtlasSlots;
        uniform float zoneTime;
        void main() {
          int slot = int(vArea.z + 0.5);
          float margin = 0.5 / ${CAPTURE_ATLAS_SLOT_SIZE}.0;
          vec2 uv = clamp(vArea.xy, margin, 1.0 - margin);
          uv.x = (float(slot) + uv.x) / captureAtlasSlots;
          vec4 fill = texture2D(captureZoneFillAtlas, uv);

          // Widths in screen pixels, even at the far edge of a tilted view.
          vec2 scale = 1.0 / max(vec2(0.000001), fwidth(vArea.xy));
          vec2 sides = min(vArea.xy, 1.0 - vArea.xy) * scale;
          float edge = min(sides.x, sides.y);
          float detail = smoothstep(7.0, 38.0, min(scale.x, scale.y));
          float corner = detail * (1.0 - smoothstep(7.0, 9.0, max(sides.x, sides.y)));
          float width = 1.08 + 0.57 * detail + 1.1 * corner;
          float stroke = 1.0 - smoothstep(width - 0.55, width + 0.45, edge);
          float keyline = 1.0 - smoothstep(width + 0.15, width + 1.30, edge);
          float pulse = captureZoneContested[slot] * (0.52 + 0.46 * sin(zoneTime * 5.0));
          vec3 ink = mix(captureZoneBorderColors[slot], vec3(1.0, 0.73, 0.26), pulse);
          vec3 color = mix(fill.rgb, vec3(0.078, 0.055, 0.039), keyline);
          float opacity = mix(fill.a * (0.39 - 0.17 * detail), 0.76, keyline);
          gl_FragColor = vec4(mix(color, ink, stroke), mix(opacity, 0.99, stroke));
        }
      `,
    });
    const mesh = new THREE.Mesh(geometry, material);
    mesh.name = 'capture-areas';
    mesh.renderOrder = 12; // Above roads and water, beneath orders, units and the shroud.
    mesh.layers.set(LAYERS.RENDER_ONLY);
    return mesh;
  }

  updateCaptureBorder(index: number, color: THREE.Color, contested: boolean): void {
    if (index < 0 || index >= this.uniforms.captureAtlasSlots.value) return;
    color.clone().convertLinearToSRGB().toArray(this.uniforms.captureZoneBorderColors.value, index * 3);
    this.uniforms.captureZoneContested.value[index] = contested ? 1.0 : 0.0;
  }

  updateFillAtlasSlot(index: number, pixelData: Uint8Array): void {
    if (index < 0 || index >= this.uniforms.captureAtlasSlots.value) return;

    const atlasData = this.captureAtlas.image.data as Uint8Array;
    const atlasWidth = this.captureAtlas.image.width;
    const slotOffsetX = index * CAPTURE_ATLAS_SLOT_SIZE;

    let changed = false;
    for (let y = 0; y < CAPTURE_ATLAS_SLOT_SIZE; y++) {
      const srcOffset = y * CAPTURE_ATLAS_SLOT_SIZE * 4;
      const dstOffset = (y * atlasWidth + slotOffsetX) * 4;
      for (let x = 0; x < CAPTURE_ATLAS_SLOT_SIZE * 4; x++) {
        const value = pixelData[srcOffset + x]!;
        if (atlasData[dstOffset + x] !== value) {
          atlasData[dstOffset + x] = value;
          changed = true;
        }
      }
    }

    if (changed) this.captureAtlas.needsUpdate = true;
  }

  // --- LOS preview ---

  setLOS(active: boolean, centerX?: number, centerZ?: number, radius?: number, textureData?: Uint8Array): void {
    this.uniforms.losActive.value = active ? 1.0 : 0.0;

    if (active && centerX !== undefined && centerZ !== undefined) {
      this.uniforms.losCenter.value[0] = centerX;
      this.uniforms.losCenter.value[1] = centerZ;
    }

    if (radius !== undefined) {
      this.uniforms.losRadius.value = radius;
    }

    if (textureData) {
      const losData = this.losTexture.image.data as Uint8Array;
      losData.set(textureData);
      this.losTexture.needsUpdate = true;
    }

    if (!active) {
      this.uniforms.numLosRings.value = 0;
    }
  }

  /**
   * Set optics threshold rings (rendered smoothly by the GPU shader)
   * Each ring has a world-space radius and RGB color (0-1 range)
   */
  setLOSRings(rings: Array<{ radius: number; r: number; g: number; b: number }>): void {
    const count = Math.min(rings.length, MAX_LOS_RINGS);
    this.uniforms.numLosRings.value = count;

    const radii = this.uniforms.losRingRadii.value;
    const colors = this.uniforms.losRingColors.value;

    for (let i = 0; i < count; i++) {
      const ring = rings[i]!;
      radii[i] = ring.radius;
      const base3 = i * 3;
      colors[base3] = ring.r;
      colors[base3 + 1] = ring.g;
      colors[base3 + 2] = ring.b;
    }
  }

  // --- Animation ---

  setTime(t: number): void {
    this.uniforms.zoneTime.value = t;
  }

  // --- Cleanup ---

  dispose(): void {
    this.captureAtlas.dispose();
    this.losTexture.dispose();
  }
}
