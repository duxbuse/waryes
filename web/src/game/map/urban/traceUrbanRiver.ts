import type { UrbanRiver } from '@shared/data/types';

export function traceUrbanRiver(
  ctx: Pick<CanvasRenderingContext2D, 'beginPath' | 'moveTo' | 'lineTo' | 'closePath'>,
  river: UrbanRiver,
  screenX: (x: number) => number,
  screenZ: (z: number) => number,
): void {
  const { sections } = river;
  ctx.beginPath();
  const first = sections[0];
  if (!first) return;
  ctx.moveTo(screenX(first.x), screenZ(first.north));
  for (let index = 1; index < sections.length; index++) {
    const { x, north } = sections[index]!;
    ctx.lineTo(screenX(x), screenZ(north));
  }
  for (let index = sections.length - 1; index >= 0; index--) {
    const { x, south } = sections[index]!;
    ctx.lineTo(screenX(x), screenZ(south));
  }
  ctx.closePath();
}
