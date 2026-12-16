/**
 * FogOfWarRenderer - Renders fog of war overlay on the map
 *
 * Features:
 * - Three visibility states: Unexplored (shaded terrain), Explored (gray shroud), Visible (transparent)
 * - Fullscreen screen-space overlay: no gaps from any camera angle
 * - Custom shader reconstructs world XZ via inverse view-projection ray casting
 *
 * Performance:
 * - Uses R8 texture format for minimal memory footprint
 * - Local vision changes upload a bounded region of the fog texture
 */

import * as THREE from 'three';
import { isWideMap } from '@shared/data/mapSizes';
import type { ClientGameContext } from '../../core/ClientGameContext';
import { landscapeBackdrop } from '../map/landscapeBackdrop';
import { MAX_CAPTURE_ZONES } from '../map/TerrainZoneShader';

export class FogOfWarRenderer {
  private readonly game: ClientGameContext;
  private readonly scene: THREE.Scene;

  // Fog overlay
  private fogPlane: THREE.Mesh | null = null;
  private fogTexture: THREE.DataTexture | null = null;
  private fogTextureData: Uint8Array | null = null;
  private fogMaterial: THREE.ShaderMaterial | null = null;
  private backdrop: THREE.DataTexture | null = null;
  private heightTexture: THREE.DataTexture | null = null;
  private readonly pendingFogUpload = new THREE.Box2();
  private fullFogUploadPending = false;

  // Capture zone data for fog reduction
  private captureZoneBounds = new Float32Array(MAX_CAPTURE_ZONES * 4);
  private captureZoneCaptured = new Float32Array(MAX_CAPTURE_ZONES);
  private numCaptureZones = 0;

  // Texture dimensions match the simulation's visibility grid.
  private gridWidth = 0;
  private gridHeight = 0;

  // Cached matrix for inverse VP computation (avoids per-frame allocation)
  private readonly _vpMatrix = new THREE.Matrix4();
  private readonly _invVPMatrix = new THREE.Matrix4();

  constructor(game: ClientGameContext, scene: THREE.Scene) {
    this.game = game;
    this.scene = scene;
  }

