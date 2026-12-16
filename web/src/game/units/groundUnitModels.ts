import type { UnitModelBuilder } from './UnitModelBuilder';

function tracks(model: UnitModelBuilder, width: number, length: number): void {
  const trackWidth = width * 0.28;
  const trackX = (width - trackWidth) / 2;
  for (const side of [-1, 1]) {
    const x = side * trackX;
    model.box(trackWidth, 0.81, length, x, 0.405, 0, 'chassis');
    model.box(trackWidth, 0.19, length * 0.92, x, 0.9, 0, 'trim');
    for (const z of [-0.31, 0, 0.31]) {
      model.box(trackWidth * 0.32, 0.11, length * 0.21, side * (width / 2 - trackWidth * 0.16), 1, z * length, 'metal');
      const outer = side * (width / 2 + 0.02);
      model.beam([outer - side * 0.12, 0.4, z * length], [outer, 0.4, z * length], 0.32, 'trim', 6);
    }
    model.box(trackWidth * 0.85, 0.43, 0.12, x, 0.48, length * 0.5, 'trim');
    model.box(trackWidth * 0.62, 0.1, 0.13, x, 0.58, length * 0.51, 'metal');
  }
}

function wheels(model: UnitModelBuilder, width: number, axles: readonly number[]): void {
  for (const side of [-1, 1]) {
    const inner = side * (width / 2 - 0.34);
    const outer = side * (width / 2 + 0.14);
    for (const z of axles) {
      model.beam([inner, 0.47, z], [outer, 0.47, z], 0.47, 'chassis', 8);
      model.beam([outer, 0.47, z], [outer + side * 0.04, 0.47, z], 0.26, 'trim', 6);
    }
  }
}

function hullLights(model: UnitModelBuilder, x: number, y: number, z: number): void {
  for (const side of [-1, 1]) {
    model.box(0.28, 0.12, 0.14, x * side, y, z, 'light');
  }
}

function trackedHull(model: UnitModelBuilder, width = 3.15, length = 4.12): void {
  tracks(model, width, length);
  model.hull(width * 0.86, 0.86, length * 0.93, 0, 0.86, 0, 'armor');
  model.hull(width * 0.64, 0.31, length * 0.76, 0, 1.25, -0.05, 'trim');
  for (const side of [-1, 1]) {
    model.box(width * 0.22, 0.49, 0.26, side * width * 0.12, 0.68, length * 0.47, 'metal');
    model.box(width * 0.12, 0.5, 0.28, side * width * 0.12, 0.68, length * 0.47, 'trim');
  }
  model.box(width * 0.38, 0.1, length * 0.17, 0, 1.35, -length * 0.36, 'team');
  hullLights(model, width * 0.30, 0.95, length * 0.47);
}

function radialPod(model: UnitModelBuilder, x: number, y: number, z: number, size: number): void {
  model.cylinder(size * 0.81, size, 0.23, x, y, z, 'chassis');
  model.cylinder(size * 0.76, size * 0.82, 0.13, x, y - 0.12, z, 'power');
}

// A pointed prow flanked by two swept guards, echoing the infantry's pauldrons.
function vanguardHull(model: UnitModelBuilder, width: number, length: number, drive: 'hover' | 'wheels' | 'tracks' = 'hover'): void {
  const w = width / 2;
  const d = length / 2;
  if (drive === 'wheels') {
    model.box(width * 0.87, 0.54, length * 0.74, 0, 0.66, -0.15, 'chassis');
    wheels(model, width, [-1.94, -0.88, 0.53, 1.59]);
  } else if (drive === 'tracks') tracks(model, width, length * 0.86);
  model.slab([
    [-0.6 * w, -0.78 * d], [0.6 * w, -0.78 * d], [0.62 * w, 0.45 * d],
    [0, d], [-0.62 * w, 0.45 * d],
  ], 0.94, 0.86, 'armor');
  model.slab([[-w * 0.39, d * 0.45], [0, d * 0.65], [w * 0.39, d * 0.45], [0, d]], 0.08, 1.34, 'edge');
  for (const side of [-1, 1]) {
    const outer = side * w;
    const x = outer * 0.72;
    if (drive === 'hover') {
      radialPod(model, x, 0.29, -d * 0.56, w * 0.27);
      radialPod(model, x * 0.91, 0.29, d * 0.31, w * 0.26);
    }
    model.slab([
      [outer * 0.45, -d * 0.7], [outer * 0.86, -d], [outer, -d * 0.38],
      [outer * 0.89, d * 0.34], [outer * 0.58, d * 0.81], [outer * 0.49, d * 0.08],
    ], 0.93, 0.86, 'trim');
    model.hull(w * 0.37, 0.4, d * 0.97, x, 1.31, -d * 0.23, 'armor');
    model.fin(w * 0.4, w * 0.55, d * 0.68, x, 1.43, -d * 0.5, 'edge');
    model.box(w * 0.25, 0.08, d * 0.33, x, 1.51, 0, 'team');
    model.beam([x, 1.32, d * 0.31], [x * 0.84, 1.32, d * 0.67], 0.075, 'power', 4, 0.035);
  }
}

function cannon(
  model: UnitModelBuilder, x: number, y: number, fromZ: number, toZ: number, radius: number, rise = 0
): void {
  model.beam([x, y, fromZ], [x, y + rise, toZ], radius, 'metal', 8, radius * 0.78);
  model.beam([x, y, fromZ], [x, y + rise * 0.25, fromZ + (toZ - fromZ) * 0.25], radius * 1.48, 'trim');
  model.beam([x, y + rise * 0.86, toZ - (toZ - fromZ) * 0.14], [x, y + rise, toZ], radius * 1.22, 'chassis');
}

