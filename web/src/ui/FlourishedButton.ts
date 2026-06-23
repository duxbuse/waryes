export interface FlourishedButtonLabelOptions {
  flourishClassName?: string;
  flourishGlyph?: string;
}

function createFlourishSpan(className: string, glyph: string): HTMLSpanElement {
  const flourish = document.createElement('span');
  flourish.className = className;
  flourish.textContent = glyph;
  return flourish;
}

export function setFlourishedButtonLabel(
  button: HTMLButtonElement,
  label: string,
  options: FlourishedButtonLabelOptions = {},
): void {
  const flourishClassName = options.flourishClassName ?? 'btn-flourish';
  const flourishGlyph = options.flourishGlyph ?? '\u2726';

  button.replaceChildren(
    createFlourishSpan(flourishClassName, flourishGlyph),
    document.createTextNode(` ${label} `),
    createFlourishSpan(flourishClassName, flourishGlyph),
  );
}