  /**
   * Initialize fog of war renderer
   * Creates a fullscreen quad overlay with screen-to-world fog sampling
   */
  initialize(): void {
    if (!this.game.currentMap) {
      console.error('FogOfWarRenderer: Cannot initialize without a map');
      return;
    }

    this.dispose();
    const map = this.game.currentMap;
    this.setCaptureZones(map.captureZones);
    this.backdrop = landscapeBackdrop(map);

    // Calculate grid dimensions based on map size and cell size
    const fog = this.game.fogOfWarManager;
    const cellSize = fog.gridCellSize;
    this.gridWidth = fog.gridWidth;
    this.gridHeight = fog.gridHeight;

    // Create fog texture (R8 format for single-channel data)
    const textureSize = this.gridWidth * this.gridHeight;
    this.fogTextureData = new Uint8Array(textureSize);

    // Initialize all cells as unexplored (0)
    this.fogTextureData.fill(0);

    this.fogTexture = new THREE.DataTexture(
      this.fogTextureData as unknown as BufferSource,
      this.gridWidth,
      this.gridHeight,
      THREE.RedFormat,
      THREE.UnsignedByteType
    );

    this.fullFogUploadPending = true;
    this.fogTexture.onUpdate = () => { this.fullFogUploadPending = false; };
    this.fogTexture.needsUpdate = true;
    this.fogTexture.magFilter = THREE.LinearFilter;
    this.fogTexture.minFilter = THREE.LinearFilter;

    // Create terrain heightmap texture for ray-terrain intersection (eliminates parallax)
    const heightData = new Float32Array(textureSize);
    for (let gridZ = 0; gridZ < this.gridHeight; gridZ++) {
      for (let gridX = 0; gridX < this.gridWidth; gridX++) {
        const worldX = (gridX + 0.5) * cellSize - map.width / 2;
        const worldZ = (gridZ + 0.5) * cellSize - map.height / 2;
        heightData[gridZ * this.gridWidth + gridX] = this.game.getElevationAt(worldX, worldZ);
      }
    }
    this.heightTexture = new THREE.DataTexture(
      heightData as unknown as BufferSource,
      this.gridWidth,
      this.gridHeight,
      THREE.RedFormat,
      THREE.FloatType
    );
    this.heightTexture.needsUpdate = true;
    this.heightTexture.magFilter = THREE.LinearFilter;
    this.heightTexture.minFilter = THREE.LinearFilter;

    // Create shader material with inverse VP for screen-to-world projection
    this.fogMaterial = new THREE.ShaderMaterial({
      uniforms: {
        fogTexture: { value: this.fogTexture },
        landscape: { value: this.backdrop },
        heightTexture: { value: this.heightTexture },
        mapWidth: { value: map.width },
        mapHeight: { value: map.height },
        groundY: { value: map.baseElevation ?? 0 },
        maxFogOpacity: { value: isWideMap(map.size) ? 0.30 : 0.53 },
        inverseViewProjection: { value: new THREE.Matrix4() },
        numCaptureZones: { value: this.numCaptureZones },
        captureZoneBounds: { value: this.captureZoneBounds },
        captureZoneCaptured: { value: this.captureZoneCaptured },
      },
      vertexShader: this.getVertexShader(),
      fragmentShader: this.getFragmentShader(),
      transparent: true,
      depthTest: false,
      depthWrite: false,
    });

    // Fullscreen quad (2x2 in NDC space, vertex shader outputs clip coords directly)
    const planeGeometry = new THREE.PlaneGeometry(2, 2);
    this.fogPlane = new THREE.Mesh(planeGeometry, this.fogMaterial);
    this.fogPlane.frustumCulled = false; // Always render, never cull
    this.fogPlane.renderOrder = 1000; // Render on top of everything
    this.fogPlane.onBeforeRender = renderer => this.uploadFogRegion(renderer);

    this.scene.add(this.fogPlane);
  }

