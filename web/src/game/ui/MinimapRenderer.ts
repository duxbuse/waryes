/**
 * MinimapRenderer - Renders the tactical minimap
 *
 * Shows:
 * - Terrain (roads, buildings, forests)
 * - Capture zones with ownership colors
 * - Friendly units (always visible)
 * - Enemy units (only in visible areas)
 * - Camera viewport rectangle
 * - Click to move camera, right-click to issue move orders
 */

import * as THREE from 'three';
import { GamePhase } from '@shared/core/GamePhase';
import type { GameMap } from '../../data/types';
import { BIOME_CONFIGS } from '../../data/biomeConfigs';
import type { ClientGameContext } from '../../core/ClientGameContext';
import { traceUrbanRiver } from '../map/urban/traceUrbanRiver';
import { tacticalInks } from '../rendering/tacticalPalette';

export class MinimapRenderer {
  private readonly game: ClientGameContext;
  private readonly canvas: HTMLCanvasElement;
  private readonly ctx: CanvasRenderingContext2D;

  private map: GameMap | null = null;
  private pixelsPerMeter = 1;
  private offsetX = 0;
  private offsetY = 0;

  // Cached terrain canvas (static - only redrawn on map change)
  private terrainCache: HTMLCanvasElement | null = null;
  private terrainCacheDirty = true;

  // Colors - dynamic based on biome
  private COLORS = {
    background: '#0a0a0a',
    field: '#2d4a3e',
    forest: '#1a2d1a',
    road: '#8c785e',
    building: '#ac9e83',
    water: '#1a3a5a',
    hill: '#4a5a3a',

    // Teams
    friendly: tacticalInks.player,
    ally: tacticalInks.ally,
    enemy: tacticalInks.enemy,
    neutral: tacticalInks.neutral,

    // UI
    camera: '#fff2d4',
    cameraFill: 'rgba(255, 239, 206, 0.06)',
  };

  constructor(game: ClientGameContext) {
    this.game = game;

    const canvas = document.getElementById('minimap-canvas') as HTMLCanvasElement;
    if (!canvas) {
      throw new Error('Minimap canvas not found');
    }

    this.canvas = canvas;
    const ctx = canvas.getContext('2d');
    if (!ctx) {
      throw new Error('Could not get 2D context for minimap');
    }
    this.ctx = ctx;

    // Setup canvas click handling
    this.setupEventHandlers();
  }

  private setupEventHandlers(): void {
    this.canvas.addEventListener('click', (e) => {
      this.handleClick(e);
    });

    this.canvas.addEventListener('contextmenu', (e) => {
      e.preventDefault();
      this.handleRightClick(e);
    });
  }

  private canvasCoordinates(e: MouseEvent) {
    const rect = this.canvas.getBoundingClientRect();
    return {
      x: (e.clientX - rect.left) * this.canvas.width / (rect.width || this.canvas.width),
      y: (e.clientY - rect.top) * this.canvas.height / (rect.height || this.canvas.height),
    };
  }

  private handleClick(e: MouseEvent): void {
    if (!this.map) return;
    const {x, y} = this.canvasCoordinates(e);

    // Convert minimap coordinates to world coordinates
    // Minimap pixel -> map local coords -> world coords (centered at 0,0)
    const mapCenterX = this.map.width / 2;
    const mapCenterZ = this.map.height / 2;
    const worldX = (x - this.offsetX) / this.pixelsPerMeter - mapCenterX;
    const worldZ = (y - this.offsetY) / this.pixelsPerMeter - mapCenterZ;

    // Move camera to this position
    this.game.cameraController.setPosition(worldX, worldZ);
  }

  private handleRightClick(e: MouseEvent): void {
    if (!this.map) return;

    const {x, y} = this.canvasCoordinates(e);

    // Convert minimap coordinates to world coordinates
    // Minimap pixel -> map local coords -> world coords (centered at 0,0)
    const mapCenterX = this.map.width / 2;
    const mapCenterZ = this.map.height / 2;
    const worldX = (x - this.offsetX) / this.pixelsPerMeter - mapCenterX;
    const worldZ = (y - this.offsetY) / this.pixelsPerMeter - mapCenterZ;

    // Issue move command to selected units
    const selectedUnits = this.game.selectionManager.getSelectedUnits();
    if (selectedUnits.length > 0) {
      const target = new THREE.Vector3(worldX, 0, worldZ);
      this.game.unitManager.issueMoveCommand(selectedUnits, target, e.shiftKey);
    }
  }

