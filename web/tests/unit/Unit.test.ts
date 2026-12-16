import { beforeEach, describe, it, expect, vi } from 'vitest';
import * as THREE from 'three';
import { gameRNG } from '@shared/utils/DeterministicRNG';
import { getVisionRadiusForOptics } from '@shared/data/types';
import { Unit } from '../../src/game/units/Unit';
import { getWeaponById } from '../../src/data/factions';
import { SelectionManager } from '../../src/game/managers/SelectionManager';
import { CommandType } from '@shared/multiplayer/CommandProtocol';
import type { Game } from '../../src/core/Game';
import { LAYERS } from '../../src/game/utils/LayerConstants';
import { tacticalInks } from '../../src/game/rendering/tacticalPalette';

function createUnit(overrides: Partial<ConstructorParameters<typeof Unit>[0]> = {}) {
  return new Unit({
    id: 'unit-1', name: 'Test Unit', team: 'player', unitType: 'tank',
    position: new THREE.Vector3(10, 0, 20), ...overrides,
  }, { cameraController: { isTacticalView: true } } as Game);
}

function bodyMesh(unit: Unit) {
  return unit.mesh.children.find(child => child.layers.isEnabled(LAYERS.RAYCAST_ONLY)) as
    THREE.Mesh<THREE.BufferGeometry, THREE.MeshBasicMaterial>;
}

describe('Unit rendering', () => {
  it('distinguishes vehicle sight from the sight gained on dismount on this map', () => {
    document.body.innerHTML = '<div id="selection-panel"><div id="selection-header"></div><div id="selection-stats"></div></div>';
    const manager = new SelectionManager({
      currentMap:{size:'xl'}, audioManager:{playSound:vi.fn()},
    } as unknown as Game);
    manager.initialize();
    manager.setSelection([createUnit({unitType:'sdf_trooper', transportId:'sdf_transport_truck'})]);
    const info = document.getElementById('selection-stats')!;
    expect(info.textContent).toContain('up to ' + getVisionRadiusForOptics('Poor', 'xl') + ' m');
    expect(info.textContent).toContain('On foot');
    expect(info.textContent).toContain('up to ' + getVisionRadiusForOptics('Normal', 'xl') + ' m');
    expect(info.querySelector('[title*="Stealth and cover"]')?.getAttribute('title')).toContain('Allies');
    document.body.replaceChildren();
  });

  it('sells only empty unarmed vehicles, shows the deferred refund and allows cancellation', () => {
    document.body.innerHTML = '<div id="selection-panel"><div id="selection-header"></div><div id="selection-stats"></div></div>';
    const sendCommandToAuthServer = vi.fn();
    const manager = new SelectionManager({
      phase:'battle', audioManager:{playSound:vi.fn()}, getLocalPlayerId: () => 'local',
      multiplayerBattleSync: {getServerTick: () => 1, sendCommandToAuthServer},
    } as unknown as Game);
    manager.initialize();
    const truck = createUnit({ id: 'truck', unitType: 'sdf_transport_truck' });
    const full = createUnit({ id:'full', unitType:'sdf_trooper', transportId:'sdf_transport_truck' });
    const armed = createUnit({ id:'armed', unitType:'sdf_centurion_apc' });
    manager.setSelection([full, armed]);
    expect(document.getElementById('sell-transport')).toBeNull();
    expect(document.getElementById('unload-transport')!.title).toContain('scouts in cover');
    expect(document.getElementById('selection-stats')!.textContent).toContain('Trooper');
    manager.setSelection([full, armed, truck]);
    const sell = document.getElementById('sell-transport')!;
    expect(sell.textContent).toContain('20 cr');
    sell.click();
    expect(sendCommandToAuthServer).toHaveBeenCalledWith(expect.objectContaining({ type:CommandType.SellTransport, unitIds:['truck'] }));
    truck.returning = true;
    manager.updateUI();
    expect(document.getElementById('selection-stats')!.textContent).toContain('Returning');
    document.getElementById('cancel-return')!.click();
    expect(sendCommandToAuthServer).toHaveBeenLastCalledWith(expect.objectContaining({type:CommandType.Stop,unitIds:['truck']}));
    document.body.replaceChildren();
  });

  beforeEach(() => {
    const random = vi.spyOn(gameRNG, 'next').mockReturnValue(0.25);
    return () => random.mockRestore();
  });

  it('starts healthy at the supplied world position', () => {
    const unit = createUnit();
    expect(unit).toMatchObject({
      id: 'unit-1', name: 'Test Unit', unitType: 'tank', team: 'player', ownerId: 'player',
      health: 100, maxHealth: 100, morale: 100, position: new THREE.Vector3(10, 0, 20),
    });
    expect(unit.mesh).toBeInstanceOf(THREE.Group);
    expect(unit.mesh.position).toEqual(unit.position);
    expect(unit.mesh.userData.unitId).toBe(unit.id);
  });

  it('toggles a pulsing ring outside the heavy vehicle footprint', () => {
    const unit = createUnit({ unitType: 'sdf_behemoth' });
    const ring = unit.mesh.children.find(child =>
      child instanceof THREE.Mesh && child.geometry instanceof THREE.RingGeometry
    ) as THREE.Mesh<THREE.RingGeometry, THREE.MeshStandardMaterial>;

    expect(unit.isSelected).toBe(false);
    unit.setSelected(true);
    expect(unit.isSelected).toBe(true);
    unit.update(0);
    expect(ring.material.emissiveIntensity).toBeCloseTo(1);
    expect(ring.material.emissive).toEqual(bodyMesh(unit).material.color);
    const bodyBounds = new THREE.Box3().setFromObject(bodyMesh(unit));
    const ringBounds = new THREE.Box3().setFromObject(ring);
    for (const axis of ['x', 'z'] as const) {
      expect(ringBounds.min[axis]).toBeLessThan(bodyBounds.min[axis]);
      expect(ringBounds.max[axis]).toBeGreaterThan(bodyBounds.max[axis]);
    }
    unit.setSelected(false);
    expect(unit.isSelected).toBe(false);
  });

  it.each([
    ['player', 'player', 'player'],
    ['player', 'ally1', 'ally'],
    ['enemy', 'enemy1', 'enemy'],
  ] as const)('uses the tactical colour for %s owner %s', (team, ownerId, ink) => {
    expect(bodyMesh(createUnit({ team, ownerId })).material.color).toEqual(new THREE.Color(tacticalInks[ink]));
  });
});