function energyCannon(
  model: UnitModelBuilder, x: number, y: number, fromZ: number, toZ: number, width: number
): void {
  const length = toZ - fromZ;
  model.hull(width, width * 0.77, length, x, y, fromZ + length / 2, 'trim');
  for (const side of [-1, 1]) {
    model.box(width * 0.25, width * 0.12, length * 0.68, x + side * width * 0.27, y + width * 0.39, fromZ + length * 0.58, 'power');
  }
  model.box(width * 0.58, width * 0.42, width * 0.24, x, y, toZ, 'power');
}

function rocketRack(model: UnitModelBuilder, x: number, y: number, z: number, width: number, count: number): void {
  model.hull(width, 0.66, 1.22, x, y, z, 'trim');
  model.box(width * 0.84, 0.12, 0.49, x, y + 0.31, z - 0.2, 'cargo');
  for (let index = 0; index < count; index += 1) {
    const tube = x + width * ((index + 0.5) / count - 0.5);
    model.beam([tube, y + 0.08, z + 0.37], [tube, y + 0.08, z + 0.72], width * 0.37 / count, 'chassis');
  }
}

function comms(model: UnitModelBuilder, x: number, y: number, z: number): void {
  model.hull(0.48, 0.24, 0.48, x, y, z, 'team');
  model.beam([x, y, z], [x, y + 0.89, z], 0.045, 'metal', 6);
  model.box(0.38, 0.16, 0.16, x, y + 0.84, z, 'team');
  model.beam([x + 0.29, y - 0.04, z - 0.22], [x + 0.29, y + 0.57, z - 0.22], 0.041, 'metal', 6);
}

// Small secondary mounts can track independently while the main turret is still turning.
function secondary(model: UnitModelBuilder, x: number, y: number, z: number, slot = 1): void {
  const start = model.vertexCount;
  model.hull(0.38, 0.27, 0.45, x, y, z, 'trim');
  model.beam([x, y, z], [x, y, z + 0.72], 0.065, 'metal', 5);
  model.mount(start, [x, y, z], [x, y, z + 0.72], slot);
}

function bastion(model: UnitModelBuilder, variant: 'standard' | 'hunter' | 'rotary' | 'siege' | 'command'): void {
  trackedHull(model);
  const start = model.vertexCount;
  model.cylinder(0.89, 0.99, 0.24, 0, 1.42, -0.18, 'chassis');
  model.hull(2.16, 0.74, 1.82, 0, 1.7, -0.18, 'armor');
  model.hull(0.82, 0.13, 0.7, -0.33, 2.1, -0.38, 'team');
  model.cylinder(0.23, 0.26, 0.14, 0.49, 2.09, -0.46, 'metal');

  switch (variant) {
    case 'hunter':
      cannon(model, 0, 1.71, 0.43, 3.62, 0.12);
      model.box(0.37, 0.25, 0.39, 0, 1.72, 3.54, 'trim');
      break;
    case 'rotary':
      model.beam([0, 1.68, 0.44], [0, 1.68, 1.94], 0.33, 'trim');
      for (const x of [-0.17, 0, 0.17]) {
        cannon(model, x, 1.69, 1.74, 2.75, 0.082);
      }
      break;
    case 'siege':
      cannon(model, 0, 1.69, 0.4, 1.94, 0.33, 0.56);
      model.hull(0.78, 0.26, 0.8, 0, 2.1, -0.18, 'cargo');
      break;
    case 'command':
      comms(model, 0.64, 2.06, -0.9);
      cannon(model, 0, 1.7, 0.48, 2.93, 0.15);
      break;
    case 'standard':
      cannon(model, 0, 1.7, 0.48, 2.93, 0.15);
      break;
  }
  const tip = variant === 'hunter' ? 3.66 : variant === 'rotary' ? 2.75 : variant === 'siege' ? 1.94 : 2.93;
  model.mount(start, [0, 1.7, -0.18], [0, variant === 'siege' ? 2.25 : 1.7, tip]);
  if (variant !== 'command') {
    secondary(model, 0.92, 1.43, 1.43);
    model.pair([0.58, 0.95, 0.66], 1.075, 0.47);
  }
}