  setMap(map: GameMap): void {
    this.map = map;
    this.calculateScale();
    this.applyBiomeColors(map.biome);
    this.terrainCacheDirty = true; // Invalidate terrain cache on new map
  }

  clearMap(): void {
    this.map = null;
    this.terrainCacheDirty = true;
  }

  /**
   * Apply biome-specific colors to the minimap
   */
  private applyBiomeColors(biome: string): void {
    if (!biome) {
      console.warn('MinimapRenderer: No biome specified, using default colors');
      return;
    }

    const biomeConfig = BIOME_CONFIGS[biome as keyof typeof BIOME_CONFIGS];
    if (!biomeConfig) {
      console.warn(`MinimapRenderer: Unknown biome '${biome}', using default colors`);
      return;
    }

    // Muted terrain inks keep the unit markers legible in every biome.
    const ink = (base: number, biome: number) =>
      '#' + new THREE.Color(base).lerp(new THREE.Color(biome), 0.12).getHexString();
    this.COLORS.field = ink(0x514b3e, biomeConfig.groundColor);
    this.COLORS.forest = ink(0x252921, biomeConfig.forestColor);
    this.COLORS.water = ink(0x1d2c30, biomeConfig.waterColor ?? 0x1a3a5a);
    this.COLORS.hill = ink(0x373128, biomeConfig.groundColor);
  }

  private calculateScale(): void {
    if (!this.map) return;

    const canvasWidth = this.canvas.width;
    const canvasHeight = this.canvas.height;

    // Calculate scale to fit map in canvas (fill entire canvas)
    const scaleX = canvasWidth / this.map.width;
    const scaleY = canvasHeight / this.map.height;
    this.pixelsPerMeter = Math.min(scaleX, scaleY);

    // Calculate offsets to center map
    this.offsetX = (canvasWidth - this.map.width * this.pixelsPerMeter) / 2;
    this.offsetY = (canvasHeight - this.map.height * this.pixelsPerMeter) / 2;
  }

  render(): void {
    if (!this.map) return;

    try {
      const ctx = this.ctx;
      const canvas = this.canvas;

      // Clear canvas
      ctx.fillStyle = this.COLORS.background;
      ctx.fillRect(0, 0, canvas.width, canvas.height);

      // Save context
      ctx.save();
      ctx.translate(this.offsetX, this.offsetY);

      // Render terrain
      this.renderTerrain();

      // Render buildings
      this.renderBuildings();

      // Render deployment zones (during setup phase)
      this.renderDeploymentZones();

      // Render capture zones
      this.renderCaptureZones();

      // Render resupply points
      this.renderResupplyPoints();

      // Render units
      this.renderUnits();

      // Render camera viewport
      this.renderCameraViewport();

      // Restore context
      ctx.restore();
    } catch (error) {
      console.error('MinimapRenderer: Error during render:', error);
    }
  }

  private renderTerrain(): void {
    if (!this.map) return;

    // Terrain is static — render to offscreen cache once, then blit each frame
    if (this.terrainCacheDirty || !this.terrainCache) {
      this.rebuildTerrainCache();
      this.terrainCacheDirty = false;
    }

    if (this.terrainCache) {
      this.ctx.drawImage(this.terrainCache, 0, 0);
    }
  }

