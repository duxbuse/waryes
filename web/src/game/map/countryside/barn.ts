import * as THREE from 'three';
import type { Building } from '../../../data/types';
import type { SurfaceResources, TerrainSampler } from './types';

function corrugatedSteel() {
  const side = 64;
  const pixels = new Uint8Array(side * side * 4);
  let random = 81;
  for (let i = 0; i < side * side; i++) {
    const flute = Math.cos((i % side) * Math.PI / 4);
    random = (Math.imul(random, 1664525) + 1013904223) >>> 0;
    const shade = 210 + Math.round(flute * 18) + (random >>> 29);
    pixels.set([shade, shade, shade, 255], i * 4);
  }
  const texture = new THREE.DataTexture(pixels, side, side);
  texture.colorSpace = THREE.SRGBColorSpace;
  texture.wrapS = THREE.RepeatWrapping;
  texture.wrapT = THREE.RepeatWrapping;
  texture.magFilter = THREE.LinearFilter;
  texture.minFilter = THREE.LinearMipmapLinearFilter;
  texture.generateMipmaps = true;
  texture.needsUpdate = true;
  return texture;
}

function createMaterials(resources: SurfaceResources) {
  const map = corrugatedSteel();
  const materials = {
    wall: new THREE.MeshStandardMaterial({ color: 0x855a46, roughness: 0.94 }),
    roof: new THREE.MeshStandardMaterial({ color: 0x929a98, map, roughness: 0.84 }),
    door: new THREE.MeshStandardMaterial({ color: 0x564d41, roughness: 0.95 }),
    foundation: new THREE.MeshStandardMaterial({ color: 0x9c9587, roughness: 0.93 }),
  };
  Object.values(materials).forEach(material => resources.materials.add(material));
  resources.textures.add(map);
  return materials;
}

export function createCountrysideBarnRenderer(resources: SurfaceResources) {
  let materials: ReturnType<typeof createMaterials> | undefined;

  return (building: Building, groundAt: TerrainSampler): THREE.Group => {
    const { wall, roof, door, foundation } = materials ??= createMaterials(resources);
    const { width, depth, height, x, z, rotation = 0 } = building;
    const group = new THREE.Group();
    group.name = 'countryside-barn';
    group.position.set(x, groundAt(x, z), z);
    group.rotation.y = rotation;
    group.userData.building = building;

    function addBox(name: string, material: THREE.Material, size: [number, number, number], position: [number, number, number]) {
      const mesh = new THREE.Mesh(new THREE.BoxGeometry(...size), material);
      mesh.name = name;
      mesh.position.set(...position);
      mesh.castShadow = true;
      mesh.receiveShadow = true;
      group.add(mesh);
      return mesh;
    }

    addBox('barn-foundation', foundation, [width, 0.96, depth], [0, -0.06, 0]);
    addBox('barn-walls', wall, [width, height, depth], [0, height / 2, 0]);
    const halfWidth = width / 2;
    const halfDepth = depth / 2;
    const rise = Math.min(width * 0.16, height * 0.43);
    const gables = new THREE.BufferGeometry();
    gables.setAttribute('position', new THREE.Float32BufferAttribute([
      -halfWidth, height, halfDepth, halfWidth, height, halfDepth, 0, height + rise, halfDepth,
      halfWidth, height, -halfDepth, -halfWidth, height, -halfDepth, 0, height + rise, -halfDepth,
    ], 3));
    gables.computeVertexNormals();
    const ends = new THREE.Mesh(gables, wall);
    ends.name = 'barn-gable-walls';
    ends.castShadow = true;
    group.add(ends);

    const pitch = Math.atan2(rise, halfWidth);
    const roofWidth = halfWidth + 0.45;
    const roofDepth = depth + 0.9;
    const panelWidth = roofWidth / Math.cos(pitch);
    for (const side of [-1, 1]) {
      const panel = addBox(side === -1 ? 'barn-roof-west' : 'barn-roof-east', roof,
        [panelWidth, 0.18, roofDepth], [side * roofWidth / 2, height + rise - Math.tan(pitch) * roofWidth / 2, 0]);
      panel.rotation.z = -side * pitch;
      const uvs = panel.geometry.getAttribute('uv');
      for (let i = 0; i < uvs.count; i++) {
        // The broad faces of BoxGeometry run along panel width in U and length in V.
        uvs.setXY(i, uvs.getY(i) * roofDepth / 4.8, uvs.getX(i));
      }
    }
    addBox('barn-ridge-flashing', roof, [0.29, 0.13, roofDepth], [0, height + rise + 0.07, 0]);

    const doorWidth = width * 0.46;
    const doorHeight = height * 0.7;
    // Both gable ends are wide enough to move equipment through the working building.
    for (const end of [-1, 1]) {
      const name = end === 1 ? 'front' : 'back';
      addBox(`barn-equipment-door-${name}`, door, [doorWidth, doorHeight, 0.16], [0, doorHeight / 2 + 0.13, end * halfDepth]);
      addBox(`barn-door-track-${name}`, foundation, [doorWidth * 1.19, 0.17, 0.21], [0, doorHeight + 0.22, end * halfDepth]);
    }
    return group;
  };
}
