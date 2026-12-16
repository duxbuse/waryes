/**
 * SelectionManager - Manages unit selection state and visualization
 *
 * Responsibilities:
 * - Track selected units
 * - Update selection visuals (rings, UI)
 * - Handle selection operations (add, remove, clear, cycle)
 */

import type { Game } from '../../core/Game';
import type { Unit } from '../units/Unit';
import { getUnitById, getWeaponById } from '../../data/factions';
import { CommandType } from '@shared/multiplayer/CommandProtocol';
import { GamePhase } from '@shared/core/GamePhase';
import { dismountHint, sightHint, sightLine } from '../../data/unitStats';

function passengers(unit: Unit) {
  return unit.passengerTypes?.map(id => getUnitById(id)?.name).join(', ');
}

function statMeter(label: string, value: number, max: number, text: string): string {
  return `<div class="strength">
    <span>${label}</span>
    <meter aria-label="${label}" min="0" max="${max}" value="${value}" low="${max / 3}" optimum="${max}"></meter>
    <strong>${text}</strong>
  </div>`;
}

export class SelectionManager {
  private readonly game: Game;
  private selectedUnits: Unit[] = [];
  private selectedTypes: string[] = [];
  private currentTypeIndex = 0;

  // Control groups (1-9)
  private controlGroups: Map<number, Unit[]> = new Map();

  // UI Elements
  private selectionPanel: HTMLElement | null = null;
  private selectionHeader: HTMLElement | null = null;
  private selectionStats: HTMLElement | null = null;

  constructor(game: Game) {
    this.game = game;
  }

  initialize(): void {
    this.selectionPanel = document.getElementById('selection-panel');
    this.selectionHeader = document.getElementById('selection-header');
    this.selectionStats = document.getElementById('selection-stats');
  }

  /**
   * Set selection to specific units (replaces existing)
   */
  setSelection(units: readonly Unit[]): void {
    // Deselect old units
    for (const unit of this.selectedUnits) {
      unit.setSelected(false);
    }

    // Select new units
    this.selectedUnits = [...units];
    for (const unit of this.selectedUnits) {
      unit.setSelected(true);
    }

    // Play selection sound if units were selected
    if (units.length > 0) {
      this.game.audioManager.playSound('unit_select');
    }

    this.updateSelectedTypes();
    this.updateUI();
  }

  /**
   * Add units to current selection
   */
  addToSelection(units: Unit[]): void {
    for (const unit of units) {
      if (!this.selectedUnits.includes(unit)) {
        this.selectedUnits.push(unit);
        unit.setSelected(true);
      }
    }

    this.updateSelectedTypes();
    this.updateUI();
  }

  /**
   * Toggle unit in selection
   */
  toggleSelection(unit: Unit): void {
    const index = this.selectedUnits.indexOf(unit);
    if (index >= 0) {
      this.selectedUnits.splice(index, 1);
      unit.setSelected(false);
    } else {
      this.selectedUnits.push(unit);
      unit.setSelected(true);
    }

    this.updateSelectedTypes();
    this.updateUI();
  }

  /**
   * Clear all selection
   */
  clearSelection(): void {
    for (const unit of this.selectedUnits) {
      unit.setSelected(false);
    }
    this.selectedUnits = [];
    this.selectedTypes = [];
    this.currentTypeIndex = 0;
    this.updateUI();
  }

  reset(): void {
    this.clearSelection();
    this.controlGroups.clear();
  }

  /**
   * Select all units of a specific type
   */
  selectAllOfType(unitType: string): void {
    const units = this.game.unitManager.getUnitsByType(unitType, 'player');
    this.setSelection(units.filter(unit => unit.ownerId === 'player'));
  }

  /**
   * Select all player units
   */
  selectAllPlayerUnits(): void {
    const units = this.game.unitManager.getAllUnits('player');
    this.setSelection(units.filter(unit => unit.ownerId === 'player'));
  }

  /**
   * Cycle through different unit types in selection (Tab key)
   */
  cycleSelectionType(): void {
    if (this.selectedTypes.length <= 1) return;

    this.currentTypeIndex = (this.currentTypeIndex + 1) % this.selectedTypes.length;
    const targetType = this.selectedTypes[this.currentTypeIndex];

    if (targetType) {
      // Filter selection to only the current type
      const filteredUnits = this.selectedUnits.filter(u => u.unitType === targetType);
      this.setSelection(filteredUnits);
    }
  }

