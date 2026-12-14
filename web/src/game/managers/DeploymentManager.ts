/**
 * DeploymentManager - Manages unit deployment during setup phase
 */

import * as THREE from 'three';
import { starterGroup } from '../StarterGroup';
import { CommandType } from '../multiplayer/CommandProtocol';
import type { Game } from '../../core/Game';
import type { DeckData, UnitData, DeploymentZone, UnitCategory } from '../../data/types';
import { getUnitById } from '../../data/factions';
import { GAME_CONSTANTS } from '../../data/types';
import { reinforcementCost } from '@shared/simulation/MatchRules';

// Etched silhouettes paired with the category codes keep the rack compact.
const categoryMarks: Record<UnitCategory, { label: string; path: string }> = {
  LOG: { label: 'Logistics', path: 'M3 6 12 2 21 6 12 10ZM3 8 11 12V22L3 18ZM21 8 13 12V22L21 18Z' },
  INF: { label: 'Infantry', path: 'M11 2H13V12H11ZM9 4V13H15V4Q21 6 21 14H23V16H16V21L13 22V18H11V22L8 21V16H1V14H3Q3 6 9 4Z' },
  TNK: { label: 'Armour', path: 'M5 8 8 4H16L19 8V10H5ZM2 11H22V19H18V16H6V19H2ZM7 17H17V20H7Z' },
  REC: { label: 'Reconnaissance', path: 'M1 12Q12 -3 23 12Q12 27 1 12ZM6 12A6 6 0 1 0 18 12A6 6 0 1 0 6 12M9 12A3 3 0 1 0 15 12A3 3 0 1 0 9 12' },
  AA: { label: 'Air defence', path: 'M12 1 22 11V15L12 6 2 15V11ZM12 10 20 18V22L12 15 4 22V18Z' },
  ART: { label: 'Artillery', path: 'M3 8 6 5 10 9 16 3 20 7 14 13 18 17 15 20 11 16 6 21 2 17 7 12ZM19 1 23 5 21 7 17 3Z' },
  HEL: { label: 'Helicopters', path: 'M2 4H22V6H13V9H18L23 15 18 18H11L7 14 1 12V8L4 11H8L10 9H11V6H2ZM9 19H20V21H9Z' },
  AIR: { label: 'Aircraft', path: 'M12 1 14 4 15 9 23 14V17L15 14 14 18 17 21V23L12 21 7 23V21L10 18 9 14 1 17V14L9 9 10 4Z' },
};

export interface DeployableUnit {
  unitData: UnitData;
  totalQuantity: number;      // Total units available from this card
  deployedCount: number;       // How many have been deployed
  deployedUnitIds: string[];  // IDs of all deployed units from this card
}

// Grouped unit type for stacked display
interface StackedUnitType {
  unitData: UnitData;
  available: number;  // Count of undeployed units
  deployed: number;   // Count of deployed units
}

export class DeploymentManager {
  private readonly game: Game;
  private deployableUnits: DeployableUnit[] = [];
  private selectedUnitIndex: number = -1;
  private selectedUnitTypeId: string | null = null;  // For multi-placement with shift
  private deploymentZones: DeploymentZone[] = [];
  private battleBarCategory: UnitCategory = 'INF';  // Category for the top unit bar
  private previousDiscount = 0;
  private authoritativeCredits: number = GAME_CONSTANTS.STARTING_CREDITS;

  // Ghost preview mesh
  private ghostMesh: THREE.Mesh | null = null;
  private isPlacingUnit = false;
  private placementInputBound = false;

  // Battle phase reinforcement waiting state
  private waitingForReinforcementDestination = false;
  private pendingReinforcementUnitIndex = -1;

  constructor(game: Game) {
    this.game = game;
  }

