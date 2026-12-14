import * as THREE from 'three';
import { tacticalInks } from '../rendering/tacticalPalette';

function material(color: string) {
  return new THREE.MeshBasicMaterial({ color, side: THREE.DoubleSide });
}

const player = material(tacticalInks.player);
const ally = material(tacticalInks.ally);
const enemy = material(tacticalInks.enemy);

export function getUnitMaterial(team: string, ownerId: string): THREE.MeshBasicMaterial {
  return team === 'enemy' ? enemy : ownerId === 'player' ? player : ally;
}
