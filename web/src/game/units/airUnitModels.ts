import { TorusGeometry } from 'three';
import type { UnitModelBuilder } from './UnitModelBuilder';

type AirModel = (model: UnitModelBuilder) => void;

/** Small recessed emitters for airframes without a separate articulated part. */
function emitter(model: UnitModelBuilder, slot: number, x: number, y: number, z: number): void {
  const start = model.vertexCount;
  model.beam([x, y, z - 0.32], [x, y, z + 0.32], 0.105, 'metal', 6, 0.08);
  model.mount(start, [x, y, z], [x, y, z + 0.32], slot, 'fixed');
}

function rotorDuct(model: UnitModelBuilder, x: number, y: number, z: number, radius: number): void {
  const duct = new TorusGeometry(radius, 0.11, 5, 12);
  duct.rotateX(Math.PI / 2);
  duct.translate(x, y, z);
  model.add(duct, 'armor');
  model.cylinder(radius * 0.24, radius * 0.27, 0.23, x, y, z, 'metal');
  model.box(radius * 1.78, 0.08, 0.14, x, y, z, 'trim');
  model.box(0.14, 0.08, radius * 1.78, x, y, z, 'trim');
}

function exposedRotor(model: UnitModelBuilder, y: number, radius: number): void {
  model.cylinder(0.15, 0.21, 0.29, 0, y - 0.12, 0, 'metal');
  model.slab([
    [-radius, -0.15], [-0.45, -0.08], [radius, -0.24], [radius, 0.04],
    [0.45, 0.11], [-radius, 0.18],
  ], 0.08, y, 'trim');
  model.slab([
    [-0.13, -radius * 0.87], [0.08, -radius * 0.87], [0.13, radius * 0.87],
    [-0.09, radius * 0.87],
  ], 0.08, y + 0.008, 'trim');
  model.hull(0.42, 0.17, 0.42, 0, y + 0.08, 0, 'team');
}

function exhaust(model: UnitModelBuilder, x: number, y: number, z: number, radius: number): void {
  model.beam([x, y, z], [x, y, z - 0.34], radius, 'metal', 8, radius * 0.87);
  model.beam([x, y, z - 0.33], [x, y, z - 0.4], radius * 0.65, 'power');
}

function fins(model: UnitModelBuilder, x: number, z: number, height: number): void {
  model.hull(0.17, height, 0.83, -x, height * 0.55, z, 'armor');
  model.hull(0.17, height, 0.83, x, height * 0.55, z, 'armor');
}

function cabin(model: UnitModelBuilder, w: number, h: number, d: number, y: number, z: number): void {
  model.hull(w, h, d, 0, y, z, 'armor');
  model.hull(w * 0.76, h * 0.78, d * 0.47, 0, y + h * 0.24, z + d * 0.29, 'glass');
  model.box(w * 0.05, h * 0.52, d * 0.42, 0, y + h * 0.38, z + d * 0.32, 'edge');
}

function ravenRotorframe(model: UnitModelBuilder): void {
  cabin(model, 1.25, 0.72, 2.48, 0, 0.2);
  model.hull(1.27, 0.39, 1.11, 0, 0.31, -0.06, 'chassis');
  model.hull(0.83, 0.14, 0.78, 0, 0.54, -0.02, 'team');
  model.beam([0, 0.13, -0.62], [0, 0.22, -2.04], 0.27, 'armor', 6, 0.13);
  model.hull(0.24, 0.76, 0.66, 0, 0.36, -1.93, 'trim');
  model.slab([[-0.85, -1.7], [0.85, -1.7], [0.5, -2.12], [-0.5, -2.12]], 0.12, 0.21, 'armor');
  model.slab([[-1.2, -0.73], [1.2, -0.73], [0.8, 0.18], [-0.8, 0.18]], 0.16, -0.18, 'trim');
  exposedRotor(model, 0.77, 2.25);
}

