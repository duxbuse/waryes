/**
 * CameraController - RTS-style camera controls
 *
 * Features:
 * - WASD/Arrow key panning
 * - Edge panning (mouse at screen edges)
 * - Middle mouse drag panning
 * - Scroll wheel zoom
 * - Height-based speed scaling
 */

import * as THREE from 'three';
import { MAP_SIZES } from '@shared/data/mapSizes';

export interface CameraConfig {
  minHeight: number;
  maxHeight: number;
  panSpeed: number;
  zoomSpeed: number;
  edgePanThreshold: number;
  edgePanSpeed: number;
  smoothing: number;
  // Map bounds - camera cannot pan outside these limits
  minX: number;
  maxX: number;
  minZ: number;
  maxZ: number;
}

const DEFAULT_CONFIG: CameraConfig = {
  minHeight: 5,
  maxHeight: 150,
  panSpeed: 50,
  zoomSpeed: 10,
  edgePanThreshold: 50, // pixels from edge
  edgePanSpeed: 30,
  smoothing: 0.1,
  // Default bounds - will be updated based on map size
  minX: -250,
  maxX: 250,
  minZ: -250,
  maxZ: 250,
};

/**
 * Calculate camera configuration based on map size
 */
function getMapScaledConfig(mapSize: number, wideMap: boolean): Partial<CameraConfig> {
  // The near edge of a square board needs more room at the fixed 55° pitch.
  const maxHeight = Math.max(150, mapSize * (wideMap ? 1 : 0.7));

  // Scale zoom speed proportionally (faster zoom for larger maps)
  const zoomSpeed = Math.max(10, mapSize * 0.02);

  // Scale pan speed for larger maps
  const panSpeed = Math.max(50, mapSize * 0.15);
  const edgePanSpeed = Math.max(30, mapSize * 0.1);

  return { maxHeight, zoomSpeed, panSpeed, edgePanSpeed };
}

export class CameraController {
  private readonly camera: THREE.PerspectiveCamera;
  private readonly canvas: HTMLCanvasElement;
  private readonly config: CameraConfig;

  // Input state
  private readonly keys = new Set<string>();
  // Initialize to center of screen to prevent edge panning on startup
  private mousePosition = { x: window.innerWidth / 2, y: window.innerHeight / 2 };
  private mouseInWindow = true;
  private isDragging = false;
  private lastDragPosition = { x: 0, y: 0 };

  // Target position for smooth movement
  private targetPosition: THREE.Vector3;
  private targetHeight: number;
  private currentHeight: number;
  private wideMap = false;
  private terrainElevation: ((x: number, z: number) => number) | undefined;

  // Fixed pitch angle (in radians) - looking down at 55 degrees
  private readonly PITCH_ANGLE = -55 * (Math.PI / 180);

  constructor(
    camera: THREE.PerspectiveCamera,
    canvas: HTMLCanvasElement,
    config: Partial<CameraConfig> = {}
  ) {
    this.camera = camera;
    this.canvas = canvas;
    this.config = { ...DEFAULT_CONFIG, ...config };

    this.targetPosition = new THREE.Vector3(
      camera.position.x,
      0,
      camera.position.z
    );
    this.targetHeight = camera.position.y;
    this.currentHeight = this.targetHeight;

    // Set initial fixed rotation
    this.camera.rotation.order = 'YXZ';
    this.camera.rotation.x = this.PITCH_ANGLE;
    this.camera.rotation.y = 0;
    this.camera.rotation.z = 0;

    this.setupEventListeners();
  }

  private setupEventListeners(): void {
    // Keyboard
    window.addEventListener('keydown', this.onKeyDown.bind(this));
    window.addEventListener('keyup', this.onKeyUp.bind(this));

    // Mouse
    this.canvas.addEventListener('mousemove', this.onMouseMove.bind(this));
    this.canvas.addEventListener('mousedown', this.onMouseDown.bind(this));
    this.canvas.addEventListener('mouseup', this.onMouseUp.bind(this));

    // Wheel zoom - attach to window so UI overlays don't block it
    window.addEventListener('wheel', this.onWheel.bind(this), { passive: false });

    // Track mouse entering/leaving window for edge panning
    document.addEventListener('mouseenter', this.onMouseEnter.bind(this));
    document.addEventListener('mouseleave', this.onMouseLeave.bind(this));

    // Prevent context menu on right click
    this.canvas.addEventListener('contextmenu', (e) => e.preventDefault());
  }