  /**
   * Rebuild the offscreen terrain cache canvas (called once per map change)
   * Replaces 65K+ fillRect calls per frame with a single drawImage blit
   */
  private rebuildTerrainCache(): void {
    if (!this.map) return;

    const terrain = this.map.terrain;
    const cellSize = this.map.cellSize;
    const urban = this.map.urban;
    const urbanRiver = urban?.river;

    // Create offscreen canvas matching the terrain area dimensions
    const cacheWidth = Math.ceil(this.map.width * this.pixelsPerMeter);
    const cacheHeight = Math.ceil(this.map.height * this.pixelsPerMeter);

    if (!this.terrainCache) {
      this.terrainCache = document.createElement('canvas');
    }
    this.terrainCache.width = cacheWidth;
    this.terrainCache.height = cacheHeight;

    const cacheCtx = this.terrainCache.getContext('2d');
    if (!cacheCtx) return;

    for (let z = 0; z < terrain.length; z++) {
      for (let x = 0; x < terrain[z]!.length; x++) {
        const cell = terrain[z]![x]!;

        let color = this.COLORS.field;
        if (cell.type === 'forest') color = this.COLORS.forest;
        else if (cell.type === 'road' && !urban) color = this.COLORS.road;
        else if ((cell.type === 'water' && urbanRiver?.kind !== 'coast') || (cell.type === 'river' && !urbanRiver)) color = this.COLORS.water;
        else if (cell.type === 'hill') color = this.COLORS.hill;

        const pixelSize = cellSize * this.pixelsPerMeter;
        const pixelX = Math.round(x * pixelSize);
        const pixelY = Math.round(z * pixelSize);
        const nextX = Math.round((x + 1) * pixelSize);
        const nextY = Math.round((z + 1) * pixelSize);

        cacheCtx.fillStyle = color;
        cacheCtx.fillRect(pixelX, pixelY, nextX - pixelX, nextY - pixelY);
      }
    }

    if (urban) {
      const { width, height, roads, bridges } = this.map;
      const screenX = (x: number) => (x + width / 2) * this.pixelsPerMeter;
      const screenZ = (z: number) => (z + height / 2) * this.pixelsPerMeter;
      if (urbanRiver) {
        cacheCtx.fillStyle = this.COLORS.water;
        traceUrbanRiver(cacheCtx, urbanRiver, screenX, screenZ);
        cacheCtx.fill();
      }

      cacheCtx.strokeStyle = this.COLORS.road;
      cacheCtx.lineJoin = 'round';
      for (const road of roads) {
        const first = road.points[0];
        if (!first) continue;
        cacheCtx.lineWidth = Math.max(0.7, road.width * this.pixelsPerMeter);
        cacheCtx.beginPath();
        cacheCtx.moveTo(screenX(first.x), screenZ(first.z));
        for (let index = 1; index < road.points.length; index++) {
          const { x, z } = road.points[index]!;
          cacheCtx.lineTo(screenX(x), screenZ(z));
        }
        cacheCtx.stroke();
      }

      cacheCtx.strokeStyle = '#d6cbb8';
      for (const { x, z, angle, length, width } of bridges) {
        const dx = Math.cos(angle) * length / 2;
        const dz = Math.sin(angle) * length / 2;
        cacheCtx.lineWidth = Math.max(1.3, width * this.pixelsPerMeter);
        cacheCtx.beginPath();
        cacheCtx.moveTo(screenX(x - dx), screenZ(z - dz));
        cacheCtx.lineTo(screenX(x + dx), screenZ(z + dz));
        cacheCtx.stroke();
      }
    }

    // Print a faint survey grid once onto the static terrain.
    cacheCtx.fillStyle = '#efd7a514';
    for (let i = 1; i < 6; i++) {
      cacheCtx.fillRect(Math.round(cacheWidth * i / 6), 0, 1, cacheHeight);
      cacheCtx.fillRect(0, Math.round(cacheHeight * i / 6), cacheWidth, 1);
    }
  }

  private renderBuildings(): void {
    if (!this.map) return;

    const ctx = this.ctx;
    const mapCenterX = this.map.width / 2;
    const mapCenterZ = this.map.height / 2;

    ctx.fillStyle = this.COLORS.building;
    for (const building of this.map.buildings) {
      // Convert world coordinates (centered at 0,0) to minimap coordinates
      const x = (building.x + mapCenterX) * this.pixelsPerMeter;
      const z = (building.z + mapCenterZ) * this.pixelsPerMeter;
      const w = building.width * this.pixelsPerMeter;
      const h = building.depth * this.pixelsPerMeter;

      // Buildings don't have rotation in this implementation
      ctx.fillRect(x - w / 2, z - h / 2, w, h);
    }
  }