function falconFrame(model: UnitModelBuilder, rotorRadius: number): void {
  cabin(model, 1.24, 0.72, 2.26, -0.04, 0.43);
  model.hull(1.48, 0.42, 1.22, 0, 0.2, -0.07, 'chassis');
  model.box(0.86, 0.12, 0.75, 0, 0.46, -0.12, 'team');
  model.slab([[-1.65, -0.48], [1.65, -0.48], [1.65, 0.08], [-1.65, 0.08]], 0.23, 0, 'chassis');
  rotorDuct(model, -1.58, 0.14, -0.28, rotorRadius);
  rotorDuct(model, 1.58, 0.14, -0.28, rotorRadius);
  model.hull(0.48, 0.55, 1.84, 0, 0, -1.02, 'armor');
  model.hull(0.27, 0.69, 0.76, 0, 0.36, -1.88, 'trim');
  exhaust(model, -0.47, -0.08, -0.78, 0.23);
  exhaust(model, 0.47, -0.08, -0.78, 0.23);
}

function falconAntiTank(model: UnitModelBuilder): void {
  falconFrame(model, 0.67);
  emitter(model, 0, 0, -0.29, 1.49);
  for (const x of [-1.06, 1.06]) {
    model.hull(0.5, 0.39, 1.24, x, 0.04, 0.82, 'trim');
    model.box(0.37, 0.12, 0.67, x, 0.29, 0.79, 'team');
    const start = model.vertexCount;
    for (const offset of [-0.105, 0.105]) {
      model.beam([x + offset, -0.01, 1.18], [x + offset, -0.01, 1.54], 0.09, 'metal');
    }
    model.mount(start, [x, -0.01, 1.18], [x, -0.01, 1.54], 1, 'fixed');
  }
}

function falconRotary(model: UnitModelBuilder): void {
  falconFrame(model, 0.85);
  emitter(model, 1, 0.49, -0.14, 1.29);
  const start = model.vertexCount;
  model.hull(0.59, 0.36, 0.72, 0, -0.23, 1.42, 'metal');
  for (const x of [-0.15, 0, 0.15]) {
    model.beam([x, -0.22, 1.55], [x, -0.22, 2.11], 0.072, 'metal', 6);
  }
  model.box(0.37, 0.14, 0.17, 0, -0.18, 1.94, 'trim');
  model.mount(start, [0, -0.22, 1.42], [0, -0.22, 2.11], 0, 'fixed');
}

function gravLander(model: UnitModelBuilder): void {
  model.hull(1.85, 0.79, 2.69, 0, 0.09, -0.45, 'chassis');
  cabin(model, 1.43, 0.58, 1.39, -0.02, 1.08);
  emitter(model, 0, 0, -0.24, 1.73);
  model.hull(1.5, 0.29, 1.89, 0, 0.57, -0.48, 'cargo');
  for (const z of [-1.13, 0.16]) {
    model.box(3.38, 0.19, 0.35, 0, -0.12, z, 'trim');
    model.box(1.61, 0.15, 0.29, 0, 0.75, z, 'team');
    for (const x of [-1.42, 1.42]) {
      model.hull(0.62, 0.45, 0.69, x, -0.19, z, 'armor');
      model.cylinder(0.25, 0.31, 0.29, x, -0.44, z, 'metal');
      model.cylinder(0.15, 0.18, 0.11, x, -0.59, z, 'power');
    }
  }
  model.hull(1.35, 0.19, 0.7, 0, -0.48, -1.87, 'trim');
}

function ravenHunter(model: UnitModelBuilder): void {
  ravenRotorframe(model);
  for (const x of [-0.88, 0.88]) {
    emitter(model, 2, x, -0.27, 0.45);
    model.hull(0.37, 0.29, 1.11, x, -0.13, 0.1, 'chassis');
    const start = model.vertexCount;
    model.beam([x, -0.12, 0.37], [x, -0.12, 0.8], 0.11, 'power', 6, 0.08);
    model.mount(start, [x, -0.12, 0.37], [x, -0.12, 0.8], 1, 'fixed');
  }
  const start = model.vertexCount;
  model.beam([0, -0.12, 1.2], [0, -0.12, 1.88], 0.13, 'trim', 6, 0.09);
  model.beam([0, -0.12, 1.82], [0, -0.12, 1.98], 0.1, 'power', 6);
  model.mount(start, [0, -0.12, 1.2], [0, -0.12, 1.98], 0, 'fixed');
}

