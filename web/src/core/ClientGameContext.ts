import type * as THREE from 'three';
import type { SimGameContext } from '@shared/core/SimGameContext';
import type { CameraController } from './CameraController';
import type { NavMeshManager } from '../game/navigation/NavMeshManager';
import type { PathfindingManager } from '../game/managers/PathfindingManager';
import type { FogOfWarManager } from '../game/managers/FogOfWarManager';
import type { SelectionManager } from '../game/managers/SelectionManager';
import type { UnitManager } from '../game/managers/UnitManager';
import type { SmokeManager } from '../game/managers/SmokeManager';

/**
 * ClientGameContext - the shared simulation subset plus the client-only
 * pieces needed by render-side systems that do not require the full Game host.
 */
export interface ClientGameContext extends Pick<SimGameContext, 'currentMap' | 'phase' | 'getElevationAt'> {
  readonly camera: THREE.PerspectiveCamera;
  readonly cameraController: CameraController;
  readonly selectionManager: SelectionManager;
  readonly unitManager: UnitManager;
  readonly fogOfWarManager: FogOfWarManager;
  readonly smokeManager: SmokeManager;
  readonly navMeshManager: NavMeshManager;
  readonly pathfindingManager: PathfindingManager;
}
