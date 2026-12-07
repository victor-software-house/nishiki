import type { Glass } from "@/app/model";
import { stageLook } from "@/stage/look";

/** The blur, saturation and tint of each glass look. */
const GLASS_LOOKS: Record<
  Glass,
  { readonly blurPx: number; readonly saturate: number; readonly tint: number }
> = {
  frosted: { blurPx: 14, saturate: 1.15, tint: 0.3 },
  liquid: { blurPx: 6, saturate: 1.6, tint: 0.2 },
  clear: { blurPx: 2, saturate: 1.8, tint: 0.14 },
};

/** How far in from the edge the rim bends what lies behind the glass, in CSS pixels. */
const RIM_PX = 30;

/** How far the rim moves what lies behind it at the very edge, in CSS pixels. */
const SHIFT_PX = 22;

/** The displacement map's resolution, as a share of the element's size. */
const MAP_SCALE = 0.5;

const SVG_NS = "http://www.w3.org/2000/svg";

let defs: SVGDefsElement | null = null;
let nextId = 0;

/** Applies a glass look to every glass element on the page, and to the token lift. */
export function setGlass(glass: Glass): void {
  const look = GLASS_LOOKS[glass];
  const root = document.documentElement;
  root.dataset["glass"] = glass;
  root.style.setProperty("--glass-blur", `${look.blurPx}px`);
  root.style.setProperty("--glass-sat", String(look.saturate));
  root.style.setProperty("--glass-tint", String(look.tint));
  stageLook.setTint(look.tint);
}

function filterDefs(): SVGDefsElement {
  if (defs) {
    return defs;
  }
  const svg = document.createElementNS(SVG_NS, "svg");
  svg.setAttribute("aria-hidden", "true");
  svg.setAttribute("width", "0");
  svg.setAttribute("height", "0");
  svg.style.position = "absolute";
  defs = document.createElementNS(SVG_NS, "defs");
  svg.append(defs);
  document.body.append(svg);
  return defs;
}

/**
 * The rim's displacement map for a rounded box, as a PNG data URL.
 *
 * Red and green hold the inward normal, scaled by how close the pixel sits to the edge.
 * The middle of the box stays at the neutral grey, so it is not moved.
 */
function rimMap(width: number, height: number, radius: number): string {
  const w = Math.max(1, Math.round(width * MAP_SCALE));
  const h = Math.max(1, Math.round(height * MAP_SCALE));
  const canvas = document.createElement("canvas");
  canvas.width = w;
  canvas.height = h;
  const ctx = canvas.getContext("2d");
  if (!ctx) {
    return "";
  }
  const image = ctx.createImageData(w, h);
  const halfW = width / 2;
  const halfH = height / 2;
  const r = Math.min(radius, halfW, halfH);
  for (let y = 0; y < h; y++) {
    const py = (y + 0.5) / MAP_SCALE - halfH;
    const qy = Math.abs(py) - (halfH - r);
    for (let x = 0; x < w; x++) {
      const px = (x + 0.5) / MAP_SCALE - halfW;
      const qx = Math.abs(px) - (halfW - r);
      const ox = Math.max(qx, 0);
      const oy = Math.max(qy, 0);
      const corner = Math.hypot(ox, oy);
      const depth = r - corner - Math.min(Math.max(qx, qy), 0);
      let nx = 0;
      let ny = 0;
      if (depth < RIM_PX) {
        const strength = (1 - Math.max(0, depth) / RIM_PX) ** 2;
        if (corner > 0) {
          nx = (ox / corner) * Math.sign(px);
          ny = (oy / corner) * Math.sign(py);
        } else if (qx > qy) {
          nx = Math.sign(px);
        } else {
          ny = Math.sign(py);
        }
        nx *= -strength;
        ny *= -strength;
      }
      const i = (y * w + x) * 4;
      image.data[i] = Math.round(128 + nx * 127);
      image.data[i + 1] = Math.round(128 + ny * 127);
      image.data[i + 2] = 128;
      image.data[i + 3] = 255;
    }
  }
  ctx.putImageData(image, 0, 0);
  return canvas.toDataURL("image/png");
}

/** How long the window must keep one size before the rim map is drawn again, in milliseconds. */
const REDRAW_DELAY_MS = 120;

/**
 * Gives a glass window the liquid glass rim: what lies behind its edge bends inward, as through a thick lens.
 *
 * `el` is the window's lens layer, under the layer that blurs.
 * It takes `--lens`, an SVG filter sized to its box, and `data-lens`, which the liquid looks use.
 *
 * A browser that cannot apply an SVG filter in `backdrop-filter` drops only the lens.
 * The window keeps its blur.
 *
 * The map stretches during a resize and is drawn again once the size holds.
 * The returned function removes the filter.
 */
export function mountLens(el: HTMLElement): () => void {
  const id = `nk-lens-${nextId++}`;
  const filter = document.createElementNS(SVG_NS, "filter");
  filter.id = id;
  filter.setAttribute("filterUnits", "userSpaceOnUse");
  filter.setAttribute("color-interpolation-filters", "sRGB");
  const map = document.createElementNS(SVG_NS, "feImage");
  map.setAttribute("preserveAspectRatio", "none");
  map.setAttribute("result", "map");
  const shift = document.createElementNS(SVG_NS, "feDisplacementMap");
  shift.setAttribute("in", "SourceGraphic");
  shift.setAttribute("in2", "map");
  shift.setAttribute("scale", String(SHIFT_PX * 2));
  shift.setAttribute("xChannelSelector", "R");
  shift.setAttribute("yChannelSelector", "G");
  filter.append(map, shift);
  filterDefs().append(filter);

  let size = "";
  const draw = () => {
    const width = el.offsetWidth;
    const height = el.offsetHeight;
    const next = `${width}x${height}`;
    if (width === 0 || height === 0 || next === size) {
      return;
    }
    size = next;
    for (const node of [filter, map]) {
      node.setAttribute("x", "0");
      node.setAttribute("y", "0");
      node.setAttribute("width", String(width));
      node.setAttribute("height", String(height));
    }
    map.setAttribute(
      "href",
      rimMap(width, height, Number.parseFloat(getComputedStyle(el).borderTopLeftRadius) || 0),
    );
  };
  draw();
  let redraw: ReturnType<typeof setTimeout> | undefined;
  const watch = new ResizeObserver(() => {
    clearTimeout(redraw);
    redraw = setTimeout(draw, REDRAW_DELAY_MS);
  });
  watch.observe(el);
  el.style.setProperty("--lens", `url(#${id})`);
  el.dataset["lens"] = "";
  return () => {
    clearTimeout(redraw);
    watch.disconnect();
    filter.remove();
    el.style.removeProperty("--lens");
    delete el.dataset["lens"];
  };
}