function dropship(model: UnitModelBuilder, titan: boolean): void {
  const rear = titan ? -3.16 : -2.33;
  model.troopBay(rear, 0.74, titan ? 3.37 : 3.08);
  emitter(model, 0, 0, 0.89, 3.72);
  model.slab([[-1.3, -0.4], [1.3, -0.4], [1.25, 2.05], [0, 3.83], [-1.25, 2.05]], 0.73, 0.9, 'trim');
  for (const side of [-1, 1]) {
    const x = side * (titan ? 2.23 : 1.95);
    emitter(model, 1, x, 1.42, 1.66);
    emitter(model, 2, side * 1.04, 0.84, 2.23);
    const tip = side * (titan ? 4.22 : 3.38);
    model.slab([
      [side, rear * 0.82], [x, rear * 0.93], [tip, 1.79], [x, 0.64], [side, 1.17],
    ], 0.36, 1.28, 'trim');
    model.beam([x, 1.59, rear], [x, 1.41, 1.6], titan ? 1.02 : 0.84, 'armor', 6, titan ? 0.61 : 0.39);
    model.fin(0.56, titan ? 1.7 : 1.27, 2.65, x, 2.09, rear + 0.68, 'trim');
    model.box(0.48, 0.13, 0.83, x, titan ? 2.29 : 2.07, -0.28, 'team');
    exhaust(model, x, 1.59, rear, titan ? 0.77 : 0.62);
    model.beam([x, 0.96, rear + 0.47], [x, 0.43, -0.14], 0.31, 'chassis', 6, 0.24);
    if (titan) {
      model.hull(0.93, 0.84, 2.79, x * 1.31, 1, -0.97, 'trim');
      exhaust(model, x * 1.31, 1, -2.27, 0.42);
    }
  }
}

function novaFuselage(model: UnitModelBuilder): void {
  for (const x of [-0.47, 0.47]) emitter(model, 0, x, -0.16, 1.21);
  model.slab([
    [-0.66, -1.74], [0.66, -1.74], [0.67, 0.4], [0.47, 1.43], [0, 2.14],
    [-0.47, 1.43], [-0.67, 0.4],
  ], 0.51, 0, 'armor');
  model.hull(0.77, 0.37, 1.75, 0, 0.22, 0.61, 'chassis');
  model.hull(0.55, 0.27, 0.96, 0, 0.45, 0.84, 'glass');
  model.box(0.55, 0.17, 0.066, 0, 0.51, 0.69, 'edge');
  model.slab([[-0.18, 1.48], [0.18, 1.48], [0, 2.12]], 0.04, 0.26, 'edge');
  model.hull(0.87, 0.21, 0.89, 0, 0.27, -0.63, 'team');
  exhaust(model, -0.35, 0, -1.68, 0.23);
  exhaust(model, 0.35, 0, -1.68, 0.23);
}

function novaAirSuperiority(model: UnitModelBuilder): void {
  model.slab([
    [-2.1, -1.26], [-0.56, 0.62], [0.56, 0.62], [2.1, -1.26],
    [1.83, -1.58], [0.64, -1.24], [-0.64, -1.24], [-1.83, -1.58],
  ], 0.17, -0.11, 'trim');
  novaFuselage(model);
  fins(model, 0.56, -1.39, 0.58);
  for (const x of [-1.66, 1.66]) {
    const start = model.vertexCount;
    model.beam([x, -0.08, -1.46], [x, -0.08, -0.03], 0.14, 'metal', 6, 0.09);
    model.mount(start, [x, -0.08, -0.69], [x, -0.08, -0.03], 1, 'fixed');
    model.hull(0.26, 0.12, 0.48, x, 0.08, -0.77, 'team');
  }
}