it.each(['sdf_tremor_cannon', 'sdf_mortar_team'])('shows only the selected %s primary range at tactical zoom', unitType => {
  let visible = true;
  const game = {
    cameraController: { isTacticalView: true }, fogOfWarManager: { isUnitVisible: () => visible },
  } as unknown as Game;
  const unit = new Unit({ id: 'u', name: unitType, team: 'player', unitType, position: new THREE.Vector3() }, game);
  const visibleRings = () => unit.mesh.children.filter(child => child instanceof THREE.Line && child.visible);
  unit.setSelected(true);
  unit.update(0);
  expect(visibleRings()).toHaveLength(1);
  const ring = visibleRings()[0] as THREE.Line;
  expect(-ring.geometry.getAttribute('position').getZ(0)).toBe(getWeaponById(unit.getWeapons()[0]!.weaponId)!.range);
  visible = false;
  unit.update(0);
  expect(visibleRings()).toHaveLength(0);
  visible = true;
  unit.setSelected(false);
  unit.update(0);
  expect(visibleRings()).toHaveLength(0);
  unit.dispose();
});

it('creates APC range and passenger overlays only on demand and hides both in tactical view', () => {
  const cameraController = { isTacticalView: false };
  const game = {
    camera: new THREE.PerspectiveCamera(), cameraController, fogOfWarManager: { isUnitVisible: () => true },
  } as unknown as Game;
  const unit = new Unit({
    id: 'u', name: 'APC', team: 'player', unitType: 'sdf_centurion_apc', position: new THREE.Vector3(),
  }, game);
  const base = unit.mesh.children.length;
  unit.update(0);
  expect(unit.mesh.children).toHaveLength(base);
  unit.setSelected(true);
  unit.passengerCount = 1;
  unit.update(0);
  const overlays = unit.mesh.children.slice(base);
  expect(overlays.some(child => child instanceof THREE.Line)).toBe(true);
  expect(overlays.some(child => child instanceof THREE.Mesh && child.material.map)).toBe(true);
  cameraController.isTacticalView = true;
  unit.update(0);
  expect(overlays.every(child => !child.visible)).toBe(true);
  unit.dispose();
});