  /**
   * Assign current selection to a control group (Ctrl+1-9)
   */
  assignControlGroup(groupNumber: number): void {
    if (groupNumber < 1 || groupNumber > 9) return;
    if (this.selectedUnits.length === 0) return;

    // Filter out dead units
    const aliveUnits = this.selectedUnits.filter(u => u.health > 0);
    this.controlGroups.set(groupNumber, [...aliveUnits]);
  }

  /**
   * Recall a control group (1-9)
   */
  recallControlGroup(groupNumber: number): void {
    if (groupNumber < 1 || groupNumber > 9) return;

    const group = this.controlGroups.get(groupNumber);
    if (!group || group.length === 0) return;

    const authoritative = this.game.multiplayerBattleSync.isUsingAuthoritativeSync();
    const aliveUnits = group.filter(unit =>
      unit.health > 0 && (!authoritative || this.game.unitManager.getUnitById(unit.id) === unit),
    );
    if (aliveUnits.length === 0) {
      this.controlGroups.delete(groupNumber);
      return;
    }

    // Update group to only include alive units
    this.controlGroups.set(groupNumber, aliveUnits);

    // Select the group
    this.setSelection(aliveUnits);
  }

  /**
   * Get currently selected units
   */
  getSelectedUnits(): Unit[] {
    return [...this.selectedUnits];
  }

  /**
   * Check if a unit is selected
   */
  isSelected(unit: Unit): boolean {
    return this.selectedUnits.includes(unit);
  }

  /**
   * Remove a unit from selection (e.g., when it dies)
   */
  removeFromSelection(unit: Unit): void {
    const index = this.selectedUnits.indexOf(unit);
    if (index >= 0) {
      this.selectedUnits.splice(index, 1);
      unit.setSelected(false);
      this.updateSelectedTypes();
      this.updateUI();
    }
  }

  private updateSelectedTypes(): void {
    const types = new Set<string>();
    for (const unit of this.selectedUnits) {
      types.add(unit.unitType);
    }
    this.selectedTypes = Array.from(types);
    this.currentTypeIndex = 0;
  }

