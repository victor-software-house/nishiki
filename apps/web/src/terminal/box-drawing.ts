/**
 * Pixel-aligned Canvas 2D renderer for Unicode Box Drawing characters (`U+2500..U+257F`).
 *
 * Font glyphs at generous terminal line-heights (e.g. `1.42`) leave vertical gaps
 * between rows in `tree` and `ctl-core` tables. Painting box-drawing characters
 * directly to the exact `[x, x + w] × [y, y + h]` cell bounds makes every branch,
 * dashed divider (`┆`), and double header rule (`╞═╪═╡`) join seamlessly.
 */

const Weight = {
  None: 0,
  Light: 1,
  Heavy: 2,
  Double: 3,
} as const;

type WeightValue = (typeof Weight)[keyof typeof Weight];

export type BoxDrawingContext = Pick<
  CanvasRenderingContext2D,
  | "fillStyle"
  | "strokeStyle"
  | "lineWidth"
  | "fillRect"
  | "save"
  | "restore"
  | "beginPath"
  | "moveTo"
  | "arcTo"
  | "lineTo"
  | "stroke"
>;

interface Arms {
  readonly up: WeightValue;
  readonly down: WeightValue;
  readonly left: WeightValue;
  readonly right: WeightValue;
}

const ARMS: ReadonlyMap<number, Arms> = new Map<number, Arms>([
  // Light lines, corners, tees, cross
  [0x25_00, { up: Weight.None, down: Weight.None, left: Weight.Light, right: Weight.Light }],
  [0x25_02, { up: Weight.Light, down: Weight.Light, left: Weight.None, right: Weight.None }],
  [0x25_0c, { up: Weight.None, down: Weight.Light, left: Weight.None, right: Weight.Light }],
  [0x25_10, { up: Weight.None, down: Weight.Light, left: Weight.Light, right: Weight.None }],
  [0x25_14, { up: Weight.Light, down: Weight.None, left: Weight.None, right: Weight.Light }],
  [0x25_18, { up: Weight.Light, down: Weight.None, left: Weight.Light, right: Weight.None }],
  [0x25_1c, { up: Weight.Light, down: Weight.Light, left: Weight.None, right: Weight.Light }],
  [0x25_24, { up: Weight.Light, down: Weight.Light, left: Weight.Light, right: Weight.None }],
  [0x25_2c, { up: Weight.None, down: Weight.Light, left: Weight.Light, right: Weight.Light }],
  [0x25_34, { up: Weight.Light, down: Weight.None, left: Weight.Light, right: Weight.Light }],
  [0x25_3c, { up: Weight.Light, down: Weight.Light, left: Weight.Light, right: Weight.Light }],

  // Heavy lines, corners, tees, cross
  [0x25_01, { up: Weight.None, down: Weight.None, left: Weight.Heavy, right: Weight.Heavy }],
  [0x25_03, { up: Weight.Heavy, down: Weight.Heavy, left: Weight.None, right: Weight.None }],
  [0x25_0f, { up: Weight.None, down: Weight.Heavy, left: Weight.None, right: Weight.Heavy }],
  [0x25_13, { up: Weight.None, down: Weight.Heavy, left: Weight.Heavy, right: Weight.None }],
  [0x25_17, { up: Weight.Heavy, down: Weight.None, left: Weight.None, right: Weight.Heavy }],
  [0x25_1b, { up: Weight.Heavy, down: Weight.None, left: Weight.Heavy, right: Weight.None }],
  [0x25_23, { up: Weight.Heavy, down: Weight.Heavy, left: Weight.None, right: Weight.Heavy }],
  [0x25_2b, { up: Weight.Heavy, down: Weight.Heavy, left: Weight.Heavy, right: Weight.None }],
  [0x25_33, { up: Weight.None, down: Weight.Heavy, left: Weight.Heavy, right: Weight.Heavy }],
  [0x25_3b, { up: Weight.Heavy, down: Weight.None, left: Weight.Heavy, right: Weight.Heavy }],
  [0x25_4b, { up: Weight.Heavy, down: Weight.Heavy, left: Weight.Heavy, right: Weight.Heavy }],

  // Double lines & single/double joins (ctl-core table header rules)
  [0x25_50, { up: Weight.None, down: Weight.None, left: Weight.Double, right: Weight.Double }],
  [0x25_51, { up: Weight.Double, down: Weight.Double, left: Weight.None, right: Weight.None }],
  [0x25_52, { up: Weight.None, down: Weight.Light, left: Weight.None, right: Weight.Double }],
  [0x25_53, { up: Weight.None, down: Weight.Double, left: Weight.None, right: Weight.Light }],
  [0x25_54, { up: Weight.None, down: Weight.Double, left: Weight.None, right: Weight.Double }],
  [0x25_55, { up: Weight.None, down: Weight.Light, left: Weight.Double, right: Weight.None }],
  [0x25_56, { up: Weight.None, down: Weight.Double, left: Weight.Light, right: Weight.None }],
  [0x25_57, { up: Weight.None, down: Weight.Double, left: Weight.Double, right: Weight.None }],
  [0x25_58, { up: Weight.Light, down: Weight.None, left: Weight.None, right: Weight.Double }],
  [0x25_59, { up: Weight.Double, down: Weight.None, left: Weight.None, right: Weight.Light }],
  [0x25_5a, { up: Weight.Double, down: Weight.None, left: Weight.None, right: Weight.Double }],
  [0x25_5b, { up: Weight.Light, down: Weight.None, left: Weight.Double, right: Weight.None }],
  [0x25_5c, { up: Weight.Double, down: Weight.None, left: Weight.Light, right: Weight.None }],
  [0x25_5d, { up: Weight.Double, down: Weight.None, left: Weight.Double, right: Weight.None }],
  [0x25_5e, { up: Weight.Light, down: Weight.Light, left: Weight.None, right: Weight.Double }],
  [0x25_5f, { up: Weight.Double, down: Weight.Double, left: Weight.None, right: Weight.Light }],
  [0x25_60, { up: Weight.Double, down: Weight.Double, left: Weight.None, right: Weight.Double }],
  [0x25_61, { up: Weight.Light, down: Weight.Light, left: Weight.Double, right: Weight.None }],
  [0x25_62, { up: Weight.Double, down: Weight.Double, left: Weight.Light, right: Weight.None }],
  [0x25_63, { up: Weight.Double, down: Weight.Double, left: Weight.Double, right: Weight.None }],
  [0x25_64, { up: Weight.None, down: Weight.Light, left: Weight.Double, right: Weight.Double }],
  [0x25_65, { up: Weight.None, down: Weight.Double, left: Weight.Light, right: Weight.Light }],
  [0x25_66, { up: Weight.None, down: Weight.Double, left: Weight.Double, right: Weight.Double }],
  [0x25_67, { up: Weight.Light, down: Weight.None, left: Weight.Double, right: Weight.Double }],
  [0x25_68, { up: Weight.Double, down: Weight.None, left: Weight.Light, right: Weight.Light }],
  [0x25_69, { up: Weight.Double, down: Weight.None, left: Weight.Double, right: Weight.Double }],
  [0x25_6a, { up: Weight.Light, down: Weight.Light, left: Weight.Double, right: Weight.Double }],
  [0x25_6b, { up: Weight.Double, down: Weight.Double, left: Weight.Light, right: Weight.Light }],
  [0x25_6c, { up: Weight.Double, down: Weight.Double, left: Weight.Double, right: Weight.Double }],

  // Half-cell lines
  [0x25_74, { up: Weight.None, down: Weight.None, left: Weight.Light, right: Weight.None }],
  [0x25_75, { up: Weight.Light, down: Weight.None, left: Weight.None, right: Weight.None }],
  [0x25_76, { up: Weight.None, down: Weight.None, left: Weight.None, right: Weight.Light }],
  [0x25_77, { up: Weight.None, down: Weight.Light, left: Weight.None, right: Weight.None }],
  [0x25_78, { up: Weight.None, down: Weight.None, left: Weight.Heavy, right: Weight.None }],
  [0x25_79, { up: Weight.Heavy, down: Weight.None, left: Weight.None, right: Weight.None }],
  [0x25_7a, { up: Weight.None, down: Weight.None, left: Weight.None, right: Weight.Heavy }],
  [0x25_7b, { up: Weight.None, down: Weight.Heavy, left: Weight.None, right: Weight.None }],
]);