function heavyTank(model: UnitModelBuilder, twin: boolean): void {
  if (twin) {
    vanguardHull(model, 4.84, 5.72);
    const start = model.vertexCount;
    model.cylinder(1.04, 1.46, 1.13, 0, 1.81, -0.55, 'armor', 6);
    model.cylinder(0.79, 1.06, 0.25, 0, 2.46, -0.55, 'trim', 6);
    model.box(0.83, 0.12, 0.65, 0, 2.6, -0.55, 'team');
    for (const x of [-0.54, 0.54]) energyCannon(model, x, 1.99, 0.13, 3.31, 0.42);
    model.mount(start, [0, 1.99, -0.55], [0.54, 1.99, 3.36]);
    secondary(model, -1.36, 1.54, 1.12);
    secondary(model, 1.36, 1.54, 1.12, 2);
    return;
  }
  trackedHull(model, 3.91, 4.86);
  model.hull(2.89, 0.56, 3.06, 0, 1.47, -0.26, 'armor');
  const start = model.vertexCount;
  model.hull(2.57, 0.77, 1.88, 0, 1.98, -0.45, 'trim');
  model.hull(1.1, 0.16, 0.68, 0, 2.46, -0.59, 'team');
  cannon(model, 0, 1.98, 0.23, 3.55, 0.28);
  model.cylinder(0.24, 0.3, 0.21, 0.78, 2.44, -0.73, 'metal');
  model.mount(start, [0, 1.98, -0.45], [0, 1.98, 3.55]);
  for (const side of [-1, 1]) {
    const sideStart = model.vertexCount;
    model.hull(0.66, 0.45, 1.2, side * 1.52, 1.32, 0.78, 'armor');
    model.box(0.42, 0.14, 0.26, side * 1.52, 1.58, 1.0, 'team');
    cannon(model, side * 1.52, 1.55, 1.04, 2.63, 0.11);
    model.mount(sideStart, [side * 1.52, 1.55, 0.78], [side * 1.52, 1.55, 2.63], side < 0 ? 1 : 2);
    model.box(0.51, 0.66, 0.86, side * 1.55, 1.38, -1.46, 'chassis');
    for (const z of [-1.64, -1.26]) {
      model.cylinder(0.16, 0.18, 0.86, side * 1.55, 1.99, z, 'metal', 6);
      model.cylinder(0.18, 0.18, 0.15, side * 1.55, 2.39, z, 'chassis', 6);
    }
  }
  secondary(model, -1.48, 1.97, -0.37, 3);
  secondary(model, 1.48, 1.97, -0.37, 4);
}

function hunterTank(model: UnitModelBuilder, mount: 'kinetic' | 'laser' | 'missile'): void {
  const broad = mount === 'missile';
  const split = mount === 'laser';
  const tail = broad ? 1.86 : 1.33;
  const nose = broad ? 2.12 : 2.83;
  model.slab([[-tail, -2.13], [tail, -2.13], [1.25, 0.78], [0, nose], [-1.25, 0.78]], 0.61, 0.69, 'armor', 0.21);
  for (const side of [-1, 1]) {
    const x = side * tail;
    const point = split ? side * 0.83 : side * 0.38;
    const end = split ? 2.93 : nose * 0.75;
    radialPod(model, side * 1.07, 0.28, 0.55, 0.45);
    radialPod(model, x * 0.87, 0.28, -1.44, 0.52);
    model.slab([[x * 0.61, -2.1], [x * 1.19, -2.25], [side * 1.44, 0.65], [point, end],
      [side * 0.64, 0.37]], 0.4, 0.97, 'trim', 0.14);
    model.beam([side * 1.14, 1.17, 0.43], [point, 1.17, end - 0.13], 0.077, 'edge', 4, 0.013);
    model.box(0.38, 0.09, 0.73, x * 0.8, 1.18, -0.79, 'team');
    model.fin(0.59, broad ? 1.22 : 0.63, 2.19, x * 0.9, 1.1, -1.56, 'edge');
  }
  const start = model.vertexCount;
  model.hull(1.58, 0.48, 1.88, 0, 1.16, -0.33, 'chassis');
  model.hull(0.65, 0.19, 0.97, 0, 1.41, -0.71, 'glass');
  model.box(0.46, 0.09, 0.065, 0, 1.41, -0.21, 'power');

  switch (mount) {
    case 'kinetic':
      cannon(model, 0, 1.23, 0.24, 3.19, 0.16);
      break;
    case 'laser':
      energyCannon(model, 0, 1.28, 0.23, 3.21, 0.49);
      break;
    case 'missile':
      rocketRack(model, -0.58, 1.52, 0.28, 0.91, 2);
      rocketRack(model, 0.58, 1.52, 0.28, 0.91, 2);
      break;
  }
  model.mount(start, [0, 1.26, -0.33], broad ? [0.58, 1.6, 1] : [0, split ? 1.28 : 1.23, split ? 3.27 : 3.19]);
  if (!split) secondary(model, -0.93, 1.26, 0.53);
}

type CarrierMount = 'light' | 'cannon' | 'missile';

function vanguardCarrier(model: UnitModelBuilder, hull: 'vanguard' | 'heavy' | 'storm', mount: CarrierMount): void {
  const heavy = hull === 'heavy';
  const length = heavy ? 5.9 : 5.42;
  vanguardHull(model, heavy ? 4.84 : 4.42, length, heavy ? 'tracks' : 'wheels');
  model.troopBay(-length * 0.4, 0.82, length * 0.41);
  for (const side of [-1, 1]) {
    const x = side * (heavy ? 1.82 : 1.6);
    if (hull === 'storm') {
      model.beam([x, 2.18, 0.2], [x, 2.18, -2.51], 0.41, 'trim', 6, 0.56);
      model.beam([x, 2.18, -2.5], [x, 2.18, -2.62], 0.41, 'power', 6);
    } else {
      model.hull(heavy ? 0.97 : 0.65, heavy ? 1.35 : 0.94, 1.95, x, 1.94, -0.53, 'trim');
      model.box(0.42, 0.1, 0.72, x, heavy ? 2.62 : 2.41, 0.02, 'team');
    }
    model.fin(0.61, heavy ? 1.46 : 1.07, 2.65, x, heavy ? 2.54 : 2.34, -1.26, 'edge');
  }
  const start = model.vertexCount;
  model.hull(heavy ? 1.55 : 1.15, 0.4, 0.92, 0, 3.57, 0.38, 'trim');
  if (mount === 'light') {
    cannon(model, 0, 3.59, 0.62, 1.67, 0.11);
  } else {
    for (const x of [-0.21, 0.21]) cannon(model, x, 3.59, 0.62, 2.25, 0.13);
  }
  model.mount(start, [0, 3.59, 0.38], [mount === 'light' ? 0 : 0.21, 3.59, mount === 'light' ? 1.67 : 2.25]);
  if (mount === 'missile') {
    const pod = model.vertexCount;
    rocketRack(model, 0.91, 3.64, 0, 0.74, 2);
    model.mount(pod, [0.91, 3.64, 0], [0.91, 3.72, 0.72], 1);
    secondary(model, -0.99, 3.53, 0.35, 2);
  } else if (heavy && mount === 'cannon') secondary(model, -0.99, 3.53, 0.35);
}