  updateUI(): void {
    if (!this.selectionPanel || !this.selectionHeader || !this.selectionStats) {
      return;
    }

    if (this.selectedUnits.length === 0) {
      this.selectionPanel.classList.remove('visible');
      return;
    }

    this.selectionPanel.classList.add('visible');

    // Update header
    if (this.selectedUnits.length === 1) {
      const unit = this.selectedUnits[0]!;
      this.selectionHeader.textContent = unit.name + (unit.veterancy ? unit.veterancy === 2 ? ' · Elite' : ' · Veteran' : '');
    } else {
      this.selectionHeader.textContent = `${this.selectedUnits.length} units selected`;
    }

    // Update stats
    if (this.selectedUnits.length === 1) {
      const unit = this.selectedUnits[0]!;
      const health = +unit.health.toFixed(1);
      const morale = Math.round(unit.morale);
      const weapons = unit.getWeapons();
      const status = unit.returning ? 'Returning to entry' : unit.isRouting ? 'Regrouping' : unit.resupplying ? 'Resupplying' :
        unit.returnFireOnly ? 'Return fire only' : 'Ready';
      const output = unit.modelCount > 1 && weapons.length
        ? ` · ${+(100 * unit.survivors / unit.modelCount).toFixed(1)}% damage` : '';
      let statsHtml = `
        <div class="order-state">${status}${output}</div>
        ${statMeter('Health', health, unit.maxHealth, `${health}/${unit.maxHealth}`)}
        ${unit.modelCount > 1 ? statMeter('Strength', unit.survivors, unit.modelCount, `${unit.survivors}/${unit.modelCount}`) : ''}
        ${statMeter('Morale', morale, 100, `${morale}%`)}
      `;
      if (unit.health < unit.maxHealth && !unit.resupplying) {
        statsHtml += '<small>Stop inside a friendly supply ring for 4 seconds out of combat to recover.</small>';
      }
      const mapSize = this.game.currentMap?.size;
      if (unit.data) statsHtml += `<small title="${sightHint}">${sightLine(unit.data, mapSize)}</small>`;

      // Add transport/garrison status
      if (unit.isGarrisoned && unit.garrisonedBuilding) {
        const building = unit.garrisonedBuilding;
        statsHtml += `<div class="order-state">Garrisoned in ${building.type}</div>`;
      }

      // Check if unit is a transport with passengers
      if (unit.transportCapacity > 0) {
        const passengerCount = unit.passengerCount;
        statsHtml += `<div class="order-state">${passengers(unit) || 'Passengers'} · ${passengerCount}/${unit.transportCapacity}</div>`;
        for (const id of unit.passengerTypes ?? []) {
          const squad = getUnitById(id);
          if (squad) statsHtml += `<small title="${dismountHint}">On foot · ${sightLine(squad, mapSize)}</small>`;
        }
      }

      // Add weapon stats
      if (weapons.length > 0) {
        statsHtml += '<div class="equipment"><strong>Weapons</strong>';
        for (const slot of weapons) {
          const weapon = getWeaponById(slot.weaponId);
          if (weapon) statsHtml += `<div>${weapon.name}</div><small>Range ${weapon.range} m · Base damage ${weapon.damage}</small>`;
        }
        statsHtml += '</div>';
      }

      this.selectionStats.innerHTML = statsHtml;
    } else {
      // Show breakdown by type
      const typeCounts = new Map<string, number>();
      let totalHealth = 0;
      let totalMaxHealth = 0;

      for (const unit of this.selectedUnits) {
        const riding = passengers(unit);
        const label = (unit.data?.name ?? unit.unitType) + (riding ? ' + ' + riding : '');
        typeCounts.set(label, (typeCounts.get(label) || 0) + 1);
        totalHealth += unit.health;
        totalMaxHealth += unit.maxHealth;
      }

      let statsHtml = '';
      for (const [type, count] of typeCounts) {
        statsHtml += `<div class="roster-row"><span>${type}</span><strong class="unit-quantity">${count}</strong></div>`;
      }
      statsHtml += statMeter('Total HP', totalHealth, totalMaxHealth, `${+totalHealth.toFixed(1)}/${totalMaxHealth}`);

      this.selectionStats.innerHTML = statsHtml;
    }
    this.transportActions(this.selectionStats);
  }

  private transportActions(panel: HTMLElement) {
    const vehicles = this.selectedUnits.filter(u => u.ownerId === 'player' && u.transportCapacity);
    if (!vehicles.length) return;
    if (this.game.phase !== GamePhase.Battle) {
      if (vehicles.some(u => u.passengerCount)) panel.append('E to unload in battle');
      return;
    }
    const button = (units: Unit[], type: CommandType, id: string, label: string, hint: string) => {
      if (!units.length) return;
      const button = document.createElement('button');
      button.id = id;
      button.textContent = label;
      if (type === CommandType.Unload) button.title = dismountHint;
      button.onclick = () => {
        const sync = this.game.multiplayerBattleSync;
        sync.sendCommandToAuthServer({
          type, unitIds: units.map(u => u.id), tick: sync.getServerTick() + 2, playerId: this.game.getLocalPlayerId(),
        });
      };
      const detail = document.createElement('small');
      detail.textContent = hint;
      const equipment = panel.querySelector('.equipment');
      panel.insertBefore(button, equipment);
      panel.insertBefore(detail, equipment);
    };
    const empty = vehicles.filter(u => !u.passengerCount && !u.getWeapons().length && !u.returning);
    const value = (units: Unit[]) => units.reduce((sum,u) => sum + u.cost, 0) + ' cr';
    const returning = vehicles.filter(u => u.returning);
    button(vehicles.filter(u => u.passengerCount), CommandType.Unload, 'unload-transport', 'Unload · E',
      'Select a squad and right-click a vehicle to board.');
    button(empty, CommandType.SellTransport, 'sell-transport', 'Sell ' + empty.length + ' · ' + value(empty),
      'Empty unarmed transports drive to the nearest entry. Refund on arrival.');
    button(returning, CommandType.Stop, 'cancel-return', 'Stop return',
      'Returning ' + returning.length + ' · ' + value(returning) + ' on arrival');
  }

  update(_dt: number): void {
    // Could update selection visuals here if needed
  }
}