  initialize(deck: DeckData, deploymentZones: DeploymentZone[]): void {
    this.deploymentZones = deploymentZones;
    this.authoritativeCredits = GAME_CONSTANTS.STARTING_CREDITS;
    this.previousDiscount = 0;

    // Create deployable units from deck
    this.deployableUnits = deck.units.map(deckUnit => {
      const unitData = getUnitById(deckUnit.unitId);
      if (!unitData) {
        console.warn('[Deploy] Could not find unit data for:', deckUnit.unitId);
      }
      return {
        unitData: unitData!,
        totalQuantity: deckUnit.quantity || 1,  // Use quantity from card, default to 1
        deployedCount: 0,                       // None deployed yet
        deployedUnitIds: [],                    // Empty array
      };
    }).filter(du => du.unitData !== undefined);

    if (!this.placementInputBound) {
      const canvas = this.game.renderer.domElement;
      canvas.addEventListener('mousemove', this.onMouseMove.bind(this));
      canvas.addEventListener('click', this.onClick.bind(this));
      canvas.addEventListener('contextmenu', this.onRightClick.bind(this));
      document.addEventListener('keydown', this.onKeyDown.bind(this));
      this.placementInputBound = true;
    }
  }

  private getStackedUnitTypes(): StackedUnitType[] {
    const stacks = new Map<string, StackedUnitType>();

    this.deployableUnits.forEach(du => {
      const typeId = du.unitData.id;
      if (!stacks.has(typeId)) {
        stacks.set(typeId, {
          unitData: du.unitData,
          available: 0,
          deployed: 0,
        });
      }
      const stack = stacks.get(typeId)!;

      // Sum up quantities from this card
      const remainingFromCard = du.totalQuantity - du.deployedCount;
      stack.available += remainingFromCard;
      stack.deployed += du.deployedCount;
    });

    return Array.from(stacks.values());
  }

  private createGhostMesh(): void {
    // Remove existing ghost
    if (this.ghostMesh) {
      this.game.scene.remove(this.ghostMesh);
      this.ghostMesh.geometry.dispose();
      (this.ghostMesh.material as THREE.Material).dispose();
    }

    const du = this.deployableUnits[this.selectedUnitIndex];
    if (!du) return;

    // Create simple ghost mesh
    let geometry: THREE.BufferGeometry;
    switch (du.unitData.category) {
      case 'TNK':
        geometry = new THREE.BoxGeometry(2, 1, 3);
        break;
      case 'INF':
        geometry = new THREE.CapsuleGeometry(0.3, 1, 8, 16);
        break;
      default:
        geometry = new THREE.BoxGeometry(1.5, 1, 2);
    }

    const material = new THREE.MeshBasicMaterial({
      color: 0x4a9eff,
      transparent: true,
      opacity: 0.5,
    });

    this.ghostMesh = new THREE.Mesh(geometry, material);
    this.ghostMesh.position.y = 0.5;
    this.game.scene.add(this.ghostMesh);
  }

  private onMouseMove(event: MouseEvent): void {
    if (!this.isPlacingUnit || !this.ghostMesh) return;

    const worldPos = this.game.screenToWorld(event.clientX, event.clientY);
    if (worldPos) {
      this.ghostMesh.position.set(worldPos.x, 0.5, worldPos.z);

      // Check if in deployment zone
      const inZone = this.isInDeploymentZone(worldPos.x, worldPos.z);
      (this.ghostMesh.material as THREE.MeshBasicMaterial).color.setHex(
        inZone ? 0x4aff4a : 0xff4a4a
      );
    }
  }

  private onClick(event: MouseEvent): void {
    // Only handle left clicks
    if (event.button !== 0) return;
    if (!this.isPlacingUnit) return;

    const worldPos = this.game.screenToWorld(event.clientX, event.clientY);
    if (!worldPos) return;

    // Check if in deployment zone
    if (!this.isInDeploymentZone(worldPos.x, worldPos.z)) return;

    // Check if shift is held for multi-placement
    const shiftHeld = event.shiftKey;

    // Deploy the unit
    this.deployUnit(this.selectedUnitIndex, worldPos, shiftHeld);
  }