function sdfCarrier(model: UnitModelBuilder, hull: 'tracked' | 'wheeled' | 'armored', mount: CarrierMount | 'unarmed'): void {
  const heavy = hull === 'armored';
  const width = heavy ? 3.24 : 2.7;
  const length = heavy ? 4.58 : 4.2;
  if (hull === 'wheeled') wheels(model, width, [-1.44, -0.4, 1.26]);
  else tracks(model, width, length);
  model.hull(width * 0.88, 0.75, length, 0, 0.79, 0, 'armor');
  model.hull(width * 0.84, heavy ? 0.84 : 0.69, length * 0.64, 0, 1.37, -0.49, 'armor');
  model.hull(width * 0.72, 0.31, 0.65, 0, 1.31, 0.98, 'glass');
  model.hull(width * 0.6, 0.14, 0.63, 0, 1.78, -1.2, 'team');
  model.box(width * 0.6, 0.49, 0.14, 0, 1.24, -length * 0.47, 'trim');
  hullLights(model, width * 0.32, 0.92, length * 0.49);
  for (const side of [-1, 1]) {
    const x = side * width * 0.42;
    model.box(0.13, 0.42, 0.89, x, 1.34, -0.56, 'team');
    model.box(0.34, 0.54, 0.73, x, 1.19, -1.44, 'cargo');
    model.box(0.36, 0.56, 0.11, x, 1.19, -1.44, 'trim');
  }
  if (mount === 'unarmed') return;
  const start = model.vertexCount;
  model.hull(1.0, 0.38, 0.87, 0, 1.9, 0.15, 'trim');
  if (mount === 'light') {
    cannon(model, 0, 1.97, 0.41, 1.49, 0.11);
  } else {
    model.hull(0.72, 0.31, 0.57, 0, 2.03, 0.56, 'armor');
    energyCannon(model, 0, 2.01, 0.6, 2.08, 0.36);
  }
  model.mount(start, [0, 1.98, 0.15], [0, 1.98, mount === 'light' ? 1.49 : 2.12]);
  if (mount === 'missile') {
    const pod = model.vertexCount;
    rocketRack(model, 0.88, 2.12, 0.04, 0.68, 2);
    model.mount(pod, [0.88, 2.12, 0.04], [0.88, 2.2, 0.76], hull === 'wheeled' ? 1 : 2);
  }
  if (mount !== 'light') secondary(model, -0.72, 1.58, 1.31, mount === 'missile' && hull === 'wheeled' ? 2 : 1);
  model.pair([hull === 'wheeled' ? 0.56 : 0.63, 0.96, 0.69], 1.04, 0.58);
}

function cargoTruck(model: UnitModelBuilder): void {
  wheels(model, 2.41, [-1.58, -0.53, 1.49]);
  model.hull(2.29, 0.57, 4.61, 0, 0.65, -0.05, 'chassis');
  model.hull(2.26, 0.75, 1.64, 0, 1.14, 1.33, 'armor');
  model.hull(1.99, 0.44, 0.93, 0, 1.63, 1.08, 'glass');
  model.hull(2.02, 0.14, 0.98, 0, 1.89, 1.04, 'team');
  model.hull(2.26, 1.08, 2.55, 0, 1.39, -0.94, 'cargo');
  for (const z of [-1.95, -0.99, 0.03]) {
    model.hull(2.31, 0.16, 0.17, 0, 1.93, z, 'trim');
  }
  hullLights(model, 0.75, 0.98, 2.18);
  model.pair([0.65, 0.87, 0.67], 1.05, 0.67);
}

function scoutCarrier(model: UnitModelBuilder): void {
  wheels(model, 2.28, [-1.15, 1.14]);
  model.hull(2.22, 0.6, 3.48, 0, 0.72, 0, 'trim');
  model.hull(1.92, 0.64, 1.51, 0, 1.27, 0.78, 'armor');
  model.hull(1.58, 0.33, 0.85, 0, 1.65, 0.79, 'glass');
  model.box(1.18, 0.12, 0.45, 0, 1.81, 0.71, 'team');
  model.box(1.56, 0.47, 1.48, 0, 1.05, -0.86, 'cargo');
  comms(model, 0.8, 1.45, -0.64);
  hullLights(model, 0.69, 0.88, 1.75);
  model.pair([0.68, 0.81, 0.73], 1.07, 0.7);
}

