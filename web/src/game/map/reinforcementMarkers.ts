import * as THREE from 'three';
import type { GameMap } from '../../data/types';
import type { SurfaceResources, TerrainSampler } from './countryside/types';

const ENTRY_RADIUS = { highway: 8, secondary: 6, dirt: 4, air: 10 };
const BLUE = 0x4a9eff;
const RED = 0xff4a4a;

/** One batch per flat layer. Markers never intercept orders aimed at the ground. */
export function renderReinforcementMarkers(
  parent: THREE.Group, map: GameMap, groundAt: TerrainSampler, resources: SurfaceResources,
): void {
  const transform = new THREE.Object3D();
  const color = new THREE.Color();
  function layer(group: THREE.Group, geometry: THREE.BufferGeometry, count: number, order: number, opacity: number) {
    const material = new THREE.MeshBasicMaterial({ transparent: true, opacity, depthTest: false, depthWrite: false });
    resources.materials.add(material);
    const mesh = new THREE.InstancedMesh(geometry.rotateX(-Math.PI / 2), material, count);
    mesh.renderOrder = order;
    mesh.raycast = () => {};
    group.add(mesh);
    return mesh;
  }

  const resupply = new THREE.Group();
  resupply.name = 'resupply-points';
  const entries = new THREE.Group();
  entries.name = 'entry-points';
  parent.add(resupply, entries);

  const points = map.resupplyPoints.filter(point => point.isActive);
  if (points.length) {
    // The same radius is used by the simulation. Keep the arrow inside the ring.
    const ring = new THREE.Shape();
    ring.absarc(0, 0, 1, 0, Math.PI * 2, false);
    const hole = new THREE.Path();
    hole.absarc(0, 0, 0.94, 0, Math.PI * 2, true);
    ring.holes.push(hole);
    const arrow = new THREE.Shape();
    arrow.moveTo(-0.38, -0.41);
    arrow.lineTo(0, -0.81);
    arrow.lineTo(0.38, -0.41);
    arrow.lineTo(0, -0.57);
    arrow.closePath();
    const arrows = layer(resupply, new THREE.ShapeGeometry([ring, arrow], 24), points.length, 95, 0.78);
    arrows.material.depthTest = true;
    points.forEach(({ x, z, direction, radius, team }, i) => {
      transform.position.set(x, groundAt(x, z) + 0.5, z);
      transform.scale.setScalar(radius);
      transform.rotation.y = direction;
      transform.updateMatrix();
      arrows.setMatrixAt(i, transform.matrix);
      arrows.setColorAt(i, color.set(team === 'player' ? BLUE : RED));
    });
    arrows.computeBoundingSphere();
  }

  const active = map.entryPoints.filter(point => point.team === 'player');
  if (!active.length) return;
  const fill = layer(entries, new THREE.CircleGeometry(1, 32), active.length, 98, 0.24);
  const center = layer(entries, new THREE.CircleGeometry(0.42, 24), active.length, 99, 0.82);
  const rim = layer(entries, new THREE.RingGeometry(0.94, 1, 32), active.length, 100, 0.78);
  fill.material.color.set(BLUE);
  center.material.color.set(BLUE);
  transform.rotation.y = 0;
  active.forEach(({ x, z, type }, i) => {
    transform.position.set(x, groundAt(x, z) + 0.6, z);
    transform.scale.setScalar(ENTRY_RADIUS[type]);
    transform.updateMatrix();
    fill.setMatrixAt(i, transform.matrix);
    center.setMatrixAt(i, transform.matrix);
    rim.setMatrixAt(i, transform.matrix);
  });
  for (const mesh of [fill, center, rim]) mesh.computeBoundingSphere();
}