  private onRightClick(event: MouseEvent): void {
    event.preventDefault();

    // Cancel placement
    if (this.isPlacingUnit) {
      this.cancelPlacement();
    }
  }

  /**
   * Handle keyboard hotkeys for the unit bar
   * F1-F12: Select unit 1-12 in current category
   * Ctrl+F1-F12: Switch to tab 1-12
   */
  private onKeyDown(event: KeyboardEvent): void {
    // Only handle F1-F12 keys
    const fKeyMatch = event.key.match(/^F(\d+)$/);
    if (!fKeyMatch || !fKeyMatch[1]) return;

    const fKeyNum = parseInt(fKeyMatch[1], 10);
    if (fKeyNum < 1 || fKeyNum > 12) return;

    // Only handle if unit bar is visible (Setup or Battle phase)
    const unitBar = document.getElementById('battle-unit-bar');
    if (!unitBar || !unitBar.classList.contains('visible')) return;

    event.preventDefault();

    if (event.ctrlKey) {
      // Ctrl+F1-F12: Switch category tabs
      this.switchToTabByIndex(fKeyNum - 1);
    } else {
      // F1-F12: Select unit by index in current category
      this.selectUnitByIndex(fKeyNum - 1);
    }
  }

  /**
   * Switch to a category tab by index (0-based)
   */
  private switchToTabByIndex(index: number): void {
    const stackedByType = this.getStackedUnitTypes();

    // Get categories that have available units
    const categories: UnitCategory[] = ['LOG', 'INF', 'TNK', 'REC', 'AA', 'ART', 'HEL', 'AIR'];
    const availableCategories = categories.filter(cat =>
      stackedByType.some(stack => stack.unitData.category === cat && stack.available > 0)
    );

    if (index >= 0 && index < availableCategories.length) {
      this.battleBarCategory = availableCategories[index]!;
      this.renderBattleUnitBar();
    }
  }

  /**
   * Select a unit by index in the current category (0-based)
   */
  private selectUnitByIndex(index: number): void {
    const stackedByType = this.getStackedUnitTypes();

    // Get units in current category that are available
    const categoryUnits = stackedByType.filter(
      stack => stack.unitData.category === this.battleBarCategory && stack.available > 0
    );

    if (index >= 0 && index < categoryUnits.length) {
      const unit = categoryUnits[index]!;
      if (this.orderCost(unit.unitData) <= this.credits) {
        this.queueUnitFromBar(unit.unitData.id);
      }
    }
  }

  private isInDeploymentZone(x: number, z: number): boolean {
    if (this.deploymentZones.length === 0) return false;

    return this.deploymentZones.some(zone =>
      x >= zone.minX &&
      x <= zone.maxX &&
      z >= zone.minZ &&
      z <= zone.maxZ
    );
  }

  deployStarterGroup(): number {
    const zone = this.deploymentZones[0];
    if (!zone || this.game.multiplayerBattleSync.isUsingAuthoritativeSync()) return 0;
    const occupied = this.game.unitManager.getAllUnits('player').map(unit => unit.position);
    const cards = this.deployableUnits.map(({ unitData, totalQuantity, deployedCount }) => ({
      category: unitData.category,
      cost: unitData.cost,
      available: totalQuantity - deployedCount,
    }));
    const plan = starterGroup(cards, this.credits, zone, (x, z) => {
      const cell = this.game.getTerrainAt(x, z);
      return !!cell && !['river', 'water', 'building'].includes(cell.type)
        && !occupied.some(p => Math.hypot(p.x - x, p.z - z) < 4);
    });
    for (const { index, x, z } of plan) {
      this.deployUnit(index, new THREE.Vector3(x, this.game.getElevationAt(x, z), z));
    }
    return plan.length;
  }