  private onKeyDown(event: KeyboardEvent): void {
    this.keys.add(event.code);
  }

  private onKeyUp(event: KeyboardEvent): void {
    this.keys.delete(event.code);
  }

  private onMouseEnter(): void {
    this.mouseInWindow = true;
  }

  private onMouseLeave(): void {
    this.mouseInWindow = false;
  }

  private onMouseMove(event: MouseEvent): void {
    this.mousePosition.x = event.clientX;
    this.mousePosition.y = event.clientY;

    if (this.isDragging) {
      const deltaX = event.clientX - this.lastDragPosition.x;
      const deltaY = event.clientY - this.lastDragPosition.y;

      // Move camera in world space (inverted for drag feel)
      const speedMultiplier = this.wideMap
        ? 2 * this.height * Math.tan(THREE.MathUtils.degToRad(this.camera.fov / 2)) / window.innerHeight
        : this.getHeightSpeedMultiplier() * 0.5;
      this.targetPosition.x -= deltaX * speedMultiplier;
      this.targetPosition.z -= deltaY * speedMultiplier;

      this.lastDragPosition.x = event.clientX;
      this.lastDragPosition.y = event.clientY;
    }
  }

  private onMouseDown(event: MouseEvent): void {
    // Middle mouse button for drag
    if (event.button === 1) {
      this.isDragging = true;
      this.lastDragPosition.x = event.clientX;
      this.lastDragPosition.y = event.clientY;
      this.canvas.style.cursor = 'grabbing';
    }
  }

  private onMouseUp(event: MouseEvent): void {
    if (event.button === 1) {
      this.isDragging = false;
      this.canvas.style.cursor = 'default';
    }
  }

  private onWheel(event: WheelEvent): void {
    // Only handle zoom when the wheel event is on the canvas, not on scrollable UI
    const target = event.target as HTMLElement;
    if (target !== this.canvas && !this.canvas.contains(target)) {
      return;
    }

    event.preventDefault();

    const zoomDelta = event.deltaY > 0 ? 1 : -1;
    // Reversible proportional steps cover kilometres without skipping close detail.
    this.setHeight(this.wideMap
      ? (this.targetHeight + 20) * 1.3 ** zoomDelta - 20
      : this.targetHeight + zoomDelta * this.config.zoomSpeed);
  }

  private getHeightSpeedMultiplier(): number {
    if (this.wideMap) return Math.min(2, Math.max(30, this.height) / this.config.panSpeed);
    // Speed scales with camera height
    const heightRatio = this.height / this.config.maxHeight;
    return 0.5 + heightRatio * 1.5;
  }