function transportSkimmer(model: UnitModelBuilder, cargo: boolean): void {
  model.troopBay(cargo ? -2.49 : -2.04, 0.54, 2.59);
  model.slab([[-1.2, -1.68], [1.2, -1.68], [1.16, 0.97], [0, 3.06], [-1.16, 0.97]], 0.81, 0.92, 'armor');
  for (const side of [-1, 1]) {
    const x = side * 1.52;
    radialPod(model, x, 0.33, -1.14, 0.57);
    radialPod(model, x * 0.85, 0.33, 0.78, 0.42);
    model.beam([x, 1.04, -2.21], [side * 1.17, 0.78, 1.85], 0.69, 'trim', 6, 0.28);
    model.beam([x, 1.04, -2.17], [x, 1.04, -2.29], 0.45, 'power', 6);
    model.fin(0.48, 1.32, 2.28, x, 1.49, -1.35, 'edge');
    if (cargo) {
      model.hull(0.86, 1.13, 2.08, x, 1.86, -0.25, 'cargo');
      for (const z of [-0.82, 0.32]) model.box(0.9, 1.18, 0.18, x, 1.86, z, 'trim');
    }
  }
  if (cargo) {
    const start = model.vertexCount;
    energyCannon(model, 0, 3.53, 0, 1.39, 0.28);
    model.mount(start, [0, 3.53, 0], [0, 3.53, 1.42]);
  }
  else model.hull(0.62, 0.31, 0.93, 0, 3.41, 0.05, 'glass');
}

function skimmer(model: UnitModelBuilder, variant: 'command' | 'auto' | 'fusion' | 'missile'): void {
  model.slab([[-0.87, -1.75], [0.87, -1.75], [0.87, 0.39], [0, 2.44], [-0.87, 0.39]], 0.51, 0.68, 'armor');
  for (const side of [-1, 1]) {
    const x = side * 0.87;
    radialPod(model, x, 0.28, -1.11, 0.48);
    radialPod(model, x * 0.87, 0.28, 0.71, 0.35);
    model.hull(0.76, 0.47, 1.53, x, 0.73, -0.74, 'trim');
    model.slab([
      [x * 0.58, 0.06], [x * 1.3, -0.24], [x * 1.17, 0.81],
      variant === 'fusion' ? [x * 0.81, 2.29] : [x * 0.35, 1.77],
    ], 0.34, 0.7, 'trim', 0.19);
    model.box(0.32, 0.1, 0.95, x, 0.98, -0.73, 'team');
    model.box(0.33, 0.16, 0.14, x, 0.56, -1.52, 'power');
    model.fin(0.39, 0.55, 1.77, x, 0.93, -1.38, 'edge');
  }
  model.hull(0.91, 0.37, 1.21, 0, 1.02, 0.47, 'glass');
  const start = model.vertexCount;

  switch (variant) {
    case 'command':
      model.hull(1.13, 0.39, 1.06, 0, 1.02, -0.68, 'trim');
      comms(model, 0.15, 1.29, -0.74);
      secondary(model, -0.22, 1.33, -0.36, 0);
      break;
    case 'auto':
      model.hull(0.75, 0.38, 0.81, 0, 1.17, -0.54, 'trim');
      cannon(model, 0, 1.28, -0.34, 1.4, 0.15);
      model.mount(start, [0, 1.28, -0.54], [0, 1.28, 1.4]);
      break;
    case 'fusion':
      model.hull(1.1, 0.38, 1.01, 0, 1.16, -0.46, 'trim');
      energyCannon(model, 0, 1.26, -0.63, 1.63, 0.54);
      model.mount(start, [0, 1.26, -0.46], [0, 1.26, 1.69]);
      break;
    case 'missile':
      rocketRack(model, -0.63, 1.27, -0.39, 0.67, 2);
      rocketRack(model, 0.63, 1.27, -0.39, 0.67, 2);
      model.mount(start, [0, 1.27, -0.39], [0.63, 1.35, 0.33]);
      secondary(model, 0, 1.26, 0.75);
      break;
  }
}

function reconBike(model: UnitModelBuilder, outrider: boolean): void {
  const axles = [-0.93, 1.03];
  if (outrider) {
    wheels(model, 1.65, axles);
  } else {
    for (const z of axles) {
      model.beam([-0.24, 0.49, z], [0.24, 0.49, z], 0.49, 'chassis', 10);
      model.beam([-0.27, 0.49, z], [0.27, 0.49, z], 0.28, 'trim');
    }
  }
  model.hull(outrider ? 1.59 : 0.81, 0.58, 2.22, 0, 0.76, 0, 'armor');
  model.hull(outrider ? 0.99 : 0.64, 0.43, 0.76, 0, 1.04, 0.75, 'team');
  model.cylinder(0.24, 0.16, 0.46, 0, 1.69, -0.05, 'cloth', 6);
  model.fin(0.15, 0.3, 0.55, 0, 1.91, -0.05, 'trim');
  model.box(0.38, 0.13, 0.22, 0, 1.71, 0.12, 'chassis');
  model.box(0.32, 0.055, 0.06, 0, 1.71, 0.24, 'power');
  model.hull(0.56, 0.5, 0.64, 0, 1.29, -0.18, 'armor');
  model.beam([-0.45, 1.06, 0.52], [0.45, 1.06, 0.52], 0.077, 'metal');
  const start = model.vertexCount;
  if (outrider) {
    cannon(model, -0.6, 1.14, 0.13, 1.65, 0.106);
    cannon(model, 0.6, 1.14, 0.13, 1.65, 0.106);
  } else {
    model.box(0.26, 0.14, 0.17, 0, 1.03, 1.17, 'light');
  }
  model.mount(start, [0, 1.14, 0.52], outrider ? [0.6, 1.14, 1.65] : [0, 1.03, 1.26], 0, 'fixed');
}

