import type * as THREE from 'three';
import type { GamePhase } from '@shared/core/GamePhase';
import type { GameMap } from '../data/types';
import type { CameraController } from './CameraController';
import type { FogOfWarManager } from '../game/managers/FogOfWarManager';
import type { PathfindingManager } from '../game/managers/PathfindingManager';
import type { SelectionManager } from '../game/managers/SelectionManager';
import type { SmokeManager } from '../game/managers/SmokeManager';
import type { NavMeshManager } from '../game/navigation/NavMeshManager';
import type { UnitManager } from '../game/managers/UnitManager';

export interface ClientRenderContext {
  readonly camera: THREE.PerspectiveCamera;
  readonly cameraController: CameraController;
  readonly selectionManager: SelectionManager;
  readonly unitManager: UnitManager;
  readonly fogOfWarManager: FogOfWarManager;
  readonly smokeManager: SmokeManager;
  readonly navMeshManager: NavMeshManager;
  readonly pathfindingManager: PathfindingManager;
  currentMap: GameMap | null;
  readonly phase: GamePhase;
  getElevationAt(x: number, z: number): number;
}