function novaInterceptor(model: UnitModelBuilder): void {
  model.slab([
    [-2.3, -1.22], [-0.65, 0.99], [0.65, 0.99], [2.3, -1.22],
    [1.14, -1.39], [0.62, -1.09], [-0.62, -1.09], [-1.14, -1.39],
  ], 0.24, -0.11, 'chassis');
  novaFuselage(model);
  model.hull(0.19, 0.7, 1.05, 0, 0.53, -1.32, 'armor');
  for (const x of [-1.26, 1.26]) {
    model.hull(0.39, 0.2, 0.62, x, 0.055, -0.77, 'team');
    const start = model.vertexCount;
    model.beam([x, -0.17, -0.19], [x, -0.17, 0.39], 0.12, 'metal', 6, 0.06);
    model.mount(start, [x, -0.17, -0.19], [x, -0.17, 0.39], 1, 'fixed');
  }
}

function novaStrike(model: UnitModelBuilder): void {
  model.slab([
    [-2.42, -0.57], [-0.62, 0.8], [0.62, 0.8], [2.42, -0.57], [2.18, -1.04],
    [0.77, -0.93], [0.63, -1.45], [-0.63, -1.45], [-0.77, -0.93], [-2.18, -1.04],
  ], 0.25, -0.14, 'trim');
  novaFuselage(model);
  fins(model, 0.46, -1.36, 0.38);
  for (const x of [-1.46, 1.46]) {
    model.hull(0.55, 0.42, 1.34, x, 0.05, -0.12, 'chassis');
    model.hull(0.4, 0.12, 0.77, x, 0.32, -0.1, 'team');
    const start = model.vertexCount;
    model.beam([x, 0.04, 0.28], [x, 0.04, 0.77], 0.19, 'metal', 8, 0.09);
    model.mount(start, [x, 0.04, 0.28], [x, 0.04, 0.77], 1, 'fixed');
  }
}

function novaBomber(model: UnitModelBuilder): void {
  model.slab([
    [-2.46, -1.24], [-2.02, 0.62], [-0.67, 0.8], [0.67, 0.8], [2.02, 0.62], [2.46, -1.24],
    [1.26, -1.43], [-1.26, -1.43],
  ], 0.27, -0.07, 'trim');
  novaFuselage(model);
  model.hull(1.44, 0.43, 1.35, 0, -0.13, -0.27, 'chassis');
  for (const x of [-1.37, 1.37]) {
    model.hull(0.81, 0.45, 1.03, x, 0.07, -0.31, 'cargo');
    model.box(0.66, 0.11, 0.33, x, 0.35, -0.44, 'team');
    model.sphere(0.31, 0.24, 0.55, x, -0.16, 0.52, 'metal');
  }
}

function skyfortressCore(model: UnitModelBuilder): void {
  emitter(model, 2, 0, -0.44, 2.06);
  cabin(model, 2.29, 1.1, 3.95, 0, 0.18);
  model.hull(1.77, 0.59, 2.63, 0, 0.31, -0.48, 'chassis');
  model.hull(0.79, 0.71, 1.03, 0, 0.64, -1.33, 'armor');
  model.box(0.46, 0.13, 0.59, 0, 1.02, -1.37, 'team');
}

function skyfortressBomber(model: UnitModelBuilder): void {
  model.slab([
    [-3.22, -1.69], [-2.6, -0.26], [-0.98, 0.86], [0.98, 0.86], [2.6, -0.26],
    [3.22, -1.69], [1.62, -1.97], [-1.62, -1.97],
  ], 0.32, -0.16, 'trim');
  skyfortressCore(model);
  for (const x of [-1.82, 1.82]) {
    emitter(model, 1, x, 0.01, 1.15);
    model.hull(1.09, 0.78, 2.54, x, -0.04, -0.39, 'armor');
    model.hull(0.71, 0.24, 1.65, x, 0.42, -0.35, 'cargo');
    model.box(0.65, 0.12, 0.41, x, 0.57, -0.35, 'team');
    model.sphere(0.35, 0.3, 0.56, x, 0.02, 0.65, 'metal');
    exhaust(model, x, -0.03, -1.59, 0.42);
  }
}