function walker(model: UnitModelBuilder, variant: 'scout' | 'assault' | 'fusion'): void {
  const scout = variant === 'scout';
  const legX = scout ? 0.68 : 0.85;
  const hipY = scout ? 1.7 : 1.98;
  for (const side of [-1, 1]) {
    const x = side * legX;
    const forward = side * 0.16;
    model.hull(0.58, 0.31, 0.9, x, 0.155, 0.13 + forward, 'chassis');
    const footEnd = model.vertexCount;
    model.beam([x, 0.25, forward], [x, 0.91, -0.28 + forward], 0.19, 'metal');
    model.sphere(0.25, 0.24, 0.25, x, 0.94, -0.26 + forward, 'chassis');
    model.hull(0.48, 0.42, 0.37, x, 1.02, -0.01 + forward, 'team');
    const shinEnd = model.vertexCount;
    model.beam([x, 0.94, -0.26 + forward], [x * 0.89, hipY, 0.15], 0.29, 'armor', 6);
    model.finishLeg(footEnd, shinEnd, [0.25, forward], [0.94, -0.26 + forward], [hipY, 0.15]);
  }
  const start = model.vertexCount;
  model.hull(legX * 2.15, 0.5, scout ? 1.1 : 1.41, 0, hipY - 0.12, 0.04, 'trim');
  model.hull(scout ? 1.75 : 2.05, scout ? 0.68 : 0.97, scout ? 1.49 : 1.59, 0, hipY + 0.32, 0.13, 'armor');
  model.hull(scout ? 1.05 : 0.78, 0.3, 0.36, 0, hipY + 0.42, 0.86, 'glass');
  model.box(scout ? 0.9 : 0.59, 0.063, 0.06, 0, hipY + 0.44, 1.03, 'power');
  model.box(0.9, 0.12, 0.45, 0, hipY + (scout ? 0.68 : 0.84), 0.08, 'team');
  if (scout) {
    for (const x of [-0.3, -0.15, 0, 0.15, 0.3]) model.box(0.085, 0.31, 0.15, x, hipY + 0.06, 0.88, 'chassis');
    model.beam([0, hipY + 0.55, -0.4], [0, hipY + 1.06, -0.4], 0.08, 'trim');
    model.box(0.62, 0.17, 0.3, 0, hipY + 1.06, -0.4, 'glass');
    cannon(model, -0.71, hipY + 0.21, 0.46, 1.45, 0.125);
    model.mount(start, [0, hipY, 0.04], [-0.71, hipY + 0.21, 1.45]);
    model.formation([0.69, 0.85, 0.75], [-1.36, -0.92], [1.36, -0.92], [0, 1.19]);
  } else {
    model.tabard(0.65, 1.15, 0, hipY - 0.61, 0.74);
    for (const x of [-0.76, 0.76]) model.fin(0.53, 0.9, 1.16, x, hipY + 0.74, -0.18, 'edge');
    model.hull(0.68, 0.57, 0.82, 1.18, hipY + 0.11, 0.12, 'trim');
    model.hull(0.61, 0.51, 0.58, 1.19, hipY - 0.14, 0.72, 'armor');
    if (variant === 'fusion') {
      energyCannon(model, -1.08, hipY + 0.13, 0.29, 1.74, 0.57);
    } else {
      for (const x of [-1.27, -1.02, -0.77]) {
        cannon(model, x, hipY + 0.18, 0.39, 1.67, 0.107);
      }
    }
    model.mount(start, [0, hipY, 0.04], [-1.02, hipY + 0.18, variant === 'fusion' ? 1.81 : 1.67]);
  }
}

function exoSuit(model: UnitModelBuilder, shock: boolean): void {
  for (const side of [-1, 1]) {
    const x = side * 0.51;
    const step = side * 0.24;
    model.hull(0.56, 0.34, 0.85, x, 0.17, step + 0.13, 'chassis');
    const footEnd = model.vertexCount;
    model.cylinder(0.29, 0.39, 0.95, x, 0.72, step, 'armor', 6);
    model.hull(0.51, 0.49, 0.47, x, 1.04, step + 0.15, 'trim');
    const shinEnd = model.vertexCount;
    model.beam([x, 1.04, step], [side * 0.28, 1.79, -0.08], 0.26, 'chassis', 6);
    model.finishLeg(footEnd, shinEnd, [0.26, step], [1.04, step], [1.79, -0.08]);
  }
  for (const side of [-1, 1]) {
    const arm = side * 0.94;
    model.beam([arm, 2.35, 0], [arm, 1.71, 0.48], 0.31, 'armor', 6);
    model.hull(0.86, 0.68, 1.13, arm, 2.34, -0.07, 'trim');
    model.box(0.51, 0.1, 0.47, arm, 2.68, 0.1, 'team');
    model.fin(0.52, 0.94, 1.07, arm, 2.59, -0.38, 'edge');
  }
  model.hull(1.46, 1.09, 1.2, 0, 2.04, -0.04, 'armor');
  model.tabard(0.57, 1.21, 0, 1.13, 0.58);
  model.cylinder(0.41, 0.25, 0.66, 0, 2.72, 0.25, 'cloth', 6);
  model.box(0.67, 0.23, 0.28, 0, 2.8, 0.49, 'chassis');
  model.box(0.5, 0.1, 0.05, 0, 2.8, 0.64, 'power');
  if (shock) {
    model.beam([-0.94, 1.43, 0.61], [-0.94, 3.24, 1.01], 0.13, 'metal');
    model.hull(0.97, 0.58, 0.59, -0.94, 3.12, 1.01, 'trim');
    model.box(0.64, 0.21, 0.31, -0.94, 3.39, 1.01, 'power');
  } else {
    const start = model.vertexCount;
    for (const x of [-0.94, 0.94]) cannon(model, x, 1.82, 0.38, 1.74, 0.16);
    model.mount(start, [0, 1.82, 0.38], [0.94, 1.82, 1.74], 0, 'fixed');
  }
}

