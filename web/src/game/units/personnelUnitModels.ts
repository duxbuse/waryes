import type { UnitModelBuilder } from './UnitModelBuilder';

type Kit = 'rifle' | 'militia' | 'shock' | 'engineer' | 'command' | 'sniper' | 'scout' |
  'vanguard' | 'fusion' | 'ion' | 'jetpack' | 'crew';

// Regulars travel in loose files. Keep the limbs lean and the load on the back.
function regular(model: UnitModelBuilder, x: number, z: number, kit: Kit, h: number, stride: number): number {
  const shock = kit === 'shock';
  const coat = kit === 'militia' ? 'cargo' : 'cloth';
  for (const side of [-1, 1]) {
    const foot = x + side * 0.15;
    const step = z + side * stride;
    model.box(0.16, 0.14, 0.31, foot, 0.07, step + 0.04, 'chassis');
    const footEnd = model.vertexCount;
    const knee = z + 0.08 + side * stride * 0.5;
    const joint = [x + side * 0.13, 0.45 * h, knee] as const;
    model.beam([foot, 0.12, step], joint, 0.093, 'trim', 4, 0.11);
    model.box(0.16, 0.16, 0.18, ...joint, 'trim');
    const shinEnd = model.vertexCount;
    model.beam(joint, [x + side * 0.11, 0.81 * h, z], 0.11, 'trim', 4, 0.125);
    model.finishLeg(footEnd, shinEnd, [0.12, step], [joint[1], knee], [0.81 * h, z]);
  }
  const split = model.vertexCount;
  for (const side of [-1, 1]) {
    if (shock) model.box(0.2, 0.24, 0.38, x + side * 0.25, 1.29 * h, z, 'armor');
  }
  model.cylinder(0.21, 0.29, 0.41 * h, x, 0.76 * h, z, coat, 6);
  model.box(0.43, 0.49 * h, 0.36, x, 1.13 * h, z, shock ? 'armor' : coat);
  model.box(0.47, 0.1, 0.4, x, 0.91 * h, z, 'chassis');
  model.box(0.4, 0.48 * h, 0.25, x, 1.15 * h, z - 0.28, kit === 'engineer' ? 'cargo' : 'trim');
  model.box(0.53, 0.18, 0.29, x, 1.4 * h, z - 0.3, 'team');
  // Cloth respirator, steel brim, low crown. Officers carry their standard above the file.
  model.cylinder(0.16, 0.125, 0.29 * h, x, 1.47 * h, z + 0.07, 'chassis', 6);
  model.cylinder(0.1, 0.21, 0.15 * h, x, 1.66 * h, z + 0.05, kit === 'militia' ? 'cargo' : 'armor');
  model.cylinder(0.25, 0.27, 0.043, x, 1.59 * h, z + 0.05, 'trim');
  model.box(0.23, 0.055, 0.065, x, 1.506 * h, z + 0.229, shock ? 'light' : 'metal');
  model.box(0.117, 0.098, 0.11, x, 1.423 * h, z + 0.224, 'trim');
  if (kit === 'command') {
    model.beam([x - 0.16, 1.16, z - 0.34], [x - 0.21, 2.32, z - 0.38], 0.037, 'metal', 5);
    model.box(0.55, 0.34, 0.045, x - 0.47, 2.09, z - 0.38, 'team');
  }
  return split;
}