  private renderDeploymentZones(): void {
    if (!this.map) return;

    // Only show deployment zones during setup phase
    if (this.game.phase !== GamePhase.Setup) return;

    const ctx = this.ctx;
    const mapCenterX = this.map.width / 2;
    const mapCenterZ = this.map.height / 2;

    for (const zone of this.map.deploymentZones) {
      // Don't show enemy deployment zone - hidden by fog of war
      if (zone.team === 'enemy') continue;

      // Convert world coordinates to minimap coordinates
      const minX = (zone.minX + mapCenterX) * this.pixelsPerMeter;
      const minZ = (zone.minZ + mapCenterZ) * this.pixelsPerMeter;
      const maxX = (zone.maxX + mapCenterX) * this.pixelsPerMeter;
      const maxZ = (zone.maxZ + mapCenterZ) * this.pixelsPerMeter;

      const width = maxX - minX;
      const height = maxZ - minZ;

      // Determine color based on team
      const color = zone.team === 'player' ? this.COLORS.friendly : this.COLORS.enemy;

      // Draw deployment zone rectangle (semi-transparent fill)
      ctx.fillStyle = color + '30'; // 30 = ~19% opacity
      ctx.fillRect(minX, minZ, width, height);

      // Draw border
      ctx.strokeStyle = color;
      ctx.lineWidth = 2;
      ctx.strokeRect(minX, minZ, width, height);
    }
  }

  private renderCaptureZones(): void {
    if (!this.map) return;

    const ctx = this.ctx;
    const mapCenterX = this.map.width / 2;
    const mapCenterZ = this.map.height / 2;

    for (const zone of this.map.captureZones) {
      // Convert world coordinates (centered at 0,0) to minimap coordinates
      const x = (zone.x + mapCenterX) * this.pixelsPerMeter;
      const z = (zone.z + mapCenterZ) * this.pixelsPerMeter;
      const w = zone.width * this.pixelsPerMeter;
      const h = zone.height * this.pixelsPerMeter;

      // Determine color based on ownership
      let color = this.COLORS.neutral;
      if (zone.owner === 'player') color = this.COLORS.friendly;
      else if (zone.owner === 'enemy') color = this.COLORS.enemy;

      // Draw zone rectangle
      ctx.fillStyle = color + '40'; // Semi-transparent fill
      ctx.fillRect(x - w / 2, z - h / 2, w, h);

      ctx.strokeStyle = color;
      ctx.lineWidth = 2;
      ctx.strokeRect(x - w / 2, z - h / 2, w, h);
    }
  }

  private renderResupplyPoints(): void {
    if (!this.map) return;

    const ctx = this.ctx;
    const mapCenterX = this.map.width / 2;
    const mapCenterZ = this.map.height / 2;

    for (const point of this.map.resupplyPoints) {
      // Don't show enemy resupply points - hidden by fog of war
      if (point.team === 'enemy') continue;

      // Convert world coordinates to minimap coordinates
      const x = (point.x + mapCenterX) * this.pixelsPerMeter;
      const y = (point.z + mapCenterZ) * this.pixelsPerMeter;
      const radius = point.radius * this.pixelsPerMeter;

      // Determine color based on team
      const color = point.team === 'player' ? this.COLORS.friendly : this.COLORS.enemy;

      // Arrow dimensions
      const arrowLength = radius * 2.5;
      const arrowWidth = radius * 1.0;
      const arrowHeadWidth = radius * 1.5;
      const arrowHeadLength = radius * 0.8;

      // Offset arrow base outside the map edge
      // In minimap: player is at top (y near 0), enemy at bottom (y near canvas height)
      // Player arrows point down into map, enemy arrows point up into map
      const outsideOffset = radius * 0.5;
      const baseY = point.team === 'player'
        ? y - outsideOffset  // Player: offset up (outside top edge)
        : y + outsideOffset; // Enemy: offset down (outside bottom edge)

      // Save context and position at arrow base
      ctx.save();
      ctx.translate(x, baseY);

      // Rotation: arrow shape points UP (-Y), we need to flip based on team
      // Player arrows should point DOWN into battlefield (rotate PI)
      // Enemy arrows should point UP into battlefield (rotate 0)
      // Using: rotate(PI - direction) where player direction=0, enemy direction=PI
      ctx.rotate(Math.PI - point.direction);

      // Draw arrow shape (points UP in local space, -Y direction)
      ctx.beginPath();
      ctx.moveTo(-arrowWidth / 2, 0);
      ctx.lineTo(-arrowWidth / 2, -arrowLength + arrowHeadLength);
      ctx.lineTo(-arrowHeadWidth / 2, -arrowLength + arrowHeadLength);
      ctx.lineTo(0, -arrowLength); // Arrow tip
      ctx.lineTo(arrowHeadWidth / 2, -arrowLength + arrowHeadLength);
      ctx.lineTo(arrowWidth / 2, -arrowLength + arrowHeadLength);
      ctx.lineTo(arrowWidth / 2, 0);
      ctx.closePath();

      // Fill arrow
      ctx.fillStyle = color + 'A0'; // Semi-transparent
      ctx.fill();

      // Stroke arrow border
      ctx.strokeStyle = color;
      ctx.lineWidth = 1.5;
      ctx.stroke();

      // Draw circle at base (spawn point)
      ctx.beginPath();
      ctx.arc(0, 0, radius * 0.35, 0, Math.PI * 2);
      ctx.fillStyle = color;
      ctx.fill();

      ctx.restore();
    }
  }

