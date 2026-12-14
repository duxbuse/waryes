export type TacticalPictogram =
  | 'person' | 'tank' | 'plane' | 'helicopter' | 'armoredVehicle' | 'truck'
  | 'walker' | 'skimmer' | 'bike' | 'artillery' | 'launcher' | 'unknown';

export type TacticalRoleBadge = 'recon' | 'command' | 'antiAir' | 'indirectFire';

const SIZE = 96;
const BADGE_X = 88;
const BADGE_Y = 76;
const BADGE_RADIUS = 19;
const BADGE_ART_RADIUS = 24;
export const TACTICAL_ICON_ASPECT = (BADGE_X + BADGE_RADIUS + 2) / SIZE;

const INK = '#fff1d3';
const BACKGROUND = '#181714';

type Point = readonly [x: number, y: number];

function polygon(ctx: CanvasRenderingContext2D, first: Point, ...points: Point[]): void {
  ctx.beginPath();
  ctx.moveTo(...first);
  for (const point of points) ctx.lineTo(...point);
  ctx.closePath();
  ctx.fill();
}

function disk(ctx: CanvasRenderingContext2D, x: number, y: number, radius: number): void {
  ctx.beginPath();
  ctx.arc(x, y, radius, 0, Math.PI * 2);
  ctx.fill();
}

function rimmedDisk(ctx: CanvasRenderingContext2D, x: number, y: number, radius: number, teamColor: string): void {
  ctx.fillStyle = '#080706';
  disk(ctx, x, y, radius);
  ctx.fillStyle = teamColor;
  disk(ctx, x, y, radius - 2);
  ctx.fillStyle = BACKGROUND;
  disk(ctx, x, y, radius - 6);
}

function shield(ctx: CanvasRenderingContext2D, inset: number): void {
  polygon(ctx, [7 + inset, 5 + inset], [89 - inset, 5 + inset], [89 - inset, 64 - inset / 2],
    [73 - inset / 2, 82 - inset], [48, 94 - inset], [23 + inset / 2, 82 - inset], [7 + inset, 64 - inset / 2]);
}

function wheels(ctx: CanvasRenderingContext2D, axles: readonly number[], y: number, radius: number): void {
  ctx.fillStyle = INK;
  for (const x of axles) disk(ctx, x, y, radius);
  ctx.fillStyle = BACKGROUND;
  for (const x of axles) disk(ctx, x, y, radius * 0.42);
}

const pictograms: Record<TacticalPictogram, (ctx: CanvasRenderingContext2D) => void> = {
  person: ctx => {
    disk(ctx, 48, 25, 8.5);
    polygon(ctx, [39, 37], [57, 37], [66, 52], [59, 57], [55, 49], [57, 75], [50, 75],
      [48, 60], [46, 75], [39, 75], [41, 49], [37, 57], [30, 52]);
  },
  tank: ctx => {
    polygon(ctx, [27, 42], [38, 42], [42, 33], [57, 33], [63, 39], [78, 39], [78, 45], [62, 45], [68, 51], [27, 51]);
    polygon(ctx, [23, 54], [71, 54], [76, 62], [70, 68], [25, 68], [19, 61]);
    ctx.fillStyle = BACKGROUND;
    polygon(ctx, [26, 58.5], [68, 58.5], [71, 61], [68, 63.5], [26, 63.5], [23, 61]);
  },
  plane: ctx => {
    polygon(ctx, [48, 15], [53, 25], [54, 39], [75, 55], [75, 62], [54, 54], [53, 67], [61, 74], [61, 79],
      [48, 75], [35, 79], [35, 74], [43, 67], [42, 54], [21, 62], [21, 55], [42, 39], [43, 25]);
    ctx.fillStyle = BACKGROUND;
    polygon(ctx, [46, 29], [50, 29], [51, 37], [45, 37]);
  },
  helicopter: ctx => {
    ctx.fillRect(26, 26, 45, 5);
    ctx.fillRect(46, 28, 6, 10);
    polygon(ctx, [22, 34], [28, 40], [39, 45], [47, 38], [62, 38], [74, 46], [77, 57], [67, 62],
      [46, 62], [39, 55], [26, 50], [19, 50], [19, 35]);
    ctx.fillRect(46, 62, 5, 7);
    ctx.fillRect(65, 61, 5, 8);
    ctx.fillRect(40, 69, 35, 4);
    ctx.fillStyle = BACKGROUND;
    polygon(ctx, [59, 42], [64, 43], [71, 49], [71, 53], [58, 52]);
  },
  armoredVehicle: ctx => {
    polygon(ctx, [19, 46], [28, 39], [39, 39], [44, 33], [56, 33], [59, 39], [67, 39], [77, 50], [73, 57], [20, 57]);
    ctx.fillStyle = BACKGROUND;
    polygon(ctx, [59, 43], [65, 43], [71, 49], [60, 49]);
    wheels(ctx, [31, 48, 65], 61, 8);
  },
  truck: ctx => {
    polygon(ctx, [20, 36], [48, 36], [48, 55], [52, 55], [52, 42], [66, 42], [75, 51], [75, 63], [20, 63]);
    ctx.fillStyle = BACKGROUND;
    polygon(ctx, [57, 46], [64, 46], [70, 52], [57, 52]);
    ctx.fillRect(23, 55, 25, 3);
    wheels(ctx, [31, 65], 63, 8.5);
  },
  walker: ctx => {
    polygon(ctx, [32, 27], [63, 27], [72, 36], [71, 49], [59, 54], [37, 54], [25, 49], [24, 36]);
    polygon(ctx, [35, 50], [46, 50], [40, 62], [44, 73], [25, 73], [25, 68], [33, 65], [30, 59]);
    polygon(ctx, [50, 50], [61, 50], [66, 59], [63, 65], [71, 68], [71, 73], [52, 73], [56, 62]);
    ctx.fillStyle = BACKGROUND;
    polygon(ctx, [39, 34], [57, 34], [61, 42], [35, 42]);
  },
  skimmer: ctx => {
    polygon(ctx, [19, 49], [31, 44], [42, 34], [55, 34], [66, 45], [78, 49], [69, 56], [28, 56]);
    ctx.fillRect(30, 61, 36, 5);
    ctx.fillStyle = BACKGROUND;
    polygon(ctx, [44, 38], [54, 38], [61, 45], [39, 45]);
  },
  bike: ctx => {
    wheels(ctx, [30, 66], 60, 11);
    ctx.fillStyle = INK;
    disk(ctx, 47, 34, 6);
    polygon(ctx, [41, 41], [49, 41], [52, 46], [59, 42], [65, 42], [65, 48], [62, 48], [70, 59], [64, 62],
      [55, 50], [53, 60], [30, 63], [28, 58], [42, 55], [37, 50]);
  },
  artillery: ctx => {
    polygon(ctx, [38, 51], [64, 22], [72, 27], [50, 55], [67, 60], [67, 65], [21, 65], [21, 60]);
    wheels(ctx, [44], 61, 10);
  },
  launcher: ctx => {
    polygon(ctx, [23, 38], [66, 25], [74, 44], [29, 57]);
    polygon(ctx, [33, 60], [43, 55], [53, 55], [61, 60], [69, 63], [69, 70], [27, 70], [27, 63]);
    ctx.fillStyle = BACKGROUND;
    polygon(ctx, [26, 45], [69, 32], [71, 37], [27, 50]);
  },
  unknown: ctx => {
    polygon(ctx, [35, 30], [43, 25], [54, 25], [62, 32], [62, 43], [51, 53], [51, 59],
      [43, 59], [43, 49], [54, 39], [54, 35], [51, 33], [44, 33], [40, 36]);
    disk(ctx, 47, 69, 4.5);
  },
};