function skyfortressDestroyer(model: UnitModelBuilder): void {
  model.slab([
    [-2.47, -1.57], [-1.91, 0.67], [-0.89, 1.18], [0.89, 1.18], [1.91, 0.67],
    [2.47, -1.57], [1.48, -2.12], [-1.48, -2.12],
  ], 0.36, -0.18, 'trim');
  skyfortressCore(model);
  model.hull(0.92, 0.54, 0.8, 0, 0.76, 0.24, 'chassis');
  model.hull(0.64, 0.18, 0.49, 0, 1.08, 0.27, 'glass');
  for (const x of [-1.46, 1.46]) {
    model.hull(0.84, 0.57, 2.52, x, 0.11, -0.56, 'chassis');
    emitter(model, 1, x, -0.06, 0.72);
    model.hull(0.65, 0.29, 0.91, x, 0.5, 0.1, 'armor');
    model.box(0.48, 0.11, 0.45, x, 0.71, -0.1, 'team');
    const start = model.vertexCount;
    model.beam([x, 0.57, 0.39], [x, 0.73, 1.48], 0.155, 'metal', 8, 0.115);
    model.mount(start, [x, 0.57, 0.39], [x, 0.73, 1.48], 0, 'fixed');
    exhaust(model, x, 0.11, -1.77, 0.38);
  }
}

function talonFuselage(model: UnitModelBuilder): void {
  emitter(model, 0, 0, -0.13, 2.08);
  model.slab([
    [-0.59, -1.74], [0.59, -1.74], [0.65, 0.31], [0.37, 1.45], [0, 2.27],
    [-0.37, 1.45], [-0.65, 0.31],
  ], 0.43, 0.02, 'armor');
  model.hull(0.69, 0.27, 1.26, 0, 0.22, 0.56, 'chassis');
  model.hull(0.43, 0.21, 0.86, 0, 0.39, 0.9, 'glass');
  model.box(0.45, 0.16, 0.06, 0, 0.42, 0.78, 'edge');
  model.slab([[-0.2, 1.4], [0, 1.68], [0.2, 1.4], [0, 2.22]], 0.04, 0.24, 'edge');
  model.hull(0.76, 0.16, 0.66, 0, 0.25, -0.56, 'team');
  for (const x of [-0.4, 0.4]) model.fin(0.33, 0.78, 1.39, x, 0.21, -1.22, 'trim');
  exhaust(model, -0.31, 0.01, -1.55, 0.23);
  exhaust(model, 0.31, 0.01, -1.55, 0.23);
}

function talonWings(model: UnitModelBuilder, span: number, tip: number): void {
  for (const side of [-1, 1]) {
    const x = side * span;
    model.slab([
      [side * 0.46, -1.68], [x * 0.71, -1.02], [x * 0.94, 0.14], [x, tip],
      [x * 0.68, 0.35], [x * 0.44, -0.03], [side * 0.46, 0.23],
    ], 0.22, -0.04, 'trim');
    model.slab([
      [side * 0.54, -1.5], [x * 0.68, -0.94], [x * 0.89, 0.19], [x * 0.96, tip * 0.86],
      [x * 0.68, 0.28], [x * 0.45, -0.13], [side * 0.54, 0.09],
    ], 0.12, 0.08, 'armor');
    model.slab([[x, tip], [x * 0.85, tip * 0.53], [x * 0.89, 0.02]], 0.055, 0.143, 'edge');
  }
  talonFuselage(model);
}

function talonInterceptor(model: UnitModelBuilder): void {
  talonWings(model, 2.23, 2.14);
  for (const x of [-1.5, 1.5]) {
    emitter(model, 1, x, -0.12, 0.18);
    model.hull(0.36, 0.1, 0.69, x, 0.18, -0.41, 'team');
  }
}

function talonStrike(model: UnitModelBuilder): void {
  talonWings(model, 2.68, 1.64);
  for (const x of [-1.37, 1.37]) {
    model.hull(0.62, 0.27, 1.2, x, 0.1, -0.39, 'trim');
    model.hull(0.41, 0.12, 0.65, x, 0.29, -0.52, 'team');
    const start = model.vertexCount;
    model.beam([x, 0.07, -0.03], [x, 0.07, 0.52], 0.15, 'metal', 6, 0.075);
    model.beam([x, 0.07, 0.42], [x, 0.07, 0.57], 0.08, 'power', 6, 0.035);
    model.mount(start, [x, 0.07, -0.03], [x, 0.07, 0.57], 1, 'fixed');
  }
}