  private renderUnits(): void {
    if (!this.map) return;

    const ctx = this.ctx;
    const units = this.game.unitManager.getAllUnits();
    const mapCenterX = this.map.width / 2;
    const mapCenterZ = this.map.height / 2;

    for (const unit of units) {
      // Enemy units only visible if fog of war allows it
      if (unit.team !== 'player') {
        if (this.game.fogOfWarManager.isEnabled() &&
          !this.game.fogOfWarManager.isUnitVisible(unit)) {
          continue; // Skip drawing unit not in vision
        }
      }

      // Convert world coordinates (centered at 0,0) to minimap coordinates
      const x = (unit.position.x + mapCenterX) * this.pixelsPerMeter;
      const z = (unit.position.z + mapCenterZ) * this.pixelsPerMeter;

      const color = unit.team === 'enemy' ? this.COLORS.enemy :
        unit.ownerId === 'player' ? this.COLORS.friendly : this.COLORS.ally;

      // Draw unit as small circle
      ctx.beginPath();
      ctx.arc(x, z, 3, 0, Math.PI * 2);
      ctx.fillStyle = color;
      ctx.fill();
      ctx.strokeStyle = '#0a0907';
      ctx.lineWidth = 1;
      ctx.stroke();
    }
  }

  private renderCameraViewport(): void {
    if (!this.map) return;

    const camera = this.game.camera;
    const cameraTarget = this.game.cameraController.targetLookAt;

    // Calculate approximate viewport size based on camera height
    const fov = camera.fov * (Math.PI / 180);
    const height = camera.position.y;
    const viewportHeight = 2 * height * Math.tan(fov / 2);
    const viewportWidth = viewportHeight * camera.aspect;

    // Convert world coordinates to minimap coordinates
    // The map is centered at (0,0), but minimap grid starts at top-left
    const mapCenterX = this.map.width / 2;
    const mapCenterZ = this.map.height / 2;

    // Convert target position (world coords centered at 0,0) to minimap coords
    const x = (cameraTarget.x + mapCenterX) * this.pixelsPerMeter;
    const z = (cameraTarget.z + mapCenterZ) * this.pixelsPerMeter;
    const w = viewportWidth * this.pixelsPerMeter;
    const h = viewportHeight * this.pixelsPerMeter;

    const ctx = this.ctx;

    // Draw viewport rectangle
    ctx.fillStyle = this.COLORS.cameraFill;
    ctx.fillRect(x - w / 2, z - h / 2, w, h);

    ctx.strokeStyle = this.COLORS.camera;
    ctx.lineWidth = 2;
    ctx.strokeRect(x - w / 2, z - h / 2, w, h);
  }
}