  private deployUnit(index: number, position: THREE.Vector3, continueAfter: boolean = false): void {
    const du = this.deployableUnits[index];
    // Check if card has units available
    if (!du || du.deployedCount >= du.totalQuantity) return;

    // Check credits
    if (du.unitData.cost > this.credits) return;

    const unitTypeId = du.unitData.id;

    const sync = this.game.multiplayerBattleSync;
    if (sync.isUsingAuthoritativeSync()) {
      sync.sendCommandToAuthServer({
        type: CommandType.SpawnUnit,
        tick: sync.getServerTick() + 2,
        playerId: this.game.getLocalPlayerId(),
        unitIds: [],
        unitType: unitTypeId,
        targetX: position.x,
        targetZ: position.z,
      });
      if (!continueAfter) this.cancelPlacement();
      return;
    }

    // Spawn the unit
    const unit = this.game.unitManager.spawnUnit({
      position,
      team: 'player',
      ownerId: 'player',
      unitType: unitTypeId,
      name: du.unitData.name,
    });

    // Track deployment
    du.deployedCount++;
    du.deployedUnitIds.push(unit.id);

    // Deduct credits
    this.game.economyManager.spendCredits(du.unitData.cost);

    // Check if we should continue placing more units of the same type
    if (continueAfter && this.selectedUnitTypeId) {
      // Check if current card still has units available
      if (du.deployedCount < du.totalQuantity && du.unitData.cost <= this.credits) {
        // Continue with same card
        this.refreshAffordability();
        return;
      }

      // Find the next card with available units of the same type
      const nextIndex = this.deployableUnits.findIndex(
        d => d.unitData.id === this.selectedUnitTypeId && d.deployedCount < d.totalQuantity
      );

      if (nextIndex !== -1 && this.deployableUnits[nextIndex]!.unitData.cost <= this.credits) {
        // Continue placing from next card
        this.selectedUnitIndex = nextIndex;
        this.refreshAffordability();
        return;
      }
    }

    // Cancel placement mode
    this.cancelPlacement();
  }

  applyAuthoritativeInventory(credits: number, remainingByUnitType: Record<string, number>): void {
    const discount = this.game.economyManager.reinforcementDiscount;
    let changed = this.authoritativeCredits !== credits || this.previousDiscount !== discount;
    this.previousDiscount = discount;
    this.authoritativeCredits = credits;
    const remaining = new Map(Object.entries(remainingByUnitType));

    // Keep unused copies on later cards, matching the order used when selecting a unit.
    for (let index = this.deployableUnits.length - 1; index >= 0; index--) {
      const card = this.deployableUnits[index]!;
      const id = card.unitData.id;
      const remainingCopies = remaining.get(id) ?? 0;
      const available = Math.min(card.totalQuantity, remainingCopies);
      const deployed = card.totalQuantity - available;
      remaining.set(id, remainingCopies - available);
      changed = changed || card.deployedCount !== deployed;
      card.deployedCount = deployed;
    }

    if (!changed) return;

    const canOrder = (card: DeployableUnit, unitType: string | null | undefined) =>
      card.unitData.id === unitType && card.deployedCount < card.totalQuantity && this.orderCost(card.unitData) <= credits;

    if (this.isPlacingUnit) {
      this.selectedUnitIndex = this.deployableUnits.findIndex((card) => canOrder(card, this.selectedUnitTypeId));
      if (this.selectedUnitIndex === -1) this.cancelPlacement();
    }

    if (this.waitingForReinforcementDestination) {
      const unitType = this.deployableUnits[this.pendingReinforcementUnitIndex]?.unitData.id;
      this.pendingReinforcementUnitIndex = this.deployableUnits.findIndex((card) => canOrder(card, unitType));
      if (this.pendingReinforcementUnitIndex === -1) this.cancelReinforcementWait();
    }

    this.refreshAffordability();
  }

