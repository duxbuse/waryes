import * as THREE from 'three';

/** Keeps world transforms for generated scenery until its root moves. */
export class StaticMapGroup extends THREE.Group {
  private cachedWorldMatrix: THREE.Matrix4 | null = null;
  private readonly staticChildren = new Set<THREE.Object3D>();
  private readonly dynamicDescendants = new Set<THREE.Object3D>();

  cacheStaticTransforms(): void {
    this.updateWorldMatrix(true, true);
    this.cachedWorldMatrix = this.matrixWorld.clone();
    this.children.forEach(child => this.staticChildren.add(child));
    this.traverse(object => {
      object.addEventListener('childadded', this.trackAddedChild);
      object.addEventListener('childremoved', this.forgetRemovedBranch);
    });
  }

  releaseTransformCache(): void {
    if (!this.cachedWorldMatrix) return;
    this.cachedWorldMatrix = null;
    this.staticChildren.clear();
    this.dynamicDescendants.clear();
    this.traverse(this.removeListeners);
  }

  override updateMatrixWorld(force?: boolean): void {
    const cached = this.cachedWorldMatrix;
    if (!cached) {
      super.updateMatrixWorld(force);
      return;
    }

    // A forced scene update does not imply that the map itself moved.
    this.updateWorldMatrix(false, false);
    if (!cached.equals(this.matrixWorld)) {
      cached.copy(this.matrixWorld);
      super.updateMatrixWorld(true);
      return;
    }

    this.matrixWorldNeedsUpdate = false;
    for (const child of this.children) {
      if (!this.staticChildren.has(child)) child.updateMatrixWorld(force);
    }
    for (const object of this.dynamicDescendants) object.updateMatrixWorld(force);
  }

  private readonly trackAddedChild = ({ child }: { child: THREE.Object3D }): void => {
    if (child.parent !== this) this.dynamicDescendants.add(child);
  };

  private readonly forgetRemovedBranch = ({ child }: { child: THREE.Object3D }): void => {
    this.staticChildren.delete(child);
    child.traverse(object => {
      this.dynamicDescendants.delete(object);
      this.removeListeners(object);
    });
  };

  private readonly removeListeners = (object: THREE.Object3D): void => {
    object.removeEventListener('childadded', this.trackAddedChild);
    object.removeEventListener('childremoved', this.forgetRemovedBranch);
  };
}
