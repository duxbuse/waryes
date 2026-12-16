import { GAME_CONSTANTS } from '../data/types';

export interface PlannedOrder {
  index: number;
  point: string;
  x: number;
  z: number;
  move: 'normal' | 'fast' | 'attack' | 'reverse';
}

/** Plans live in the UI. The server still validates every order against real stock and funds. */
export class WavePlanner {
  editing = false;
  private confirmed = false;
  private orders: PlannedOrder[] = [];

  constructor(private readonly dispatch: (orders: PlannedOrder[]) => boolean) {}

  reserved(index: number) {
    return this.orders.filter(o => o.index === index).length;
  }

  allocateReservedStock(cards: { unitData: { id: string } }[], remaining: Map<string, number>) {
    if (!this.orders.length) return;
    const held = new Map<number, number>();
    for (const { index } of this.orders) {
      const id = cards[index]!.unitData.id;
      const stock = remaining.get(id) ?? 0;
      if (!stock) continue;
      remaining.set(id, stock - 1);
      held.set(index, (held.get(index) ?? 0) + 1);
    }
    return held;
  }

  append(orders: PlannedOrder[]) {
    this.confirmed = false;
    this.editing = true;
    this.orders.push(...orders);
  }

  flush() {
    if (this.confirmed && this.dispatch(this.orders)) this.reset();
  }

  reset() {
    this.orders = [];
    this.editing = this.confirmed = false;
  }

  render(tabs: HTMLElement, bar: HTMLElement, cards: {name:string;cost:number}[], credits: number, remainingWaves: number, refresh: () => void) {
    const button = (parent: HTMLElement, label: string, action: () => void, id = '') => {
      const b = document.createElement('button');
      b.type = 'button';
      if (id) b.id = id;
      b.textContent = label;
      b.onclick = () => { action(); refresh(); };
      parent.append(b);
      return b;
    };
    const toggle = button(tabs, this.editing ? 'Done' : this.orders.length ? 'Edit plan' : 'Plan wave', () => {
      this.editing = !this.editing;
      this.confirmed = false;
    }, 'plan-wave');
    toggle.setAttribute('aria-pressed', String(this.editing));
    toggle.title = 'Choose units, mark their destinations, then confirm to order together when funded.';
    if (!this.orders.length && !this.editing) return;
    const panel = document.createElement('div');
    panel.id = 'wave-orders';
    bar.append(panel);
    if (!this.orders.length) {
      panel.textContent = 'Choose a unit or group, then click its destination. Confirm when ready.';
      return;
    }
    const total = this.orders.reduce((sum, o) => sum + cards[o.index]!.cost, 0);
    const waves = Math.max(0, Math.ceil((total - credits) / GAME_CONSTANTS.INCOME_PER_WAVE));
    const balance = credits + waves * GAME_CONSTANTS.INCOME_PER_WAVE - total;
    const unfunded = waves > remainingWaves;
    const status = document.createElement('span');
    status.textContent = (this.confirmed ? 'Confirmed' : 'Draft') + ' · ' + total + ' cr · ' +
      (unfunded ? 'Insufficient future income' :
        (waves ? waves + (waves === 1 ? ' wave' : ' waves') : 'Ready') + ' · ' + balance + ' left');
    panel.append(status);
    if (!this.confirmed) button(panel, waves ? 'Confirm' : 'Send now', () => {
      this.confirmed = true;
      this.editing = false;
      this.flush();
    }, 'confirm-wave').disabled = unfunded;
    button(panel, 'Clear', () => this.reset(), 'clear-wave');
    for (const [i,o] of this.orders.entries()) {
      const card = cards[o.index]!;
      const remove = button(panel, card.name + ' · ' + card.cost + ' ×', () => {
        this.orders.splice(i,1);
        this.confirmed = false;
        this.editing = true;
      });
      remove.dataset.removeOrder = String(i);
      remove.title = 'Remove order to ' + Math.round(o.x) + ', ' + Math.round(o.z);
    }
  }
}