  cancelPlacement(): void {
    this.isPlacingUnit = false;
    this.selectedUnitIndex = -1;
    this.selectedUnitTypeId = null;

    // Remove ghost mesh
    if (this.ghostMesh) {
      this.game.scene.remove(this.ghostMesh);
      this.ghostMesh.geometry.dispose();
      (this.ghostMesh.material as THREE.Material).dispose();
      this.ghostMesh = null;
    }

    this.refreshAffordability();
  }

  refundDeployment(unitId: string): void {
    if (this.game.multiplayerBattleSync.isUsingAuthoritativeSync()) return;
    for (const card of this.deployableUnits) {
      const index = card.deployedUnitIds.indexOf(unitId);
      if (index < 0) continue;
      card.deployedUnitIds.splice(index, 1);
      card.deployedCount--;
      this.game.economyManager.addPlayerCredits(card.unitData.cost);
      this.refreshAffordability();
      return;
    }
  }

  private orderCost(unit: UnitData): number {
    return this.game.phase === 'battle'
      ? reinforcementCost(unit.cost, this.game.economyManager.reinforcementDiscount)
      : unit.cost;
  }

  private get credits(): number {
    return this.game.multiplayerBattleSync.isUsingAuthoritativeSync()
      ? this.authoritativeCredits
      : this.game.economyManager.getPlayerCredits();
  }

  getCredits(): number {
    return this.credits;
  }

  /**
   * Render the horizontal battle unit bar for quick reinforcement access
   */
  renderBattleUnitBar(): void {
    const unitBar = document.getElementById('battle-unit-bar');
    const unitTabs = document.getElementById('battle-unit-tabs');
    const unitCards = document.getElementById('battle-unit-cards');
    if (!unitBar || !unitTabs || !unitCards) return;

    // Get stacked unit types (grouped by type)
    const stackedByType = this.getStackedUnitTypes();

    // Count available and total units per category
    const categoryCounts = new Map<UnitCategory, { available: number; total: number }>();
    for (const stack of stackedByType) {
      const cat = stack.unitData.category;
      const existing = categoryCounts.get(cat) ?? { available: 0, total: 0 };
      existing.available += stack.available;
      existing.total += stack.available + stack.deployed;
      categoryCounts.set(cat, existing);
    }

    // If current category is empty and has no units at all, switch to first with any units
    const currentCatData = categoryCounts.get(this.battleBarCategory);
    if (!currentCatData || currentCatData.total === 0) {
      const firstCat = Array.from(categoryCounts.entries()).find(([_, data]) => data.total > 0)?.[0];
      if (firstCat) {
        this.battleBarCategory = firstCat;
      }
    }

    // Render category tabs (show all categories that have any units, gray out empty ones)
    const categories: UnitCategory[] = ['LOG', 'INF', 'TNK', 'REC', 'AA', 'ART', 'HEL', 'AIR'];
    unitTabs.innerHTML = categories
      .filter(cat => {
        const data = categoryCounts.get(cat);
        return data && data.total > 0; // Only show tabs for categories that had units in deck
      })
      .map(cat => {
        const data = categoryCounts.get(cat) ?? { available: 0, total: 0 };
        const isActive = cat === this.battleBarCategory;
        const isEmpty = data.available === 0;
        return `
          <button type="button" class="battle-tab ${isActive ? 'active' : ''} ${isEmpty ? 'empty' : ''}"
                  title="${categoryMarks[cat].label}" aria-pressed="${isActive}"
                  data-category="${cat}" ${isEmpty ? 'disabled' : ''}>
            <svg viewBox="0 0 24 24" aria-hidden="true" width="16" height="16">
              <path d="${categoryMarks[cat].path}" fill="currentColor" fill-rule="evenodd"/>
            </svg>
            ${cat}<span class="tab-count">${data.available}</span>
          </button>
        `;
      }).join('');

    // Bind tab click handlers
    unitTabs.querySelectorAll('.battle-tab').forEach(tab => {
      tab.addEventListener('click', (e) => {
        const tabEl = e.currentTarget as HTMLElement;
        const category = tabEl.getAttribute('data-category') as UnitCategory;
        if (category) {
          this.battleBarCategory = category;
          this.renderBattleUnitBar();
        }
      });
    });

    // Filter and render unit cards for current category (show all, gray out unavailable)
    unitCards.innerHTML = stackedByType
      .filter(stack => stack.unitData.category === this.battleBarCategory)
      .map(stack => {
        const allDeployed = stack.available === 0;
        const price = this.orderCost(stack.unitData);
        const tooExpensive = price > this.credits;

        // Check if this unit type is selected (setup phase or battle phase reinforcement)
        const isSetupPlacement = this.selectedUnitTypeId === stack.unitData.id && this.isPlacingUnit;
        const isBattleReinforcement = this.waitingForReinforcementDestination &&
                                      this.pendingReinforcementUnitIndex !== -1 &&
                                      this.deployableUnits[this.pendingReinforcementUnitIndex]?.unitData.id === stack.unitData.id;
        const isSelected = isSetupPlacement || isBattleReinforcement;

        return `
          <button type="button" class="battle-unit-card ${allDeployed ? 'all-deployed' : ''} ${tooExpensive && !allDeployed ? 'too-expensive' : ''} ${isSelected ? 'selected' : ''}"
               data-unit-type="${stack.unitData.id}"
               aria-pressed="${isSelected}" ${allDeployed || tooExpensive ? 'disabled' : ''}
               aria-label="${stack.unitData.name}, ${price} credits, ${stack.available} available"
               title="${stack.unitData.name} - ${price} credits${allDeployed ? ' (all deployed)' : ''}">
            <span class="unit-name">${stack.unitData.name}</span>
            <span class="unit-cost-row"><span class="unit-cost">${price}</span><span class="unit-count-badge ${allDeployed ? 'empty' : ''}">x${stack.available}</span></span>
          </button>
        `;
      }).join('');

    // Bind card click handlers
    unitCards.querySelectorAll('.battle-unit-card').forEach(card => {
      card.addEventListener('click', (e) => {
        const cardEl = e.currentTarget as HTMLElement;
        if (cardEl.classList.contains('too-expensive')) return;
        if (cardEl.classList.contains('all-deployed')) return;

        const unitTypeId = cardEl.getAttribute('data-unit-type');
        if (unitTypeId) {
          this.queueUnitFromBar(unitTypeId);
        }
      });
    });
  }

