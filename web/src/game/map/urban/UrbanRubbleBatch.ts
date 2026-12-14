import * as THREE from 'three';

const rubbleAttributes = [['position', 3], ['normal', 3], ['color', 3], ['uv', 2]] as const;

function rubbleAttribute(array: Float32Array | Uint32Array, itemSize: number): THREE.BufferAttribute {
  const attribute = new THREE.BufferAttribute(array, itemSize).setUsage(THREE.DynamicDrawUsage);
  // A newly allocated WebGL buffer uploads its entire array on the first draw.
  return attribute.onUpload(() => attribute.clearUpdateRanges());
}

/** Keep one draw per chunk and upload only the newly exposed rubble. */
export class UrbanRubbleBatch {
  readonly mesh: THREE.Mesh;
  private readonly bounds = new THREE.Box3();
  private vertexCount = 0;
  private indexCount = 0;

  constructor(material: THREE.Material, x: number, z: number) {
    this.mesh = new THREE.Mesh(new THREE.BufferGeometry(), material);
    this.mesh.name = 'urban-building-rubble';
    this.mesh.position.set(x, 0, z);
    this.mesh.castShadow = true;
    this.mesh.receiveShadow = true;
    this.mesh.raycast = () => {};
  }

  append(piece: THREE.BufferGeometry): void {
    const sourceIndex = piece.getIndex()!;
    const additionalVertices = piece.getAttribute('position').count;
    const geometry = this.ensureCapacity(additionalVertices, sourceIndex.count);
    for (const [name] of rubbleAttributes) {
      const source = piece.getAttribute(name);
      const attribute = geometry.getAttribute(name) as THREE.BufferAttribute;
      const start = this.vertexCount * attribute.itemSize;
      attribute.array.set(source.array, start);
      attribute.addUpdateRange(start, source.array.length);
      attribute.needsUpdate = true;
    }
    const index = geometry.getIndex()!;
    for (let i = 0; i < sourceIndex.count; i++) {
      index.array[this.indexCount + i] = this.vertexCount + sourceIndex.array[i]!;
    }
    index.addUpdateRange(this.indexCount, sourceIndex.count);
    index.needsUpdate = true;

    this.vertexCount += additionalVertices;
    this.indexCount += sourceIndex.count;
    geometry.setDrawRange(0, this.indexCount);
    piece.computeBoundingBox();
    this.bounds.union(piece.boundingBox!);
    geometry.boundingBox = this.bounds;
    this.bounds.getBoundingSphere(geometry.boundingSphere ??= new THREE.Sphere());
  }

  private ensureCapacity(additionalVertices: number, additionalIndices: number): THREE.BufferGeometry {
    const current = this.mesh.geometry;
    const vertices = current.getAttribute('position')?.count ?? 0;
    const indices = current.getIndex()?.count ?? 0;
    const requiredVertices = this.vertexCount + additionalVertices;
    const requiredIndices = this.indexCount + additionalIndices;
    if (requiredVertices <= vertices && requiredIndices <= indices) return current;

    // Preserve populated ranges as the chunk grows, leaving room for the next collapse.
    const geometry = new THREE.BufferGeometry();
    const vertexCapacity = Math.max(requiredVertices, 2 * Math.max(vertices, additionalVertices));
    const indexCapacity = Math.max(requiredIndices, 2 * Math.max(indices, additionalIndices));
    for (const [name, itemSize] of rubbleAttributes) {
      const array = new Float32Array(vertexCapacity * itemSize);
      const existing = current.getAttribute(name);
      if (existing) array.set(existing.array.subarray(0, this.vertexCount * itemSize));
      geometry.setAttribute(name, rubbleAttribute(array, itemSize));
    }
    const indexArray = new Uint32Array(indexCapacity);
    const existingIndex = current.getIndex();
    if (existingIndex) indexArray.set(existingIndex.array.subarray(0, this.indexCount));
    geometry.setIndex(rubbleAttribute(indexArray, 1));

    this.mesh.geometry = geometry;
    current.dispose();
    return geometry;
  }
}