// One continuous armoured silhouette from the greaves up to the vaulted shoulder plates.
function vanguard(model: UnitModelBuilder, x: number, z: number, kit: Kit, h: number, stride: number): number {
  const scout = kit === 'scout' || kit === 'sniper';
  const jump = kit === 'jetpack';
  const spread = scout ? 0.44 : 0.62;
  for (const side of [-1, 1]) {
    const foot = x + side * 0.37;
    const step = z + side * stride;
    model.box(0.385, 0.21, 0.55, foot, 0.105, step + 0.1, 'chassis');
    const footEnd = model.vertexCount;
    model.cylinder(0.19, 0.245, 0.61 * h, foot, 0.45 * h, step, 'armor', 6);
    model.box(0.32, 0.26 * h, 0.18, foot, 0.69 * h, step + 0.14, 'trim');
    const shinEnd = model.vertexCount;
    model.beam([foot, 0.66 * h, step], [x + side * 0.2, 1.18 * h, z], 0.184, 'chassis', 6);
    model.finishLeg(footEnd, shinEnd, [0.16, step], [0.66 * h, step], [1.18 * h, z]);
  }
  const split = model.vertexCount;
  for (const side of [-1, 1]) {
    const shoulder = x + side * spread;
    model.cylinder(scout ? 0.14 : 0.255, scout ? 0.225 : 0.39, 0.38 * h, shoulder, 1.79 * h, z, 'trim', 6);
    model.cylinder(scout ? 0.22 : 0.39, scout ? 0.23 : 0.41, 0.065, shoulder, 1.61 * h, z, 'edge', 6);
    model.hull(scout ? 0.29 : 0.45, 0.08, 0.35, shoulder, 1.99 * h, z, 'team');
    if (!scout) {
      const spine = x + side * 0.33;
      model.box(0.26, 0.76 * h, 0.35, spine, 1.73 * h, z - 0.34, 'chassis');
      model.fin(0.38, (jump ? 0.87 : 0.51) * h, jump ? 1.1 : 0.62, spine, 2.05 * h, z - 0.35, 'edge');
      if (jump) {
        model.cylinder(0.28, 0.22, 0.96 * h, spine, 1.61 * h, z - 0.61, 'armor');
        model.cylinder(0.19, 0.14, 0.22 * h, spine, 1.08 * h, z - 0.61, 'power', 6);
      }
    }
  }
  model.cylinder(0.61, 0.35, 0.86 * h, x, 1.44 * h, z, 'armor', 6);
  model.tabard(0.49, 0.94 * h, x, 0.87 * h, z + 0.36);
  model.box(0.37, 0.14 * h, 0.11, x, 1.21 * h, z + 0.42, 'edge');
  model.hull(0.28, 0.34 * h, 0.16, x, 1.64 * h, z + 0.51, 'team');
  model.cylinder(0.41, 0.32, 0.19 * h, x, 1.88 * h, z, 'edge', 6);
  model.cylinder(0.24, 0.155, 0.45 * h, x, 2.09 * h, z + 0.135, 'cloth', 6);
  model.box(0.39, 0.14 * h, 0.24, x, 2.12 * h, z + 0.26, 'chassis');
  model.box(0.32, 0.06 * h, 0.055, x, 2.13 * h, z + 0.38, 'power');
  model.fin(0.15, 0.245 * h, 0.5, x, 2.3 * h, z + 0.12, 'trim');
  return split;
}

function soldier(model: UnitModelBuilder, x: number, z: number, kit: Kit, stride = 0.14): void {
  const elite = model.faction === 'vanguard';
  const h = kit === 'sniper' || kit === 'crew' ? 0.82 : 1;
  const split = (elite ? vanguard : regular)(model, x, z, kit, h, stride);
  const weaponX = x + (elite ? 0.34 : 0.15);
  const weaponY = (elite ? 1.38 : 1.07) * h;
  const reach = (kit === 'sniper' ? 1.14 : kit === 'scout' ? 0.73 : 0.87) + (elite ? 0.23 : 0);
  const arms = model.vertexCount;
  for (const side of [-1, 1]) {
    const shoulder = x + side * (elite ? 0.52 : 0.22);
    const hand = weaponX + side * (elite ? 0.1 : 0.06);
    model.beam([shoulder, (elite ? 1.65 : 1.25) * h, z + 0.04],
      [hand, weaponY - 0.06, z + (side < 0 ? 0.55 : 0.26)], elite ? 0.17 : 0.095, elite ? 'armor' : 'cloth', 5);
  }
  model.box(elite ? 0.26 : 0.135, elite ? 0.29 : 0.14, elite ? 0.8 : 0.53, weaponX, weaponY, z + (elite ? 0.55 : 0.38), 'chassis');
  model.beam([weaponX, weaponY, z + 0.6], [weaponX, weaponY, z + reach], elite ? 0.081 : 0.044, 'metal', 5);
  if (kit === 'fusion' || kit === 'ion' || kit === 'engineer') {
    model.box(kit === 'fusion' ? 0.34 : 0.2, 0.21, 0.41, weaponX, weaponY, z + reach - 0.21, kit === 'engineer' ? 'cargo' : 'power');
  }
  model.mount(arms, [x, weaponY, z], [weaponX, weaponY, z + reach], kit === 'crew' ? 1 : 0, 'hand');
  model.finishMember(x, z, { split, height: (elite ? 1.12 : 0.76) * h });
}

function squad(model: UnitModelBuilder, kit: Kit): void {
  if (model.faction === 'vanguard') {
    const spacing = kit === 'scout' ? 0.94 : 1.16;
    soldier(model, -spacing, 0.44, kit, 0.23);
    if (model.survivors > 1) soldier(model, spacing, -0.44, kit, -0.21);
    return;
  }
  // Stagger the files so the rear rank stays visible over the lead soldiers.
  const rank = kit === 'command' ? 'rifle' : kit;
  soldier(model, 0, 1.38, kit);
  if (model.survivors > 1) soldier(model, 0.23, -1.19, rank, -0.15);
  // Remove the outer ranks first, alternating sides. The standard stays with the leader.
  for (let index = 3; index <= Math.min(8, model.survivors); index++) {
    const side = index % 2 ? -1 : 1;
    if (index <= 4) soldier(model, 0.99 * side, 0.05 - side * 0.13, rank, -side * 0.17);
    else if (index <= 6) soldier(model, 1.98 * side, 0.93 + side * 0.14, rank, side * 0.15);
    else soldier(model, 1.68 * side, -1.34 + side * 0.15, rank, side * 0.11);
  }
}