const roleBadges: Record<TacticalRoleBadge, (ctx: CanvasRenderingContext2D) => void> = {
  recon: ctx => {
    polygon(ctx, [11, 15], [18, 15], [21, 21], [27, 21], [30, 15], [37, 15], [41, 28], [7, 28]);
    disk(ctx, 15.5, 28, 8.5);
    disk(ctx, 32.5, 28, 8.5);
    ctx.fillStyle = BACKGROUND;
    disk(ctx, 15.5, 28, 4.25);
    disk(ctx, 32.5, 28, 4.25);
  },
  command: ctx => {
    polygon(ctx, [24, 7.5], [28.5, 18], [40, 19], [31.5, 27], [34, 38],
      [24, 32.5], [14, 38], [16.5, 27], [8, 19], [19.5, 18]);
  },
  antiAir: ctx => {
    polygon(ctx, [24, 9], [37, 23], [29, 23], [29, 31], [19, 31], [19, 23], [11, 23]);
    ctx.fillRect(13, 34, 22, 4.5);
  },
  indirectFire: ctx => {
    ctx.strokeStyle = INK;
    ctx.lineWidth = 5.5;
    ctx.beginPath();
    ctx.arc(23, 27, 11, Math.PI, Math.PI * 2);
    ctx.stroke();
    disk(ctx, 12, 28, 3.3);
    polygon(ctx, [26.5, 25], [41, 25], [33.75, 37]);
  },
};

export function drawTacticalIcon(
  ctx: CanvasRenderingContext2D,
  icon: { pictogram: TacticalPictogram; badge?: TacticalRoleBadge },
  teamColor: string,
): void {
  ctx.clearRect(0, 0, ctx.canvas.width, ctx.canvas.height);
  ctx.save();
  const scale = ctx.canvas.height / SIZE;
  ctx.scale(scale, scale);

  ctx.fillStyle = '#080706';
  shield(ctx, 0);
  ctx.fillStyle = teamColor;
  shield(ctx, 2.5);
  ctx.fillStyle = BACKGROUND;
  shield(ctx, 7);
  ctx.fillStyle = INK;
  pictograms[icon.pictogram](ctx);

  if (icon.badge) {
    ctx.translate(BADGE_X - BADGE_RADIUS, BADGE_Y - BADGE_RADIUS);
    const badgeScale = BADGE_RADIUS / BADGE_ART_RADIUS;
    ctx.scale(badgeScale, badgeScale);
    rimmedDisk(ctx, BADGE_ART_RADIUS, BADGE_ART_RADIUS, BADGE_ART_RADIUS, teamColor);
    ctx.fillStyle = INK;
    roleBadges[icon.badge](ctx);
  }
  ctx.restore();
}
