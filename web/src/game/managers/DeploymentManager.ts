/**
 * DeploymentManager - Manages unit deployment during setup phase
 */

import * as THREE from 'three';
import { WavePlanner, type PlannedOrder } from '../WavePlanner';
import { starterGroup } from '../StarterGroup';
import { getStarterOpening } from '@shared/data/starterDecks';
import { deploymentCost } from '@shared/data/deckRules';
import { deploymentBounds, forwardDeploymentPosition, forwardDeployRange, insideDeployment } from '@shared/simulation/DeploymentZone';
import { CommandType } from '../multiplayer/CommandProtocol';
import type { Game } from '../../core/Game';
import type { DeckData, UnitData, DeploymentZone, UnitCategory } from '../../data/types';
import { getUnitById } from '../../data/factions';
import { dismountHint } from '../../data/unitStats';
import { GAME_CONSTANTS } from '../../data/types';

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
  name: string;
  cost: number;
  totalQuantity: number;      // Total units available from this card
  deployedCount: number;       // How many have been deployed
  deployedUnitIds: string[];  // IDs of all deployed units from this card
}

// Grouped unit type for stacked display
interface StackedUnitType {
  index: number;
  unitData: UnitData;
  available: number;  // Count of undeployed units
  deployed: number;   // Count of deployed units
}

export class DeploymentManager {
  private readonly game: Game;
  private readonly planner = new WavePlanner(orders => this.dispatch(orders));
  private groups: NonNullable<DeckData['groups']> = [];
  private opening: readonly number[] | undefined;
  private cards: DeckData['units'] = [];
  private variants = false;
  private groupOrder: number[] = [];
  private deployableUnits: DeployableUnit[] = [];
  private selectedUnitIndex: number = -1;
  private selectedUnitTypeId: string | null = null;  // For multi-placement with shift
  private deploymentZones: DeploymentZone[] = [];
  private battleBarCategory: UnitCategory = 'INF';  // Category for the top unit bar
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
    this.planner.reset();
    this.waitingForReinforcementDestination = false;
    this.groupOrder = [];
    this.cards = deck.units;
    this.groups = [...(deck.groups ?? [])];
    this.opening = getStarterOpening(deck);
    this.variants = !!this.groups.length || this.cards.some(c => c.veterancy || c.transportId);
    this.deploymentZones = deploymentZones;
    this.previewPlacement();
    this.authoritativeCredits = GAME_CONSTANTS.STARTING_CREDITS;

    // Create deployable units from deck
    this.deployableUnits = deck.units.map(deckUnit => {
      const unitData = getUnitById(deckUnit.unitId)!;
      const transport = deckUnit.transportId && getUnitById(deckUnit.transportId);
      return {
        unitData,
        name: unitData.name + (transport ? ' + ' + transport.name : ''),
        cost: deploymentCost(deckUnit, getUnitById),
        totalQuantity: deckUnit.quantity || 1,  // Use quantity from card, default to 1
        deployedCount: 0,                       // None deployed yet
        deployedUnitIds: [],                    // Empty array
      };
    });