type CrewWeapon = 'cannon' | 'laser' | 'missile' | 'rocket' | 'mortar' | 'plasma';

function weaponTeam(model: UnitModelBuilder, weapon: CrewWeapon): void {
  const armored = model.faction === 'vanguard';
  if (armored) soldier(model, 0, -1.12, 'crew', 0.19);
  else {
    soldier(model, -0.79, -0.48, 'crew');
    if (model.survivors > 1) soldier(model, 0.79, -0.77, 'crew', -0.13);
  }
  const mountY = 0.62;
  for (const [x, z] of [[-0.57, -0.38], [0.57, -0.38], [0, 0.64]] as const) {
    model.beam([0, mountY, 0], [x, 0.07, z], 0.066, 'metal', 5);
  }
  model.hull(0.8, 0.34, 0.73, 0, mountY, -0.02, armored ? 'trim' : 'chassis');
  model.box(0.54, 0.05, 0.19, 0, 0.81, -0.15, 'team');

  const start = model.vertexCount;
  switch (weapon) {
    case 'mortar':
    case 'plasma':
      model.beam([0, 0.24, -0.38], [0, 1.21, 0.63], weapon === 'plasma' ? 0.29 : 0.19, 'chassis', 8);
      model.beam([0, 0.99, 0.4], [0, 1.28, 0.7], 0.24, weapon === 'plasma' ? 'power' : 'metal');
      model.box(0.53, 0.1, 0.44, -0.41, 0.08, 0.48, 'cargo');
      break;
    case 'laser':
      model.hull(0.4, 0.29, 1.41, 0, 0.72, 0.57, 'metal');
      model.box(0.16, 0.1, 0.77, 0, 0.89, 0.69, 'power');
      break;
    case 'missile':
    case 'rocket':
      model.beam([0, 0.72, -0.48], [0, 0.94, 1.08], weapon === 'missile' ? 0.22 : 0.14, 'armor');
      model.beam([0, 0.9, 0.81], [0, 0.96, 1.17], weapon === 'missile' ? 0.24 : 0.17, 'chassis');
      break;
    case 'cannon':
      model.hull(0.5, 0.3, 0.71, 0, 0.7, 0.29, 'armor');
      for (const x of [-0.1, 0.1]) model.beam([x, 0.72, 0.36], [x, 0.72, 1.2], 0.082, 'chassis', 6);
      break;
  }
  const mortar = weapon === 'mortar' || weapon === 'plasma';
  model.mount(start, [0, 0.72, 0], mortar ? [0, 1.28, 0.7] :
    [0, weapon === 'rocket' || weapon === 'missile' ? 0.96 : 0.72, 1.21], 0, 'crew');
}

export const PERSONNEL_UNIT_MODELS = {
  rifleSquad: (model: UnitModelBuilder) => squad(model, 'rifle'),
  militiaSquad: (model: UnitModelBuilder) => squad(model, 'militia'),
  shockSquad: (model: UnitModelBuilder) => squad(model, 'shock'),
  engineerSquad: (model: UnitModelBuilder) => squad(model, 'engineer'),
  commandSquad: (model: UnitModelBuilder) => squad(model, 'command'),
  sniperTeam: (model: UnitModelBuilder) => {
    if (model.faction === 'vanguard') soldier(model, 0, 0, 'sniper', 0.24);
    else {
      soldier(model, -0.49, 0.4, 'sniper');
      if (model.survivors > 1) soldier(model, 0.53, -0.52, 'scout', -0.15);
    }
  },
  scoutSquad: (model: UnitModelBuilder) => squad(model, 'scout'),
  cannonTeam: (model: UnitModelBuilder) => weaponTeam(model, 'cannon'),
  laserTeam: (model: UnitModelBuilder) => weaponTeam(model, 'laser'),
  missileTeam: (model: UnitModelBuilder) => weaponTeam(model, 'missile'),
  rocketTeam: (model: UnitModelBuilder) => weaponTeam(model, 'rocket'),
  mortarTeam: (model: UnitModelBuilder) => weaponTeam(model, 'mortar'),
  plasmaMortarTeam: (model: UnitModelBuilder) => weaponTeam(model, 'plasma'),
  vanguardSquad: (model: UnitModelBuilder) => squad(model, 'vanguard'),
  fusionSquad: (model: UnitModelBuilder) => squad(model, 'fusion'),
  ionSquad: (model: UnitModelBuilder) => squad(model, 'ion'),
  jetpackSquad: (model: UnitModelBuilder) => squad(model, 'jetpack'),
  vanguardCannonTeam: (model: UnitModelBuilder) => weaponTeam(model, 'cannon'),
  vanguardLaserTeam: (model: UnitModelBuilder) => weaponTeam(model, 'laser'),
};