  update(dt: number): void {
    const speedMultiplier = this.getHeightSpeedMultiplier();
    const moveSpeed = this.config.panSpeed * speedMultiplier * dt;

    // Keyboard panning
    if (this.keys.has('KeyW') || this.keys.has('ArrowUp')) {
      this.targetPosition.z -= moveSpeed;
    }
    if (this.keys.has('KeyS') || this.keys.has('ArrowDown')) {
      this.targetPosition.z += moveSpeed;
    }
    if (this.keys.has('KeyA') || this.keys.has('ArrowLeft')) {
      this.targetPosition.x -= moveSpeed;
    }
    if (this.keys.has('KeyD') || this.keys.has('ArrowRight')) {
      this.targetPosition.x += moveSpeed;
    }

    // Edge panning (only when not dragging and mouse is in window)
    if (!this.isDragging && this.mouseInWindow) {
      const edgeSpeed = this.config.edgePanSpeed * speedMultiplier * dt;
      const threshold = this.config.edgePanThreshold;
      const width = window.innerWidth;
      const height = window.innerHeight;

      if (this.mousePosition.x < threshold) {
        this.targetPosition.x -= edgeSpeed;
      } else if (this.mousePosition.x > width - threshold) {
        this.targetPosition.x += edgeSpeed;
      }

      if (this.mousePosition.y < threshold) {
        this.targetPosition.z -= edgeSpeed;
      } else if (this.mousePosition.y > height - threshold) {
        this.targetPosition.z += edgeSpeed;
      }
    }

    // Clamp target position to map bounds
    this.targetPosition.x = THREE.MathUtils.clamp(
      this.targetPosition.x,
      this.config.minX,
      this.config.maxX
    );
    this.targetPosition.z = THREE.MathUtils.clamp(
      this.targetPosition.z,
      this.config.minZ,
      this.config.maxZ
    );

    // Smooth camera movement
    const smoothing = 1 - Math.pow(this.config.smoothing, dt);

    // Follow the ground beneath the current focus, including intervening ridges.
    const position = this.camera.position;
    const slope = Math.tan(-this.PITCH_ANGLE);
    const z = THREE.MathUtils.lerp(position.z - this.currentHeight / slope, this.targetPosition.z, smoothing);
    this.currentHeight = THREE.MathUtils.lerp(this.currentHeight, this.targetHeight, smoothing);
    position.x = THREE.MathUtils.lerp(position.x, this.targetPosition.x, smoothing);
    position.z = z + this.currentHeight / slope;
    position.y = this.currentHeight + (this.terrainElevation?.(position.x, z) ?? 0);

    // Keep fixed rotation (no lookAt - prevents dizzying rotation)
    this.camera.rotation.x = this.PITCH_ANGLE;
    this.camera.rotation.y = 0;
    this.camera.rotation.z = 0;
  }

  // Public methods for external control
  setPosition(x: number, z: number, immediate = false): void {
    this.targetPosition.x = x;
    this.targetPosition.z = z;
    if (immediate) {
      this.currentHeight = this.targetHeight;
      const ground = this.terrainElevation?.(x, z) ?? 0;
      const zOffset = this.targetHeight / Math.tan(-this.PITCH_ANGLE);
      this.camera.position.set(x, this.targetHeight + ground, z + zOffset);
      this.camera.updateMatrixWorld();
    }
  }

  /**
   * Focus camera on a world position (smooth pan)
   */
  focusOnPosition(position: THREE.Vector3): void {
    this.targetPosition.x = position.x;
    this.targetPosition.z = position.z;
  }

  setHeight(height: number): void {
    this.targetHeight = THREE.MathUtils.clamp(
      height,
      this.config.minHeight,
      this.config.maxHeight
    );
  }

  get height(): number {
    return this.currentHeight;
  }

  get isTacticalView(): boolean {
    return this.height > 60;
  }

  /**
   * Get the position the camera is looking at (for minimap viewport)
   */
  get targetLookAt(): { x: number; z: number } {
    return { x: this.targetPosition.x, z: this.targetPosition.z };
  }

  /**
   * Set the camera bounds and scale settings based on map dimensions
   * Adds some padding so the camera can see the edges
   */
  setBounds(mapWidth: number, mapHeight: number, terrainElevation?: (x: number, z: number) => number,
    useCountrysideControls = terrainElevation !== undefined): void {
    this.terrainElevation = terrainElevation;
    const padding = Math.max(50, Math.max(mapWidth, mapHeight) * 0.05);
    this.config.minX = -mapWidth / 2 - padding;
    this.config.maxX = mapWidth / 2 + padding;
    this.config.minZ = -mapHeight / 2 - padding;
    this.config.maxZ = mapHeight / 2 + padding;

    // Scale camera settings based on map size
    const mapSize = Math.max(mapWidth, mapHeight);
    this.wideMap = mapSize >= MAP_SIZES.large.width;
    const scaledConfig = getMapScaledConfig(mapSize, this.wideMap);
    Object.assign(this.config, scaledConfig);
    if (useCountrysideControls && !this.wideMap) {
      this.config.zoomSpeed = 35;
      this.config.panSpeed = 550;
      this.config.edgePanSpeed = 350;
    }
    this.setHeight(this.targetHeight);
  }
}
