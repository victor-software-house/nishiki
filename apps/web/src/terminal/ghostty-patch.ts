import type { CanvasRenderer, Terminal } from "ghostty-web";

/**
 * Isolated upstream-quirk bridge for `ghostty-web` 0.4.0 private surfaces
 * (`CanvasRenderer.measureFont`, `Terminal.selectionManager`, `Terminal.wasmTerm`,
 * and `Terminal.renderer`). Remove when upstream exposes public options for
 * DPR font measurement, `copyOnSelect: false`, SGR mouse passthrough, and
 * runtime theme updates.
 */

export interface RendererMetrics {
  readonly width: number;
  readonly height: number;
}

export function patchGhosttyFontMetrics(
  rendererClass: typeof CanvasRenderer,
  fallbackFont: string,
  fallbackSize: number,
): void {
  const proto: object = rendererClass.prototype;
  Reflect.set(proto, "measureFont", function measureFont(this: object) {
    const family: unknown = Reflect.get(this, "fontFamily");
    const size: unknown = Reflect.get(this, "fontSize");
    const fontFamily = typeof family === "string" ? family : fallbackFont;
    const fontSize = typeof size === "number" ? size : fallbackSize;
    const dpr = window.devicePixelRatio || 1;
    const ctx = document.createElement("canvas").getContext("2d");
    if (!ctx) {
      return { width: 7.2, height: 15, baseline: 12 };
    }
    ctx.font = `1000px ${fontFamily}`;
    const m = ctx.measureText("M");
    const scale = fontSize / 1000;
    const height =
      Math.round((m.fontBoundingBoxAscent + m.fontBoundingBoxDescent) * scale * dpr) / dpr;
    return {
      width: Math.round(m.width * scale * dpr) / dpr,
      height,
      baseline: height - Math.round(m.fontBoundingBoxDescent * scale * dpr) / dpr,
    };
  });
}

export function disableGhosttyAutoCopy(term: Terminal): void {
  const sm: unknown = Reflect.get(term, "selectionManager");
  if (typeof sm === "object" && sm !== null) {
    Reflect.set(sm, "copyToClipboard", async () => {});
  }
}

export function clearGhosttySelection(term: Terminal): void {
  const sm: unknown = Reflect.get(term, "selectionManager");
  if (typeof sm === "object" && sm !== null) {
    const fn: unknown = Reflect.get(sm, "clearSelection");
    if (typeof fn === "function") {
      Reflect.apply(fn, sm, []);
    }
  }
}

export function readGhosttySelection(term: Terminal): string {
  const sm: unknown = Reflect.get(term, "selectionManager");
  if (typeof sm === "object" && sm !== null) {
    const fn: unknown = Reflect.get(sm, "getSelection");
    if (typeof fn === "function") {
      const value: unknown = Reflect.apply(fn, sm, []);
      return typeof value === "string" ? value : "";
    }
  }
  return "";
}

export function readGhosttyFlag(
  term: Terminal,
  method: "isAlternateScreen" | "hasMouseTracking",
): boolean {
  const wasm: unknown = Reflect.get(term, "wasmTerm");
  if (typeof wasm === "object" && wasm !== null) {
    const fn: unknown = Reflect.get(wasm, method);
    if (typeof fn === "function") {
      return Boolean(Reflect.apply(fn, wasm, []));
    }
  }
  return false;
}

export function readGhosttyMetrics(term: Terminal): RendererMetrics {
  const renderer: unknown = Reflect.get(term, "renderer");
  if (typeof renderer === "object" && renderer !== null) {
    const fn: unknown = Reflect.get(renderer, "getMetrics");
    if (typeof fn === "function") {
      const result: unknown = Reflect.apply(fn, renderer, []);
      if (typeof result === "object" && result !== null) {
        const w: unknown = Reflect.get(result, "width");
        const h: unknown = Reflect.get(result, "height");
        if (typeof w === "number" && typeof h === "number") {
          return { width: w, height: h };
        }
      }
    }
  }
  return { width: 7.2, height: 15 };
}

export function updateGhosttyRendererTheme(term: Terminal, bg: string, fg: string): void {
  const nextTheme = {
    ...term.options.theme,
    background: bg,
    foreground: fg,
    cursor: "#f5b82e",
  };
  term.options.theme = nextTheme;
  const renderer: unknown = Reflect.get(term, "renderer");
  if (typeof renderer === "object" && renderer !== null) {
    const setThemeFn: unknown = Reflect.get(renderer, "setTheme");
    if (typeof setThemeFn === "function") {
      Reflect.apply(setThemeFn, renderer, [nextTheme]);
    }
  }
  // Recreate the underlying ghostty-vt wasmTerm so cell default bgColor/fgColor
  // match light and dark theme switches accurately.
  term.reset();
}