interface DashSpec {
  readonly vertical: boolean;
  readonly count: number;
  readonly heavy: boolean;
}

const DASHES: ReadonlyMap<number, DashSpec> = new Map<number, DashSpec>([
  [0x25_04, { vertical: false, count: 3, heavy: false }],
  [0x25_05, { vertical: false, count: 3, heavy: true }],
  [0x25_06, { vertical: true, count: 3, heavy: false }],
  [0x25_07, { vertical: true, count: 3, heavy: true }],
  [0x25_08, { vertical: false, count: 4, heavy: false }],
  [0x25_09, { vertical: false, count: 4, heavy: true }],
  [0x25_0a, { vertical: true, count: 4, heavy: false }],
  [0x25_0b, { vertical: true, count: 4, heavy: true }],
  [0x25_4c, { vertical: false, count: 2, heavy: false }],
  [0x25_4d, { vertical: false, count: 2, heavy: true }],
  [0x25_4e, { vertical: true, count: 2, heavy: false }],
  [0x25_4f, { vertical: true, count: 2, heavy: true }],
]);

function strokePx(weight: WeightValue, light: number, heavy: number): number {
  return weight === Weight.Heavy ? heavy : light;
}

function drawRoundedCorner(
  ctx: BoxDrawingContext,
  cp: number,
  x: number,
  y: number,
  w: number,
  h: number,
  light: number,
): void {
  const cx = Math.round(x + (w - light) * 0.5) + light * 0.5;
  const cy = Math.round(y + (h - light) * 0.5) + light * 0.5;
  const radius = Math.min(w, h) * 0.45;
  ctx.save();
  ctx.strokeStyle = ctx.fillStyle;
  ctx.lineWidth = light;
  ctx.beginPath();
  if (cp === 0x25_6d) {
    ctx.moveTo(x + w, cy);
    ctx.arcTo(cx, cy, cx, y + h, radius);
    ctx.lineTo(cx, y + h);
  } else if (cp === 0x25_6e) {
    ctx.moveTo(x, cy);
    ctx.arcTo(cx, cy, cx, y + h, radius);
    ctx.lineTo(cx, y + h);
  } else if (cp === 0x25_6f) {
    ctx.moveTo(x, cy);
    ctx.arcTo(cx, cy, cx, y, radius);
    ctx.lineTo(cx, y);
  } else {
    ctx.moveTo(x + w, cy);
    ctx.arcTo(cx, cy, cx, y, radius);
    ctx.lineTo(cx, y);
  }
  ctx.stroke();
  ctx.restore();
}