  /**
   * Handle unit selection from the battle unit bar
   * - Setup phase: Start ghost placement mode (click to place)
   * - Battle phase: Enter waiting mode for destination click
   */
  private queueUnitFromBar(unitTypeId: string): void {
    // Find the first card with available units of this type
    const duIndex = this.deployableUnits.findIndex(
      d => d.unitData.id === unitTypeId && d.deployedCount < d.totalQuantity
    );

    if (duIndex === -1) {
      return;
    }

    const du = this.deployableUnits[duIndex]!;

    // Check credits
    if (this.orderCost(du.unitData) > this.credits) {
      return;
    }

    // Setup phase: Start ghost placement mode
    if (this.game.phase === 'setup') {
      this.selectedUnitIndex = duIndex;
      this.selectedUnitTypeId = unitTypeId;
      this.isPlacingUnit = true;
      this.createGhostMesh();
      this.renderBattleUnitBar(); // Update selection state
      return;
    }

    // Battle phase: Enter waiting mode for destination click
    this.waitingForReinforcementDestination = true;
    this.pendingReinforcementUnitIndex = duIndex;
    this.renderBattleUnitBar();
  }

  refreshAffordability(): void {
    this.renderBattleUnitBar();
  }

  /**
   * Show the battle unit bar
   */
  showBattleUnitBar(): void {
    const unitBar = document.getElementById('battle-unit-bar');
    if (unitBar) {
      unitBar.classList.add('visible');
      this.renderBattleUnitBar();
    }
    const infoPanel = document.getElementById('battle-info-panel');
    if (infoPanel) {
      infoPanel.classList.add('visible');
    }
  }

