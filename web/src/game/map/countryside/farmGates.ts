import * as THREE from 'three';
import type { Countryside, TerrainSampler } from './types';

const POST_WIDTH = 0.32;
const POST_HEIGHT = 1.55;
const POST_DEPTH = 0.16;
const LEAF_HEIGHT = 1.03;
const LEAF_OFFSET = 0.24;

export function renderFarmGates(group: THREE.Group, gates: Countryside['farmAccess']['gates'], groundAt: TerrainSampler, materials: Set<THREE.Material>): void {
  if (gates.length === 0) return;

  const groupOfGates = new THREE.Group();
  groupOfGates.name = 'paddock-gates';
  group.add(groupOfGates);

  const postGeometry = new THREE.BoxGeometry(1, 1, 1);
  const tubeGeometry = new THREE.CylinderGeometry(0.5, 0.5, 1, 8);
  const timber = new THREE.MeshStandardMaterial({ color: 0x887052, roughness: 0.92 });
  const galvanizedSteel = new THREE.MeshStandardMaterial({ color: 0xb0bcb6, metalness: 0.28, roughness: 0.54 });
  const hardware = new THREE.MeshStandardMaterial({ color: 0x4f5a55, metalness: 0.25, roughness: 0.65 });
  materials.add(timber).add(galvanizedSteel).add(hardware);
  const vertical = new THREE.Vector3(0, 1, 0);
  const transform = new THREE.Object3D();
  const posts: THREE.Matrix4[] = [];
  const leaves: THREE.Matrix4[] = [];
  const fittings: THREE.Matrix4[] = [];

  function addPost(position: THREE.Vector3, aboveGround: number) {
    transform.position.set(position.x, position.y + (aboveGround - POST_DEPTH) / 2, position.z);
    transform.scale.set(POST_WIDTH, aboveGround + POST_DEPTH, POST_WIDTH);
    transform.quaternion.identity();
    transform.updateMatrix();
    posts.push(transform.matrix.clone());
  }

  function addTube(batch: THREE.Matrix4[], start: THREE.Vector3, end: THREE.Vector3, diameter: number) {
    const axis = new THREE.Vector3().subVectors(end, start);
    transform.position.copy(start).lerp(end, 0.5);
    transform.scale.set(diameter, axis.length(), diameter);
    transform.quaternion.setFromUnitVectors(vertical, axis.normalize());
    transform.updateMatrix();
    batch.push(transform.matrix.clone());
  }

  for (const { start, end } of gates) {
    const width = Math.hypot(end.x - start.x, end.z - start.z);
    const dx = (end.x - start.x) / width;
    const dz = (end.z - start.z) / width;

    function gatePoint(along: number, across: number, elevation: number) {
      return new THREE.Vector3(start.x + along * dx - across * dz, elevation, start.z + along * dz + across * dx);
    }

    const startGround = groundAt(start.x, start.z);
    const endGround = groundAt(end.x, end.z);
    const hingeAlong = -0.15;
    const receiverAlong = width - 0.1;
    const latchReach = 0.11;
    const leafLength = receiverAlong - hingeAlong - latchReach - 0.08;
    const tipAlong = hingeAlong - leafLength;
    let leafBottom = startGround + 0.28;
    for (let i = 0; i <= 8; i++) {
      const sample = gatePoint(THREE.MathUtils.lerp(hingeAlong, tipAlong, i / 8), LEAF_OFFSET, 0);
      leafBottom = Math.max(leafBottom, groundAt(sample.x, sample.z) + 0.19);
    }
    const leafTop = leafBottom + LEAF_HEIGHT;

    addPost(gatePoint(0, 0, startGround), Math.max(POST_HEIGHT, leafTop - startGround + 0.1));
    addPost(gatePoint(width, 0, endGround), Math.max(POST_HEIGHT, leafTop - endGround + 0.1));

    // Fold the leaf back beside the wire, leaving the full opening for the track.
    for (let i = 0; i <= 4; i++) {
      const y = leafBottom + LEAF_HEIGHT * i / 4;
      const diameter = i === 0 || i === 4 ? 0.09 : 0.058;
      addTube(leaves, gatePoint(hingeAlong, LEAF_OFFSET, y), gatePoint(tipAlong, LEAF_OFFSET, y), diameter);
    }
    for (const along of [hingeAlong, tipAlong]) {
      addTube(leaves, gatePoint(along, LEAF_OFFSET, leafBottom), gatePoint(along, LEAF_OFFSET, leafTop), 0.09);
    }
    addTube(leaves, gatePoint(hingeAlong, LEAF_OFFSET, leafBottom), gatePoint(tipAlong, LEAF_OFFSET, leafTop), 0.064);

    for (const y of [leafBottom + 0.13, leafTop - 0.13]) {
      addTube(fittings, gatePoint(hingeAlong, 0.08, y), gatePoint(hingeAlong, LEAF_OFFSET, y), 0.095);
      addTube(fittings, gatePoint(hingeAlong, LEAF_OFFSET, y - 0.075), gatePoint(hingeAlong, LEAF_OFFSET, y + 0.075), 0.117);
    }

    const latchHeight = leafTop - 0.22;
    addTube(fittings, gatePoint(tipAlong + 0.28, LEAF_OFFSET, latchHeight), gatePoint(tipAlong - latchReach, LEAF_OFFSET, latchHeight), 0.072);
    addTube(fittings, gatePoint(tipAlong - latchReach, LEAF_OFFSET, latchHeight), gatePoint(tipAlong - latchReach, LEAF_OFFSET, latchHeight + 0.13), 0.072);
    addTube(fittings, gatePoint(receiverAlong, 0.08, latchHeight), gatePoint(receiverAlong, LEAF_OFFSET, latchHeight), 0.09);
    addTube(fittings, gatePoint(receiverAlong, LEAF_OFFSET, latchHeight - 0.075), gatePoint(receiverAlong, LEAF_OFFSET, latchHeight + 0.075), 0.105);
  }

  function addBatch(name: string, geometry: THREE.BufferGeometry, material: THREE.Material, matrices: THREE.Matrix4[]) {
    const mesh = new THREE.InstancedMesh(geometry, material, matrices.length);
    mesh.name = name;
    matrices.forEach((matrix, index) => mesh.setMatrixAt(index, matrix));
    groupOfGates.add(mesh);
  }

  addBatch('farm-gate-posts', postGeometry, timber, posts);
  addBatch('farm-gate-leaves', tubeGeometry, galvanizedSteel, leaves);
  addBatch('farm-gate-hardware', tubeGeometry, hardware, fittings);
}
