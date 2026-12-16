/** The number alongside this ring supplies the accessible countdown. */
export class CreditTickTimer {
  private readonly container = document.createElement('span');
  private readonly ring: SVGCircleElement;

  constructor(parent: HTMLElement) {
    this.container.className = 'tick-timer-container';
    this.container.setAttribute('aria-hidden','true');
    this.container.innerHTML = `
      <svg viewBox="0 0 40 40" fill="none">
        <circle cx="20" cy="20" r="16" stroke="currentColor" stroke-opacity=".25" stroke-width="2"/>
        <circle class="tick-timer-progress" cx="20" cy="20" r="16" pathLength="100"
          stroke-dasharray="100" stroke-dashoffset="100" transform="rotate(-90 20 20)"/>
      </svg>`;
    this.ring = this.container.querySelector('.tick-timer-progress')!;
    parent.append(this.container);
  }

  update(progress: number) {
    this.container.hidden = progress >= 1;
    this.ring.style.strokeDashoffset = String(100 * (1-progress));
  }

  destroy() { this.container.remove(); }
}
