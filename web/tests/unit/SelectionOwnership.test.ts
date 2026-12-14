import { expect, it, vi } from 'vitest';
import { SelectionManager } from '../../src/game/managers/SelectionManager';
import type { Game } from '../../src/core/Game';

it('shows remaining members, their damage share and active replenishment', () => {
  document.body.innerHTML = '<div id="selection-panel"><div id="selection-header"></div><div id="selection-stats"></div></div>';
  const selection = new SelectionManager({ audioManager: { playSound: vi.fn() } } as unknown as Game);
  selection.initialize();
  const unit = { name: 'Trooper', unitType: 'sdf_trooper', health: 8, maxHealth: 16, morale: 100,
    survivors: 4, modelCount: 8, resupplying: true, setSelected: vi.fn(), getWeapons: () => [{ weaponId: 'sdf_laser_rifle' }] };
  selection.setSelection([unit] as unknown as Parameters<SelectionManager['setSelection']>[0]);
  const stats = document.querySelector('#selection-stats')!;
  expect(stats.textContent).toContain('4/8');
  expect(stats.textContent).toContain('50%');
  expect(stats.textContent).toContain('Resupplying');
  document.body.replaceChildren();
});

it('displays a compact strength meter and separate counts for selected units', () => {
  document.body.innerHTML = '<div id="selection-panel"><div id="selection-header"></div><div id="selection-stats"></div></div>';
  const selection = new SelectionManager({ audioManager: { playSound: vi.fn() } } as unknown as Game);
  selection.initialize();
  const units = [3, 4].map(health => ({
    health, maxHealth: 5, setSelected: vi.fn(), unitType: 'sdf_trooper', data: { name: 'Trooper' },
  }));
  selection.setSelection(units as unknown as Parameters<SelectionManager['setSelection']>[0]);
  expect(document.querySelector('#selection-stats .unit-quantity')?.textContent).toBe('2');
  const strength = document.querySelector<HTMLMeterElement>('#selection-stats meter')!;
  expect(strength.value).toBe(7);
  expect(strength.max).toBe(10);
  document.body.replaceChildren();
});

it('selects only the local player with ctrl+a and double click', () => {
  const units = ['player', 'ally1'].map((ownerId) => ({
    ownerId,
    team: 'player',
    setSelected: vi.fn(),
    unitType: 'sdf_trooper',
  }));
  const selection = new SelectionManager({
    unitManager: { getAllUnits: () => units, getUnitsByType: () => units },
    audioManager: { playSound: vi.fn() },
  } as unknown as Game);
  selection.selectAllPlayerUnits();
  expect(selection.getSelectedUnits()).toEqual([units[0]]);
  selection.selectAllOfType('sdf_trooper');
  expect(selection.getSelectedUnits()).toEqual([units[0]]);
});