function antiAir(model: UnitModelBuilder, missile: boolean): void {
  if (missile) {
    model.hull(2.69, 0.68, 3.34, 0, 0.64, 0, 'armor');
    for (const side of [-1, 1]) {
      radialPod(model, side * 1.15, 0.26, 0.94, 0.57);
      radialPod(model, side * 1.15, 0.26, -0.97, 0.57);
    }
  } else {
    wheels(model, 2.74, [-1.36, -0.28, 1.29]);
    model.hull(2.44, 0.72, 3.91, 0, 0.86, 0, 'armor');
    model.hull(1.7, 0.55, 0.81, 0, 1.27, 1.27, 'glass');
  }
  const start = model.vertexCount;
  model.hull(1.65, 0.44, 1.58, 0, 1.35, -0.18, 'trim');
  model.box(0.9, 0.13, 0.33, 0, 1.61, -0.12, 'team');
  model.beam([0, 1.51, -1.02], [0, 2.32, -1.02], 0.091, 'metal');
  model.beam([0, 2.28, -1.25], [0, 2.47, -0.97], 0.22, 'metal', 10, 0.55);
  model.beam([0, 2.47, -0.97], [0, 2.52, -0.9], 0.45, 'glass', 10);
  model.beam([0, 2.49, -0.92], [0, 2.68, -0.64], 0.085, 'power', 6);

  for (const x of [-0.61, 0.61]) {
    if (missile) {
      model.beam([x, 1.45, -0.48], [x, 2.16, 1.27], 0.3, 'armor', 8);
      model.beam([x, 2.03, 0.89], [x, 2.23, 1.42], 0.24, 'chassis', 8);
      model.box(0.3, 0.16, 0.54, x, 2.06, 0.6, 'cargo');
    } else {
      cannon(model, x, 1.49, 0.26, 2.51, 0.16, 0.72);
    }
  }
  model.mount(start, [0, 1.49, -0.18], [0.61, 2.22, missile ? 1.42 : 2.51]);
  if (!missile) {
    secondary(model, -0.78, 1.55, 1.18);
    model.pair([0.58, 0.74, 0.67], 1.07, 0.54);
  }
}

function trackedArtillery(model: UnitModelBuilder, variant: 'howitzer' | 'rocket' | 'missile'): void {
  trackedHull(model, 3.05, 4.18);
  model.hull(2.46, 0.44, 1.49, 0, 1.28, 1.17, 'armor');
  model.hull(1.69, 0.23, 0.34, 0, 1.53, 1.45, 'glass');
  model.hull(1.75, 0.29, 1.64, 0, 1.49, -0.48, 'chassis');
  model.hull(2.55, 0.47, 0.49, 0, 0.36, -2.02, 'trim');
  const start = model.vertexCount;

  switch (variant) {
    case 'howitzer':
      model.hull(1.61, 0.71, 1.82, 0, 1.76, -0.52, 'armor');
      model.box(0.71, 0.12, 0.48, -0.23, 2.11, -0.83, 'team');
      cannon(model, 0, 1.92, -0.26, 2.66, 0.28, 1.29);
      break;
    case 'rocket':
      model.hull(2.12, 0.46, 1.91, 0, 1.83, -0.59, 'trim');
      for (const x of [-0.57, 0.57]) {
        for (const offset of [-0.22, 0.22]) {
          model.beam([x + offset, 1.91, -1.25], [x + offset, 2.7, 1.21], 0.19, 'armor', 8);
          model.beam([x + offset, 2.63, 0.99], [x + offset, 2.74, 1.33], 0.17, 'chassis', 8);
        }
      }
      model.hull(1.88, 0.24, 0.54, 0, 2.38, -0.33, 'team');
      break;
    case 'missile':
      model.hull(1.31, 0.44, 1.82, 0, 1.74, -0.67, 'trim');
      model.beam([0, 1.82, -1.55], [0, 2.73, 0.48], 0.44, 'cargo');
      model.beam([0, 2.73, 0.48], [0, 3.24, 1.62], 0.44, 'armor', 8, 0.04);
      model.box(1.21, 0.18, 0.48, 0, 2.13, -1.3, 'team');
      break;
  }
  model.mount(start, [0, 1.8, -0.52], variant === 'howitzer' ? [0, 3.21, 2.66] :
    variant === 'rocket' ? [0.35, 2.74, 1.33] : [0, 3.24, 1.62]);
  if (variant !== 'missile') secondary(model, 0.98, 1.63, 1.25);
}