function starFighter(model: UnitModelBuilder): void {
  model.slab([
    [-2.76, -0.59], [-1.14, 0.39], [-0.53, 1.29], [0.53, 1.29], [1.14, 0.39],
    [2.76, -0.59], [1.99, -0.97], [1.22, -1.78], [0.73, -1.3], [-0.73, -1.3],
    [-1.22, -1.78], [-1.99, -0.97],
  ], 0.18, -0.02, 'trim');
  model.slab([
    [-2.48, -0.56], [-1.02, 0.36], [-0.5, 1.09], [0.5, 1.09], [1.02, 0.36],
    [2.48, -0.56], [1.8, -0.9], [1.23, -1.51], [0.68, -1.19], [-0.68, -1.19],
    [-1.23, -1.51], [-1.8, -0.9],
  ], 0.15, 0.08, 'chassis');
  talonFuselage(model);
  for (const x of [-1.12, 1.12]) {
    emitter(model, 1, x, 0.03, 0.2);
    model.hull(0.51, 0.37, 1.46, x, 0.09, -0.51, 'armor');
    model.box(0.28, 0.12, 0.75, x, 0.35, -0.47, 'power');
    exhaust(model, x, 0.09, -1.17, 0.23);
  }
}

function titanBomber(model: UnitModelBuilder): void {
  model.slab([
    [-3.46, -1.24], [-2.87, 0.04], [-1.22, 0.78], [-0.72, 1.48], [0.72, 1.48],
    [1.22, 0.78], [2.87, 0.04], [3.46, -1.24], [1.35, -1.93], [-1.35, -1.93],
  ], 0.26, -0.08, 'trim');
  model.slab([
    [-3.11, -1.16], [-2.63, -0.08], [-1.2, 0.56], [-0.68, 1.31], [0.68, 1.31],
    [1.2, 0.56], [2.63, -0.08], [3.11, -1.16], [1.31, -1.74], [-1.31, -1.74],
  ], 0.25, 0.05, 'chassis');
  cabin(model, 1.8, 0.72, 3.4, 0.06, 0.18);
  model.hull(1.09, 0.13, 0.89, 0, 0.54, -0.49, 'team');
  for (const x of [-1.83, 1.83]) {
    model.hull(0.94, 0.56, 2.04, x, -0.03, -0.33, 'cargo');
    model.box(0.62, 0.12, 0.35, x, 0.33, -0.38, 'team');
    model.sphere(0.35, 0.28, 0.59, x, -0.16, 0.61, 'metal');
    exhaust(model, x, -0.02, -1.25, 0.36);
  }
}

function flight(build: AirModel): AirModel {
  return model => {
    build(model);
    model.pair([0.56, 0.76, 0.71], 1.63, 0.93);
  };
}

export const AIR_UNIT_MODELS: Record<string, AirModel> = {
  helicopter: ravenRotorframe,
  aircraft: novaInterceptor,
  sdf_falcon_gunship_at: flight(falconAntiTank),
  sdf_falcon_gunship_rotary: flight(falconRotary),
  sdf_grav_lander: flight(gravLander),
  sdf_nova_fighter_asf: flight(novaAirSuperiority),
  sdf_nova_fighter_bomber: flight(novaBomber),
  sdf_nova_fighter_interceptor: flight(novaInterceptor),
  sdf_nova_fighter_strike: flight(novaStrike),
  sdf_skyfortress_bomber: skyfortressBomber,
  sdf_skyfortress_destroyer: skyfortressDestroyer,
  vanguard_raven_dropship: model => dropship(model, false),
  vanguard_raven_hunter: ravenHunter,
  vanguard_star_fighter: starFighter,
  vanguard_talon_interceptor: talonInterceptor,
  vanguard_talon_strike: talonStrike,
  vanguard_titan_bomber: titanBomber,
  vanguard_titan_dropship: model => dropship(model, true),
};