    if (!this.placementInputBound) {
      const canvas = this.game.renderer.domElement;
      canvas.addEventListener('mousemove', this.onMouseMove.bind(this));
      canvas.addEventListener('click', this.onClick.bind(this));
      canvas.addEventListener('contextmenu', this.onRightClick.bind(this));
      document.addEventListener('keydown', this.onKeyDown.bind(this));
      this.placementInputBound = true;
    }
  }

  private variant(i: number) {
    const c = this.cards[i]!;
    return c.unitId + '/' + c.veterancy + '/' + (c.transportId ?? '');
  }

  private free(i: number) {
    const card = this.deployableUnits[i]!;
    if (card.unitData.transportCapacity) return 0;
    return card.totalQuantity - card.deployedCount - this.planner.reserved(i);
  }

  get remainingByCard() {
    return this.deployableUnits.map(card => card.totalQuantity - card.deployedCount);
  }

  private nextCopy(index: number): number {
    const key = this.variant(index);
    return this.deployableUnits.findIndex((_,i) => this.variant(i) === key && this.free(i) > 0);
  }

  private getStackedUnitTypes(): StackedUnitType[] {
    const stacks = new Map<string, StackedUnitType>();

    this.deployableUnits.forEach((du,index) => {
      if (du.unitData.transportCapacity) return;
      const typeId = this.variant(index);
      if (!stacks.has(typeId)) {
        stacks.set(typeId, {
          index,
          unitData: du.unitData,
          available: 0,
          deployed: 0,
        });
      }
      const stack = stacks.get(typeId)!;

      // Sum up quantities from this card
      const remainingFromCard = Math.max(0, this.free(index));
      if (!stack.available && remainingFromCard) stack.index = index;
      stack.available += remainingFromCard;
      stack.deployed += du.totalQuantity - remainingFromCard;
    });

    return Array.from(stacks.values());
  }

  private previewPlacement(unit?: UnitData): void {
    // The online guest's legal front is reversed, but friendly territory always uses the local colour.
    const zones = this.deploymentZones.map(zone => ({ ...deploymentBounds(zone, unit, this.game.currentMap), team: 'player' as const }));
    this.game.mapRenderer?.getTerrainZoneShader()?.setDeploymentZones(zones);
    if (this.game.minimapRenderer) this.game.minimapRenderer.placementZones = zones;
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
    this.previewPlacement(du.unitData);

    // Create simple ghost mesh
    let geometry: THREE.BufferGeometry;
    switch (this.cards[this.selectedUnitIndex]?.transportId ? 'LOG' : du.unitData.category) {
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
      if (this.planner.editing || this.deployableUnits[unit.index]!.cost <= this.credits) {
        this.queueUnitFromBar(unit.index);
      }
    }
  }

  private isInDeploymentZone(x: number, z: number): boolean {
    const unit = this.deployableUnits[this.selectedUnitIndex]?.unitData;
    return !!unit && this.deploymentZones.some(zone => insideDeployment(this.game.currentMap, zone, unit, x, z));
  }

  deployStarterGroup(group?: number[]): number {
    const zone = this.deploymentZones[0];
    if (!zone || (!group && this.game.multiplayerBattleSync.isUsingAuthoritativeSync())) return 0;
    const occupied = this.game.unitManager.getAllUnits().map(unit => unit.position);
    const cards = this.deployableUnits.map(({ unitData, cost }, index) => ({
      category: unitData.category,
      cost,
      available: this.free(index),
    }));
    const isOpen = (x: number, z: number) => {
      const cell = this.game.getTerrainAt(x, z);
      return !!cell && !['river', 'water', 'building'].includes(cell.type)
        && !occupied.some(p => Math.hypot(p.x - x, p.z - z) < 4);
    };
    const plan = starterGroup(cards, this.credits, zone, isOpen, group, this.opening);
    for (const slot of plan) {
      const unit = this.deployableUnits[slot.index]!.unitData;
      const { x, z } = forwardDeploymentPosition(this.game.currentMap, zone, slot, unit, isOpen);
      const position = new THREE.Vector3(x, this.game.getElevationAt(x, z), z);
      occupied.push(position);
      this.deployUnit(slot.index, position, 'group');
    }
    if (plan.length) this.cancelPlacement();
    return plan.length;
  }

  private deployUnit(index: number, position: THREE.Vector3, continueAfter: boolean | 'group' = false): void {
    const du = this.deployableUnits[index];
    // Check if card has units available
    if (!du || this.free(index) <= 0) return;

    // Check credits
    if (du.cost > this.credits) return;

    const unitTypeId = du.unitData.id;

    const sync = this.game.multiplayerBattleSync;
    if (sync.isUsingAuthoritativeSync()) {
      sync.sendCommandToAuthServer({
        type: CommandType.SpawnUnit,
        tick: sync.getServerTick() + 2,
        playerId: this.game.getLocalPlayerId(),
        unitIds: [],
        unitType: unitTypeId,
        ...(this.variants && {cardIndex:index}),
        targetX: position.x,
        targetZ: position.z,
      });
      if (!continueAfter) this.cancelPlacement();
      return;
    }

    // Only the loaded vehicle is visible. Its ID also receives setup orders.
    const card = this.cards[index]!;
    const unit = this.game.unitManager.spawnUnit({
      position,
      team: 'player',
      ownerId: 'player',
      unitType: unitTypeId,
      transportId: card.transportId,
      ...(this.variants && { cardIndex: index, veterancy: card.transportId ? 0 : card.veterancy }),
    });

    // Track deployment
    du.deployedCount++;
    du.deployedUnitIds.push(unit.id);

    // Deduct credits
    this.game.economyManager.spendCredits(du.cost);
    if (continueAfter === 'group') return;

    // Check if we should continue placing more units of the same type
    if (continueAfter && this.selectedUnitTypeId) {
      // Check if current card still has units available
      if (du.deployedCount < du.totalQuantity && du.cost <= this.credits) {
        // Continue with same card
        this.refreshAffordability();
        return;
      }

      // Find the next card with available units of the same type
      const nextIndex = this.nextCopy(index);
      if (nextIndex !== -1 && this.deployableUnits[nextIndex]!.cost <= this.credits) {
        // Continue placing from next card
        this.selectedUnitIndex = nextIndex;
        this.refreshAffordability();
        return;
      }
    }

    // Cancel placement mode
    this.cancelPlacement();
  }

  applyAuthoritativeInventory(credits: number, remainingByUnitType: Record<string, number>, byCard?: number[]): void {
    let changed = this.authoritativeCredits !== credits;
    this.authoritativeCredits = credits;
    const remaining = new Map(Object.entries(remainingByUnitType));

    // A plain deck reports pooled stock. Allocate reserved copies first, then fill
    // from the back so a direct purchase never consumes a plan's last copy.
    const reserved = byCard ? undefined : this.planner.allocateReservedStock(this.deployableUnits, remaining);
    for (let index = this.deployableUnits.length - 1; index >= 0; index--) {
      const card = this.deployableUnits[index]!;
      const id = card.unitData.id;
      const remainingCopies = remaining.get(id) ?? 0;
      const held = reserved?.get(index) ?? 0;
      const available = byCard?.[index] ?? Math.min(card.totalQuantity, remainingCopies + held);
      const deployed = card.totalQuantity - available;
      remaining.set(id, remainingCopies + held - available);
      changed = changed || card.deployedCount !== deployed;
      card.deployedCount = deployed;
    }

    if (!changed) return;
    this.planner.flush();

    if (this.isPlacingUnit) {
      this.selectedUnitIndex = this.nextCopy(this.selectedUnitIndex);
      if (this.selectedUnitIndex < 0 || this.deployableUnits[this.selectedUnitIndex]!.cost > credits)
        this.cancelPlacement();
    }
    if (this.waitingForReinforcementDestination && !this.groupOrder.length) {
      this.pendingReinforcementUnitIndex = this.nextCopy(this.pendingReinforcementUnitIndex);
      if (this.pendingReinforcementUnitIndex < 0 ||
          (!this.planner.editing && this.deployableUnits[this.pendingReinforcementUnitIndex]!.cost > credits))
        this.cancelReinforcementWait();
    }

    this.refreshAffordability();
  }

  cancelPlacement(): void {
    if (this.isPlacingUnit && this.game.phase === 'setup') this.previewPlacement();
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
      this.game.economyManager.addPlayerCredits(card.cost);
      this.refreshAffordability();
      return;
    }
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

    unitBar.querySelector('#wave-orders')?.remove();
    if (this.groups.length) this.renderGroups(unitTabs);
    if (this.game.phase === 'battle') {
      this.planner.render(unitTabs,unitBar,this.deployableUnits,this.credits,this.game.economyManager.wavesRemaining,() => {
        this.cancelReinforcementWait();
        this.renderBattleUnitBar();
      });
    }

    // Filter and render unit cards for current category (show all, gray out unavailable)
    unitCards.innerHTML = stackedByType
      .filter(stack => stack.unitData.category === this.battleBarCategory)
      .map(stack => {
        const allDeployed = stack.available === 0;
        const rank = ['', ' · Vet', ' · Elite'][this.cards[stack.index]!.veterancy] ?? '';
        const { name, cost: price } = this.deployableUnits[stack.index]!;
        const transportId = this.cards[stack.index]!.transportId;
        const range = this.game.phase === 'setup' ? forwardDeployRange(stack.unitData) : 0;
        const forward = range ? '+' + range / 1000 + ' km' : '';
        const tooExpensive = !this.planner.editing && price > this.credits;

        // Check if this unit type is selected (setup phase or battle phase reinforcement)
        const isSetupPlacement = this.selectedUnitIndex === stack.index && this.isPlacingUnit;
        const isBattleReinforcement = this.waitingForReinforcementDestination &&
                                      this.pendingReinforcementUnitIndex !== -1 &&
                                      this.pendingReinforcementUnitIndex === stack.index;
        const isSelected = isSetupPlacement || isBattleReinforcement;

        return `
          <button type="button" class="battle-unit-card ${allDeployed ? 'all-deployed' : ''} ${tooExpensive && !allDeployed ? 'too-expensive' : ''} ${isSelected ? 'selected' : ''}"
               data-card-index="${stack.index}" data-unit-type="${stack.unitData.id}"
               aria-pressed="${isSelected}" ${allDeployed || tooExpensive ? 'disabled' : ''}
               aria-label="${name}${rank}, ${price} credits, ${stack.available} available${forward ? ', forward deployment ' + forward : ''}"
               title="${name} - ${price} credits${forward ? ' · Forward deployment ' + forward : ''}${allDeployed ? ' (all deployed)' : ''}${transportId ? ' · E to unload. ' + dismountHint : ''}">
            <span class="unit-name">${stack.unitData.name}${rank}</span>
            ${transportId ? '<span class="unit-carrier">+ ' + getUnitById(transportId)!.name + '</span>' : ''}
            <span class="unit-cost-row"><span class="unit-cost">${price}</span>${forward ? '<span class="forward-tag">' + forward + '</span>' : ''}<span class="unit-count-badge ${allDeployed ? 'empty' : ''}">x${stack.available}</span></span>
          </button>
        `;
      }).join('');

    // Bind card click handlers
    unitCards.querySelectorAll('.battle-unit-card').forEach(card => {
      card.addEventListener('click', (e) => {
        const cardEl = e.currentTarget as HTMLElement;
        if (cardEl.classList.contains('too-expensive')) return;
        if (cardEl.classList.contains('all-deployed')) return;

        this.queueUnitFromBar(Number(cardEl.dataset.cardIndex));
      });
    });
  }

  private renderGroups(tabs: HTMLElement) {
    const select = document.createElement('select');
    select.id = 'deployment-groups';
    select.setAttribute('aria-label', 'Deploy a group');
    select.add(new Option('Groups', ''));
    for (const [i,g] of this.groups.entries()) {
      const cost = g.cards.reduce((sum,index) => sum + this.deployableUnits[index]!.cost, 0);
      const item = new Option(g.name + ' · ' + cost, String(i));
      item.disabled = (!this.planner.editing && cost > this.credits) || g.cards.some(index => this.free(index) < 1);
      select.add(item);
    }
    select.onchange = () => {
      if (!select.value) return;
      const group = this.groups[Number(select.value)]!;
      if (this.game.phase === 'setup') {
        this.cancelPlacement();
        this.deployStarterGroup(group.cards);
      } else {
        this.queueUnitFromBar(group.cards[0]!);
        this.groupOrder = group.cards;
      }
    };
    tabs.prepend(select);
  }

  private queueUnitFromBar(duIndex: number): void {
    this.groupOrder = [];
    const unitTypeId = this.deployableUnits[duIndex]?.unitData.id;
    if (!unitTypeId) return;
    if (duIndex === -1) {
      return;
    }

    const du = this.deployableUnits[duIndex]!;

    // Check credits
    if (!this.planner.editing && du.cost > this.credits) {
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

  private dispatch(orders: PlannedOrder[]): boolean {
    const counts = new Map<number,number>();
    let cost = 0;
    for (const {index} of orders) {
      const card = this.deployableUnits[index]!;
      const n = (counts.get(index) ?? 0)+1;
      counts.set(index,n);
      cost += card.cost;
      if (cost > this.credits || card.totalQuantity-card.deployedCount < n) return false;
    }
    for (const order of orders) {
      const { index,point,x,z,move } = order;
      const type = this.deployableUnits[index]!.unitData.id;
      this.game.multiplayerBattleSync.sendQueueReinforcementCommand(point,type,x,z,move,...(this.variants ? [index] as const : []));
    }
    return true;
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
    if (!du || this.free(this.pendingReinforcementUnitIndex) <= 0 || (!this.planner.editing && du.cost > this.credits)) {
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

    const indices = this.groupOrder.length ? this.groupOrder : [this.pendingReinforcementUnitIndex];
    const orders: PlannedOrder[] = indices.map(index => ({
      index, point: closestResupplyPoint.id, x: worldPos.x, z: worldPos.z, move: moveType,
    }));
    if (this.planner.editing) this.planner.append(orders);
    else this.dispatch(orders);

    // Check if shift is held for multi-placement
    const shiftHeld = this.game.inputManager.modifiers.shift;
    if (shiftHeld && !this.groupOrder.length && !this.planner.editing) {
      // Find next undeployed unit of the same type
      const nextUnitIndex = this.nextCopy(this.pendingReinforcementUnitIndex);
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
    this.groupOrder = [];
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