function drawDashed(
  ctx: BoxDrawingContext,
  spec: DashSpec,
  x: number,
  y: number,
  w: number,
  h: number,
  light: number,
  heavy: number,
): void {
  const thick = spec.heavy ? heavy : light;
  if (spec.vertical) {
    const cx = Math.round(x + (w - thick) * 0.5);
    const step = h / spec.count;
    const seg = Math.max(1, Math.floor(step * 0.6));
    const pad = Math.floor((step - seg) * 0.5);
    for (let i = 0; i < spec.count; i += 1) {
      ctx.fillRect(cx, Math.round(y + i * step + pad), thick, seg);
    }
  } else {
    const cy = Math.round(y + (h - thick) * 0.5);
    const step = w / spec.count;
    const seg = Math.max(1, Math.floor(step * 0.6));
    const pad = Math.floor((step - seg) * 0.5);
    for (let i = 0; i < spec.count; i += 1) {
      ctx.fillRect(Math.round(x + i * step + pad), cy, seg, thick);
    }
  }
}

/**
 * Draws a box-drawing character at exact cell bounds using `ctx.fillStyle`.
 * Returns `true` if `cp` was drawn, `false` to fall back to `ctx.fillText`.
 */
export function drawBoxDrawing(
  ctx: BoxDrawingContext,
  cp: number,
  x: number,
  y: number,
  w: number,
  h: number,
): boolean {
  if (cp < 0x25_00 || cp > 0x25_7f) {
    return false;
  }
  const light = Math.max(1, Math.round(w / 8));
  const heavy = Math.max(2, light * 2);

  if (cp >= 0x25_6d && cp <= 0x25_70) {
    drawRoundedCorner(ctx, cp, x, y, w, h, light);
    return true;
  }

  const dash = DASHES.get(cp);
  if (dash !== undefined) {
    drawDashed(ctx, dash, x, y, w, h, light, heavy);
    return true;
  }

  const arms = ARMS.get(cp);
  if (arms === undefined) {
    return false;
  }

  const x0 = Math.floor(x);
  const x1 = Math.ceil(x + w);
  const y0 = Math.floor(y);
  const y1 = Math.ceil(y + h);

  const midX = Math.round(x + (w - light) * 0.5);
  const midY = Math.round(y + (h - light) * 0.5);
  const gap = Math.max(2, light + 1);
  const doubleLeftX = midX - Math.floor(gap * 0.5);
  const doubleRightX = doubleLeftX + gap;
  const doubleTopY = midY - Math.floor(gap * 0.5);
  const doubleBottomY = doubleTopY + gap;

  const hasDoubleH = arms.left === Weight.Double || arms.right === Weight.Double;
  const hasDoubleV = arms.up === Weight.Double || arms.down === Weight.Double;
  const vThick = strokePx(
    arms.up === Weight.Heavy || arms.down === Weight.Heavy ? Weight.Heavy : Weight.Light,
    light,
    heavy,
  );
  const hThick = strokePx(
    arms.left === Weight.Heavy || arms.right === Weight.Heavy ? Weight.Heavy : Weight.Light,
    light,
    heavy,
  );
  const vx = Math.round(x + (w - vThick) * 0.5);
  const hy = Math.round(y + (h - hThick) * 0.5);

  const vJoinTop = hasDoubleH ? doubleTopY : hy;
  const vJoinBottom = hasDoubleH ? doubleBottomY + light : hy + hThick;
  const hJoinLeft = hasDoubleV ? doubleLeftX : vx;
  const hJoinRight = hasDoubleV ? doubleRightX + light : vx + vThick;

  // Vertical arms
  if (arms.up === Weight.Double) {
    const endOuter =
      arms.down === Weight.Double ? y1 : hasDoubleH ? doubleBottomY + light : hy + hThick;
    const endInner =
      arms.down === Weight.Double ? y1 : hasDoubleH ? doubleTopY + light : hy + hThick;
    ctx.fillRect(
      doubleLeftX,
      y0,
      light,
      (arms.right !== Weight.None && arms.left === Weight.None ? endOuter : endInner) - y0,
    );
    ctx.fillRect(
      doubleRightX,
      y0,
      light,
      (arms.left !== Weight.None && arms.right === Weight.None ? endOuter : endInner) - y0,
    );
  } else if (arms.up !== Weight.None) {
    const t = strokePx(arms.up, light, heavy);
    const lx = Math.round(x + (w - t) * 0.5);
    const end = arms.down === arms.up ? y1 : vJoinBottom;
    ctx.fillRect(lx, y0, t, end - y0);
  }

  if (arms.down === Weight.Double && arms.up !== Weight.Double) {
    const startOuter = hasDoubleH ? doubleTopY : hy;
    const startInner = hasDoubleH ? doubleBottomY : hy;
    const leftStart =
      arms.right !== Weight.None && arms.left === Weight.None ? startOuter : startInner;
    const rightStart =
      arms.left !== Weight.None && arms.right === Weight.None ? startOuter : startInner;
    ctx.fillRect(doubleLeftX, leftStart, light, y1 - leftStart);
    ctx.fillRect(doubleRightX, rightStart, light, y1 - rightStart);
  } else if (arms.down !== Weight.None && arms.down !== arms.up) {
    const t = strokePx(arms.down, light, heavy);
    const lx = Math.round(x + (w - t) * 0.5);
    ctx.fillRect(lx, vJoinTop, t, y1 - vJoinTop);
  }

  // Horizontal arms
  if (arms.left === Weight.Double) {
    const endOuter =
      arms.right === Weight.Double ? x1 : hasDoubleV ? doubleRightX + light : vx + vThick;
    const endInner =
      arms.right === Weight.Double ? x1 : hasDoubleV ? doubleLeftX + light : vx + vThick;
    const topEnd = arms.down !== Weight.None && arms.up === Weight.None ? endOuter : endInner;
    const botEnd = arms.up !== Weight.None && arms.down === Weight.None ? endOuter : endInner;
    ctx.fillRect(x0, doubleTopY, topEnd - x0, light);
    ctx.fillRect(x0, doubleBottomY, botEnd - x0, light);
  } else if (arms.left !== Weight.None) {
    const t = strokePx(arms.left, light, heavy);
    const ly = Math.round(y + (h - t) * 0.5);
    const end = arms.right === arms.left ? x1 : hJoinRight;
    ctx.fillRect(x0, ly, end - x0, t);
  }

  if (arms.right === Weight.Double && arms.left !== Weight.Double) {
    const startOuter = hasDoubleV ? doubleLeftX : vx;
    const startInner = hasDoubleV ? doubleRightX : vx;
    const topStart = arms.down !== Weight.None && arms.up === Weight.None ? startOuter : startInner;
    const botStart = arms.up !== Weight.None && arms.down === Weight.None ? startOuter : startInner;
    ctx.fillRect(topStart, doubleTopY, x1 - topStart, light);
    ctx.fillRect(botStart, doubleBottomY, x1 - botStart, light);
  } else if (arms.right !== Weight.None && arms.right !== arms.left) {
    const t = strokePx(arms.right, light, heavy);
    const ly = Math.round(y + (h - t) * 0.5);
    ctx.fillRect(hJoinLeft, ly, x1 - hJoinLeft, t);
  }

  return true;
}