  private uploadFogRegion(renderer: THREE.WebGLRenderer): void {
    const texture = this.fogTexture;
    const data = this.fogTextureData;
    const region = this.pendingFogUpload;
    if (!texture || !data || this.fullFogUploadPending || region.isEmpty()) return;

    const { __webglTexture: gpuTexture } = renderer.properties.get(texture) as { __webglTexture?: WebGLTexture };
    if (gpuTexture) {
      const gl = renderer.getContext() as WebGL2RenderingContext;
      const { x, y } = region.min;
      renderer.state.bindTexture(gl.TEXTURE_2D, gpuTexture);
      gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, 0);
      gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, 0);
      gl.pixelStorei(gl.UNPACK_ALIGNMENT, texture.unpackAlignment);
      // Three's texture uploads use the default row stride. Restore it before the next draw.
      // copyTextureToTexture queries the unpack state and can block on the GPU queue.
      gl.pixelStorei(gl.UNPACK_ROW_LENGTH, this.gridWidth);
      try {
        gl.texSubImage2D(gl.TEXTURE_2D, 0, x, y, region.max.x - x, region.max.y - y,
          gl.RED, gl.UNSIGNED_BYTE, data, y * this.gridWidth + x);
      } finally {
        gl.pixelStorei(gl.UNPACK_ROW_LENGTH, 0);
        renderer.state.unbindTexture();
      }
    } else {
      // The backing image also contains every update made before a context restore.
      renderer.initTexture(texture);
    }
    region.makeEmpty();
  }

  private getVertexShader(): string {
    return `
      varying vec2 vScreenPos;

      void main() {
        vScreenPos = position.xy; // NDC range [-1, 1]
        gl_Position = vec4(position.xy, 0.0, 1.0);
      }
    `;
  }

  private getFragmentShader(): string {
    return `
      uniform sampler2D fogTexture;
      uniform sampler2D landscape;
      uniform sampler2D heightTexture;
      uniform float mapWidth;
      uniform float mapHeight;
      uniform float groundY;
      uniform float maxFogOpacity;
      uniform mat4 inverseViewProjection;
      uniform int numCaptureZones;
      uniform vec4 captureZoneBounds[${MAX_CAPTURE_ZONES}];
      uniform float captureZoneCaptured[${MAX_CAPTURE_ZONES}];

      varying vec2 vScreenPos;

      void main() {
        // Reconstruct world-space ray from screen position
        vec4 nearClip = inverseViewProjection * vec4(vScreenPos, -1.0, 1.0);
        vec4 farClip  = inverseViewProjection * vec4(vScreenPos,  1.0, 1.0);
        nearClip /= nearClip.w;
        farClip  /= farClip.w;

        vec3 rayDir = farClip.xyz - nearClip.xyz;
        float denom = rayDir.y;

        // If ray is nearly parallel to ground or pointing away, show full fog
        if (abs(denom) < 0.001) {
          gl_FragColor = vec4(0.0, 0.0, 0.0, 1.0);
          return;
        }

        // Initial intersection with flat ground plane
        float t = (groundY - nearClip.y) / denom;
        if (t < 0.0) {
          gl_FragColor = vec4(0.0, 0.0, 0.0, 1.0);
          return;
        }

        vec2 worldXZ = nearClip.xz + t * rayDir.xz;
        vec2 uv = (worldXZ + vec2(mapWidth * 0.5, mapHeight * 0.5)) / vec2(mapWidth, mapHeight);

        // Iterative ray-terrain intersection: refine against actual terrain height
        // 3 iterations converges for typical terrain; eliminates parallax from elevation
        for (int i = 0; i < 3; i++) {
          vec2 clampedUV = clamp(uv, vec2(0.0), vec2(1.0));
          float terrainH = texture2D(heightTexture, clampedUV).r;
          t = (terrainH - nearClip.y) / denom;
          worldXZ = nearClip.xz + t * rayDir.xz;
          uv = (worldXZ + vec2(mapWidth * 0.5, mapHeight * 0.5)) / vec2(mapWidth, mapHeight);
        }

        // Outside the playable area, use a fully opaque backdrop. The line
        // stays roughly a pixel wide at every zoom, independent of map scale.
        vec2 excess = abs(worldXZ) - vec2(mapWidth, mapHeight) * 0.5;
        float edge = max(excess.x, excess.y);
        float width = max(0.05, fwidth(edge));
        if (edge > 0.0) {
          float scale = clamp(mapWidth * 0.65, 180.0, 1500.0);
          vec3 ground = texture2D(landscape, worldXZ / scale).rgb;
          vec3 haze = vec3(0.075, 0.057, 0.053);
          vec3 tint = mix(ground, haze, smoothstep(0.0, scale * 0.6, edge));
          float line = 1.0 - smoothstep(width * 0.2, width * 1.6, edge);
          gl_FragColor = vec4(mix(tint, vec3(0.78, 0.69, 0.49), line * 0.8), 1.0);
          return;
        }

        // Fog data is continuous 0-255 (stored as R8, read as 0.0-1.0):
        //   0 = unexplored, ~0.5 = explored, 1.0 = visible
        // Bilinear filtering on the continuous data provides smooth edges
        float visibility = texture2D(fogTexture, uv).r;
        // Suppress enemy models in the player view. Keep terrain readable for planning.
        float alpha = (1.0 - visibility) * maxFogOpacity;

        // Reduce fog inside player-captured zones so zone fill remains visible
        if (alpha > 0.0 && alpha < 1.0) {
          for (int i = 0; i < ${MAX_CAPTURE_ZONES}; i++) {
            if (i >= numCaptureZones) break;
            if (captureZoneCaptured[i] < 0.5) continue;
            vec4 zb = captureZoneBounds[i]; // centerX, centerZ, width, height
            float halfW = zb.z * 0.5;
            float halfH = zb.w * 0.5;
            if (worldXZ.x >= zb.x - halfW && worldXZ.x <= zb.x + halfW &&
                worldXZ.y >= zb.y - halfH && worldXZ.y <= zb.y + halfH) {
              alpha *= 0.3;
              break;
            }
          }
        }

        gl_FragColor = vec4(0.101, 0.083, 0.077, alpha);
      }
    `;
  }

  /**
   * Update fog rendering (called each frame)
   * Copies the manager's fogState buffer directly to the texture when dirty
   */
  update(_dt: number = 1 / 60): void {
    if (!this.game.fogOfWarManager) return;

    const fogManager = this.game.fogOfWarManager;

    if (fogManager.fogDirty) {
      const fogState = fogManager.fogState;
      if (fogState && this.fogTextureData && this.fogTexture) {
        // Keep a complete CPU copy for initial uploads and WebGL context restoration.
        this.fogTextureData.set(fogState);
        const dirty = fogManager.fogDirtyBounds;
        if (!dirty) {
          this.pendingFogUpload.makeEmpty();
          if (!this.fullFogUploadPending) {
            this.fullFogUploadPending = true;
            this.fogTexture.needsUpdate = true;
          }
        } else if (!this.fullFogUploadPending) {
          const region = this.pendingFogUpload;
          region.min.x = Math.min(region.min.x, dirty.minX);
          region.min.y = Math.min(region.min.y, dirty.minZ);
          region.max.x = Math.max(region.max.x, dirty.maxX);
          region.max.y = Math.max(region.max.y, dirty.maxZ);
        }
      }
      fogManager.clearFogDirty();
    }

    // Update inverse view-projection matrix for screen-to-world ray casting
    if (this.fogMaterial) {
      const camera = this.game.camera;
      // CameraController moves before this update, but Three refreshes the
      // camera matrix during render. Use this frame's transform now.
      camera.updateMatrixWorld();
      this._vpMatrix.multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse);
      this._invVPMatrix.copy(this._vpMatrix).invert();
      this.fogMaterial.uniforms['inverseViewProjection']!.value.copy(this._invVPMatrix);
    }
  }

  /**
   * Set fog plane visibility
   */
  setVisible(visible: boolean): void {
    if (this.fogPlane) {
      this.fogPlane.visible = visible;
    }
  }

  /**
   * Set capture zone bounds for fog reduction over captured zones
   */
  setCaptureZones(zones: { x: number; z: number; width: number; height: number }[]): void {
    this.numCaptureZones = Math.min(zones.length, MAX_CAPTURE_ZONES);
    for (let i = 0; i < this.numCaptureZones; i++) {
      const z = zones[i]!;
      const base4 = i * 4;
      this.captureZoneBounds[base4] = z.x;
      this.captureZoneBounds[base4 + 1] = z.z;
      this.captureZoneBounds[base4 + 2] = z.width;
      this.captureZoneBounds[base4 + 3] = z.height;
      this.captureZoneCaptured[i] = 0.0;
    }
    if (this.fogMaterial) {
      this.fogMaterial.uniforms['numCaptureZones']!.value = this.numCaptureZones;
    }
  }

  /**
   * Update whether a capture zone is player-captured (reduces fog over it)
   */
  updateCaptureZoneOwner(index: number, isPlayerCaptured: boolean): void {
    if (index < 0 || index >= MAX_CAPTURE_ZONES) return;
    this.captureZoneCaptured[index] = isPlayerCaptured ? 1.0 : 0.0;
  }

  /**
   * Dispose of all resources
   */
  dispose(): void {
    if (this.fogPlane) {
      this.scene.remove(this.fogPlane);
      this.fogPlane.geometry.dispose();
    }

    if (this.fogMaterial) {
      this.fogMaterial.dispose();
      this.fogMaterial = null;
    }

    if (this.fogTexture) {
      this.fogTexture.dispose();
      this.fogTexture = null;
    }

    if (this.heightTexture) {
      this.heightTexture.dispose();
      this.heightTexture = null;
    }

    this.backdrop?.dispose();
    this.backdrop = null;
    this.fogTextureData = null;
    this.fogPlane = null;
    this.pendingFogUpload.makeEmpty();
  }
}