function fieldArtillery(model: UnitModelBuilder, variant: 'field' | 'laser' | 'ion'): void {
  const wheeled = variant === 'field';
  if (wheeled) {
    wheels(model, 1.92, [0]);
  } else {
    for (const x of [-1.11, 1.11]) {
      model.hull(0.55, 0.22, 0.97, x, 0.11, 0.08, 'chassis');
      model.beam([x, 0.23, 0.08], [x * 0.34, 0.92, -0.1], 0.13, 'trim');
    }
  }
  for (const x of [-0.77, 0.77]) {
    model.beam([x * 0.48, 0.62, -0.1], [x, 0.13, -1.72], 0.14, 'metal');
    model.hull(0.51, 0.18, 0.46, x, 0.09, -1.7, 'trim');
  }
  const start = model.vertexCount;
  model.hull(1.62, 0.43, 1.05, 0, 0.74, -0.1, 'armor');
  model.hull(1.7, 0.52, 0.39, 0, 1.11, 0.44, 'trim');
  model.box(0.74, 0.15, 0.24, 0, 1.42, 0.42, 'team');
  if (wheeled) {
    cannon(model, 0, 1.08, -0.13, 1.94, 0.18, 0.52);
  } else if (variant === 'laser') {
    energyCannon(model, -0.38, 1.15, -0.19, 1.91, 0.41);
    energyCannon(model, 0.38, 1.15, -0.19, 1.91, 0.41);
  } else {
    model.hull(1.35, 0.68, 1.22, 0, 1.51, -0.35, 'armor');
    energyCannon(model, 0, 1.63, -0.02, 1.92, 0.72);
    model.cylinder(0.27, 0.33, 0.5, -0.7, 1.27, -0.4, 'power');
    model.cylinder(0.27, 0.33, 0.5, 0.7, 1.27, -0.4, 'power');
  }
  model.mount(start, [0, 1, -0.1], wheeled ? [0, 1.6, 1.94] :
    variant === 'laser' ? [0.38, 1.15, 1.96] : [0, 1.63, 2]);
}

function orbitalBeacon(model: UnitModelBuilder): void {
  model.cylinder(0.9, 1.27, 0.34, 0, 0.17, 0, 'chassis', 6);
  model.cylinder(0.49, 0.7, 0.34, 0, 0.485, 0, 'team', 6);
  model.cylinder(0.18, 0.39, 0.91, 0, 1.01, 0, 'power', 6);
  model.cylinder(0.32, 0.14, 0.34, 0, 1.57, 0, 'light', 6);
  for (const x of [-0.68, 0.68]) {
    model.beam([x, 0.34, 0], [x * 0.69, 1.1, 0], 0.09, 'trim', 6);
  }
}

export const GROUND_UNIT_MODELS = {
  tank: (model) => bastion(model, 'standard'),
  'tank-hunter': (model) => bastion(model, 'hunter'),
  'tank-rotary': (model) => bastion(model, 'rotary'),
  'tank-siege': (model) => bastion(model, 'siege'),
  'tank-command': (model) => bastion(model, 'command'),
  'tank-heavy': (model) => heavyTank(model, false),
  'tank-twin': (model) => heavyTank(model, true),
  'tank-kinetic': (model) => hunterTank(model, 'kinetic'),
  'tank-laser': (model) => hunterTank(model, 'laser'),
  'tank-missile': (model) => hunterTank(model, 'missile'),
  'apc-tracked': (model) => sdfCarrier(model, 'tracked', 'light'),
  'apc-tracked-cannon': (model) => sdfCarrier(model, 'tracked', 'cannon'),
  'apc-tracked-missile': (model) => sdfCarrier(model, 'tracked', 'missile'),
  'apc-wheeled': (model) => sdfCarrier(model, 'wheeled', 'light'),
  'apc-wheeled-cannon': (model) => sdfCarrier(model, 'wheeled', 'cannon'),
  'apc-wheeled-missile': (model) => sdfCarrier(model, 'wheeled', 'missile'),
  'apc-vanguard': (model) => vanguardCarrier(model, 'vanguard', 'light'),
  'apc-vanguard-cannon': (model) => vanguardCarrier(model, 'vanguard', 'cannon'),
  'apc-vanguard-missile': (model) => vanguardCarrier(model, 'vanguard', 'missile'),
  ifv: (model) => vanguardCarrier(model, 'heavy', 'light'),
  'ifv-cannon': (model) => vanguardCarrier(model, 'heavy', 'cannon'),
  'ifv-missile': (model) => vanguardCarrier(model, 'heavy', 'missile'),
  'storm-transport': (model) => vanguardCarrier(model, 'storm', 'light'),
  'armored-transport': (model) => sdfCarrier(model, 'armored', 'unarmed'),
  'cargo-truck': cargoTruck,
  'recon-carrier': scoutCarrier,
  'skimmer-scout': (model) => transportSkimmer(model, false),
  'skimmer-command': (model) => skimmer(model, 'command'),
  'skimmer-cargo': (model) => transportSkimmer(model, true),
  'skimmer-auto': (model) => skimmer(model, 'auto'),
  'skimmer-fusion': (model) => skimmer(model, 'fusion'),
  'skimmer-missile': (model) => skimmer(model, 'missile'),
  'walker-scout': (model) => walker(model, 'scout'),
  'walker-assault': (model) => walker(model, 'assault'),
  'walker-fusion': (model) => walker(model, 'fusion'),
  'exo-kinetic': (model) => exoSuit(model, false),
  'exo-shock': (model) => exoSuit(model, true),
  'recon-bike': (model) => reconBike(model, false),
  'recon-outrider': (model) => reconBike(model, true),
  'aa-gun': (model) => antiAir(model, false),
  'aa-missile': (model) => antiAir(model, true),
  'artillery-howitzer': (model) => trackedArtillery(model, 'howitzer'),
  'artillery-rocket': (model) => trackedArtillery(model, 'rocket'),
  'artillery-field': (model) => fieldArtillery(model, 'field'),
  'artillery-laser': (model) => fieldArtillery(model, 'laser'),
  'artillery-missile': (model) => trackedArtillery(model, 'missile'),
  'artillery-ion': (model) => fieldArtillery(model, 'ion'),
  'artillery-orbital': orbitalBeacon,
} satisfies Record<string, (model: UnitModelBuilder) => void>;
