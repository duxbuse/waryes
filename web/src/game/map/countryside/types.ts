import type * as THREE from 'three';
import type { GameMap, Road, RoadType } from '../../../data/types';

export type Countryside = NonNullable<GameMap['countryside']>;
export type WorldPoint = Road['points'][number];
export type TerrainSampler = (x: number, z: number) => number;
export type CountrysideRoad = Omit<Road, 'id' | 'type'> & { id: string; type: RoadType | 'farm-track' };

export interface SurfaceResources {
  materials: Set<THREE.Material>;
  textures: Set<THREE.Texture>;
}
