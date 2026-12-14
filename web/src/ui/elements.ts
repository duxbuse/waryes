interface ElementOptions {
  className?: string;
  id?: string;
  text?: string;
  title?: string;
  attrs?: Record<string, string>;
  dataset?: Record<string, string>;
  style?: Partial<CSSStyleDeclaration>;
}

/** Text, including player and deck names, is always added as a text node. */
export function createEl<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  { text, attrs, dataset, style, ...properties }: ElementOptions = {},
  children: (Node | string)[] = [],
): HTMLElementTagNameMap[K] {
  const element = document.createElement(tag);
  Object.assign(element, properties);
  if (text !== undefined) element.textContent = text;
  if (attrs) for (const [key, value] of Object.entries(attrs)) element.setAttribute(key, value);
  if (dataset) Object.assign(element.dataset, dataset);
  if (style) Object.assign(element.style, style);
  element.append(...children);
  return element;
}

export function div(className: string, ...children: (Node | string)[]) {
  return createEl('div', { className }, children);
}

export function panelCorners() {
  return ['tl', 'tr', 'bl', 'br'].map(corner => div('corner-flourish ' + corner, div('diamond')));
}

export function divider(symbols: string[], className = 'gothic-divider') {
  return div(className, div('line'), ...symbols.map(text => createEl('span', { className: 'sym', text })), div('line'));
}