  /**
   * Hide the battle unit bar
   */
  hideBattleUnitBar(): void {
    const unitBar = document.getElementById('battle-unit-bar');
    if (unitBar) {
      unitBar.classList.remove('visible');
    }
    const infoPanel = document.getElementById('battle-info-panel');
    if (infoPanel) {
      infoPanel.classList.remove('visible');
    }
  }

  /**
   * Check if waiting for reinforcement destination click
   */
  isWaitingForReinforcementDestination(): boolean {
    return this.waitingForReinforcementDestination;
  }

  /**
   * Handle destination click for battle phase reinforcement
   */
  handleReinforcementDestinationClick(worldPos: THREE.Vector3): void {
    if (!this.waitingForReinforcementDestination || this.pendingReinforcementUnitIndex === -1) {
      return;
    }

    const du = this.deployableUnits[this.pendingReinforcementUnitIndex];
    if (!du || du.deployedCount >= du.totalQuantity || this.orderCost(du.unitData) > this.credits) {
      this.cancelReinforcementWait();
      return;
    }

    // Find closest resupply point to destination
    const closestResupplyPoint = this.game.reinforcementManager.findClosestResupplyPoint(worldPos);
    if (!closestResupplyPoint) {
      this.cancelReinforcementWait();
      return;
    }

    // Get movement modifiers
    const movementMods = this.game.inputManager.movementModifiers;
    let moveType: 'normal' | 'attack' | 'reverse' | 'fast' | null = 'normal';
    if (movementMods.attackMove) {
      moveType = 'attack';
    } else if (movementMods.reverse) {
      moveType = 'reverse';
    } else if (movementMods.fast) {
      moveType = 'fast';
    }

    const sync = this.game.multiplayerBattleSync;
    sync.sendQueueReinforcementCommand(closestResupplyPoint.id, du.unitData.id, worldPos.x, worldPos.z, moveType);

    // Check if shift is held for multi-placement
    const shiftHeld = this.game.inputManager.modifiers.shift;
    if (shiftHeld) {
      // Find next undeployed unit of the same type
      const unitTypeId = du.unitData.id;
      const nextUnitIndex = this.deployableUnits.findIndex(
        d => d.unitData.id === unitTypeId && d.deployedCount < d.totalQuantity
      );

      if (nextUnitIndex !== -1) {
        // Found another unit of same type, keep waiting for next placement
        this.pendingReinforcementUnitIndex = nextUnitIndex;
        this.renderBattleUnitBar();
        return;
      }
    }
    this.cancelReinforcementWait();
  }

  /**
   * Cancel waiting for reinforcement destination
   */
  cancelReinforcementWait(): void {
    if (this.waitingForReinforcementDestination) {
      this.waitingForReinforcementDestination = false;
      this.pendingReinforcementUnitIndex = -1;
      // Clear the preview path
      this.game.reinforcementManager.clearPreviewPath();
      // Re-render to clear selection visual
      this.renderBattleUnitBar();
    }
  }

  /**
   * Update reinforcement preview path
   */
  updateReinforcementPreviewPath(mouseWorldPos: THREE.Vector3): void {
    if (!this.waitingForReinforcementDestination || this.pendingReinforcementUnitIndex === -1) {
      return;
    }

    // Find closest resupply point to show path from
    const closestResupplyPoint = this.game.reinforcementManager.findClosestResupplyPoint(mouseWorldPos);
    if (!closestResupplyPoint) {
      return;
    }

    // Update the reinforcement manager's preview path
    this.game.reinforcementManager.updatePreviewPathFromPoint(
      closestResupplyPoint,
      mouseWorldPos
    );
  }

  dispose(): void {
    this.cancelPlacement();
    this.cancelReinforcementWait();
  }
}
