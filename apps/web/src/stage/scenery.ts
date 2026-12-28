import { join } from "@/engine/loop";
import type { ThemeEntry } from "@/engine/protocol";
import type { Sparks } from "@/engine/sparks";
import { FRAGMENT, LIGHTS, VERTEX } from "@/stage/scene.glsl";
import type { SceneName } from "@/state";
import { $, calm } from "@/ui/dom";

interface Place {
  readonly name: SceneName;
  readonly label: string;
  /** Turned over, so the ground rises on the side of the heading. */
  readonly flip: boolean;
  /** How bright the ground and the air are by day, and how much firelight the ground gives back. */
  readonly rock: readonly [number, number, number];
  /** Where the ground begins, as `[x, y]` shares of the picture as it is shown. */
  readonly ground: ReadonlyArray<readonly [number, number]>;
}
export const SCENES: ReadonlyArray<Place> = [
  {
    name: "coast",
    label: "North coast",
    flip: true,
    rock: [0.62, 0.76, 1],
    ground: [
      [0, 0.69],
      [0.15, 0.694],
      [0.26, 0.7],
      [0.35, 0.735],
      [0.4, 0.75],
      [0.525, 0.81],
      [0.565, 0.878],
      [0.675, 0.863],
      [0.8, 0.87],
      [0.855, 0.874],
      [0.94, 0.95],
      [1, 1],
    ],
  },
  {
    name: "ridge",
    label: "Pine ridge",
    flip: false,
    rock: [0.5, 0.74, 1],
    ground: [
      [0, 0.78],
      [0.085, 0.84],
      [0.17, 0.87],
      [0.25, 0.96],
      [0.31, 1],
      [1, 1.1],
    ],
  },
  {
    name: "dunes",
    label: "Dunes",
    flip: false,
    rock: [0.6, 0.84, 0.3],
    ground: [
      [0, 0.61],
      [0.26, 0.72],
      [0.52, 0.78],
      [1, 0.81],
    ],
  },
  {
    name: "summit",
    label: "High ridge",
    flip: false,
    rock: [0.55, 0.8, 0.8],
    ground: [
      [0, 0.61],
      [0.1, 0.72],
      [0.2, 0.77],
      [0.34, 0.81],
      [0.39, 0.86],
      [0.42, 0.92],
      [0.52, 0.96],
      [0.69, 1],
      [1, 1.1],
    ],
  },
];

/** The torch's colour on each night theme. The rest take their own warmest swatch. */
const TORCH: Readonly<Record<string, string>> = {
  "github-dark-default": "#ffb454",
  monokai: "#ffc04d",
  vesper: "#ffc799",
  "rose-pine": "#f6c177",
  nord: "#f0c987",
  "tokyo-night": "#ffb866",
  "catppuccin-mocha": "#fabd87",
};
const AMBER = "#ffb454";
/** By day the same fire reads as copper. */
const COPPER = "#b0480a";

const channels = (hex: string): readonly [number, number, number] => [
  Number.parseInt(hex.slice(1, 3), 16),
  Number.parseInt(hex.slice(3, 5), 16),
  Number.parseInt(hex.slice(5, 7), 16),
];

export function torchOf(theme: ThemeEntry): string {
  if (theme.scheme === "light") {
    return COPPER;
  }
  const known = TORCH[theme.name];
  if (known !== undefined && known !== "") {
    return known;
  }
  let best = AMBER;
  let chroma = 70;
  for (const hex of theme.swatches) {
    const [r, g, b] = channels(hex);
    const spread = Math.max(r, g, b) - Math.min(r, g, b);
    const hue = r >= g && g > b ? (60 * (g - b)) / Math.max(1, r - b) : -1;
    if (hue >= 22 && hue <= 58 && r > 190 && spread > chroma) {
      best = hex;
      chroma = spread;
    }
  }
  return best;
}

export const picture = (scene: SceneName, scheme: string, size: "" | "-tall" | "-thumb" = "") =>
  `./scenes/${scene}-${scheme === "light" ? "day" : "night"}${size}.webp`;

interface Loaded {
  readonly place: Place;
  readonly night: WebGLTexture;
  readonly day: WebGLTexture;
  readonly width: number;
  readonly height: number;
}
const HOUR_S = 1;
/** Seconds the glass takes for the same turn, with the text on it. */
const GLASS_S = 0.34;
const TURN_S = 0.9;
const MAX_DPR = 1.5;
const ease = (t: number) => t * t * (3 - 2 * t);

/** The page's ground: one canvas behind everything, drawn in the same frame as the sparks that light it. */
export class Scenery {
  private readonly canvas = $<HTMLCanvasElement>(".scenery");
  private still: HTMLElement = this.canvas;
  private readonly gl = this.canvas.getContext("webgl2", {
    alpha: false,
    antialias: false,
    powerPreference: "high-performance",
  });
  private readonly spots = new Map<string, WebGLUniformLocation | null>();
  private readonly pictures = new Map<string, Promise<Loaded>>();
  private program: WebGLProgram | null = null;
  private now: Loaded | null = null;
  private next: Loaded | null = null;
  private turn = 0;
  private hour = 0;
  private inner = 0;
  private toHour = 0;
  private asked = "";
  private shown: readonly [SceneName, string] | null = null;
  private time = 0;
  private px = 1;
  private detail = 1;
  private pace = 0.012;
  private watched = 0;
  private tried = 0;
  private settled = false;
  private pane: readonly [number, number, number, number, number] = [0, 0, 0, 0, 0];
  private ground: readonly [number, number, number] = [13, 17, 23];
  private groundTo: readonly [number, number, number] = [13, 17, 23];
  private fire: readonly [number, number, number] = [1, 0.6, 0.25];
  private readonly sparks: Sparks;
  readonly wake = join((_, dt) => this.frame(dt));

  constructor(sparks: Sparks) {
    this.sparks = sparks;
    const { gl } = this;
    if (!gl) {
      document.documentElement.dataset["plain"] = "";
      return;
    }
    // A lost context takes every picture with it. The photograph alone stands in until the next visit.
    this.canvas.addEventListener("webglcontextlost", () => {
      this.program = null;
      document.documentElement.dataset["plain"] = "";
      // The browser paints a lost canvas white, so an ordinary element takes its place.
      this.still = document.createElement("div");
      this.still.className = "scenery";
      this.canvas.replaceWith(this.still);
      this.hang();
    });
    const program = gl.createProgram();
    for (const [kind, source] of [
      [gl.VERTEX_SHADER, VERTEX],
      [gl.FRAGMENT_SHADER, FRAGMENT],
    ] as const) {
      const shader = gl.createShader(kind);
      if (!shader) {
        document.documentElement.dataset["plain"] = "";
        return;
      }
      gl.shaderSource(shader, source);
      gl.compileShader(shader);
      gl.attachShader(program, shader);
    }
    gl.linkProgram(program);
    if (gl.getProgramParameter(program, gl.LINK_STATUS) !== true) {
      document.documentElement.dataset["plain"] = "";
      return;
    }
    this.program = program;
    gl.useProgram(program);
    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
    gl.enableVertexAttribArray(0);
    gl.bindAttribLocation(program, 0, "at");
    gl.vertexAttribPointer(gl.getAttribLocation(program, "at"), 2, gl.FLOAT, false, 0, 0);
    ["nightA", "dayA", "nightB", "dayB"].forEach((name, unit) =>
      gl.uniform1i(this.spot(name), unit),
    );
    sparks.ground = (x) => this.groundAt(x);
  }

  private spot(name: string): WebGLUniformLocation | null {
    let at = this.spots.get(name);
    if (at === undefined) {
      if (!this.gl || !this.program) {
        return null;
      }
      at = this.gl.getUniformLocation(this.program, name);
      this.spots.set(name, at);
    }
    return at;
  }

  private async texture(
    url: string,
  ): Promise<{ texture: WebGLTexture; width: number; height: number }> {
    const { gl } = this;
    if (!gl) {
      throw new Error("Missing WebGL2 context");
    }
    const image = new Image();
    image.src = url;
    await image.decode();
    const texture = gl.createTexture();
    gl.activeTexture(gl.TEXTURE7);
    gl.bindTexture(gl.TEXTURE_2D, texture);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, gl.RGBA, gl.UNSIGNED_BYTE, image);
    gl.generateMipmap(gl.TEXTURE_2D);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.MIRRORED_REPEAT);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    return { texture, width: image.naturalWidth, height: image.naturalHeight };
  }

  /** The photograph as a plain picture, where there is no WebGL to light it. */
  private hang(): void {
    if (!this.shown) {
      return;
    }
    const [scene, scheme] = this.shown;
    this.still.style.backgroundImage = `url(${picture(scene, scheme)})`;
    this.still.style.transform =
      SCENES.find((s) => s.name === scene)?.flip === true ? "scaleX(-1)" : "";
  }

  /** Another place, or the same place at another hour. */
  async show(scene: SceneName, theme: ThemeEntry | undefined, scheme: string): Promise<void> {
    this.shown = [scene, scheme];
    if (!this.program) {
      this.hang();
      return;
    }
    const size = innerWidth / innerHeight < 0.8 ? "-tall" : "";
    this.toHour = scheme === "light" ? 1 : 0;
    if (!this.now || calm.matches) {
      this.hour = this.inner = this.toHour;
    }
    if (theme) {
      this.groundTo = channels(theme.bg);
      const [r, g, b] = channels(torchOf(theme));
      // Light from a fire is redder than the fire itself.
      this.fire = [r / 255, (g / 255) * 0.8, (b / 255) * 0.5];
    }
    const key = scene + size;
    this.wake();
    if (key === this.asked) {
      return;
    }
    this.asked = key;
    let loading = this.pictures.get(key);
    if (!loading) {
      const place = SCENES.find((s) => s.name === scene);
      if (!place) {
        return;
      }
      loading = Promise.all([
        this.texture(picture(scene, "dark", size)),
        this.texture(picture(scene, "light", size)),
      ]).then(([night, day]) => ({
        place,
        night: night.texture,
        day: day.texture,
        width: day.width,
        height: day.height,
      }));
      this.pictures.set(key, loading);
    }
    const loaded = await loading;
    if (this.asked !== key) {
      return;
    }
    if (!this.now || calm.matches) {
      this.now = loaded;
      this.next = null;
      this.canvas.dataset["on"] = "";
    } else {
      if (this.next && this.turn > 0.5) {
        this.now = this.next;
      }
      this.next = loaded;
      this.turn = 0;
    }
    this.wake();
  }

  /** Where the glass stands, in CSS pixels. */
  fit(pane: DOMRect, radius: number): void {
    this.pane = [pane.left, pane.top, pane.width, pane.height, radius];
    this.size();
    this.wake();
  }
  private size(): void {
    const { gl, canvas } = this;
    if (!gl) {
      return;
    }
    this.px = Math.min(MAX_DPR, devicePixelRatio || 1) * this.detail;
    const width = Math.round(innerWidth * this.px);
    const height = Math.round(innerHeight * this.px);
    if (canvas.width !== width || canvas.height !== height) {
      canvas.width = width;
      canvas.height = height;
      gl.viewport(0, 0, width, height);
    }
  }

  /** Maps CSS pixels to the picture, which covers the view and keeps its foot in it. */
  private map({ place, width, height }: Loaded): readonly [number, number, number, number] {
    const scale = Math.max(innerWidth / width, innerHeight / height);
    const sx = 1 / (width * scale);
    const sy = 1 / (height * scale);
    const left = (1 - innerWidth * sx) / 2;
    const top = (1 - innerHeight * sy) * 0.8;
    return place.flip ? [-sx, sy, 1 - left, top] : [sx, sy, left, top];
  }

  private groundAt(x: number): number {
    const at = this.next && this.turn > 0.5 ? this.next : this.now;
    if (!at || innerWidth / innerHeight < 0.8) {
      return Infinity;
    }
    const [sx, sy, left, top] = this.map(at);
    const u = at.place.flip ? 1 - (x * sx + left) : x * sx + left;
    const { ground } = at.place;
    const i = Math.max(
      1,
      ground.findIndex(([gx]) => gx >= u),
    );
    const p0 = ground[i - 1];
    const p1 = ground[i];
    if (!p0 || !p1) {
      return Infinity;
    }
    const [x0, y0] = p0;
    const [x1, y1] = p1;
    return (y0 + ((y1 - y0) * (u - x0)) / (x1 - x0) - top) / sy;
  }

  /**
   * Gives up sharpness before it gives up smoothness, on a graphics chip that cannot keep up.
   * Frames that stay as slow at the lower size were never the picture's fault, as on a phone that
   * saves power at 30 frames a second, so the size comes back and stays.
   */
  private govern(dt: number): void {
    if (this.settled || dt <= 0 || dt > 0.09) {
      return;
    }
    this.pace += (dt - this.pace) * 0.04;
    this.watched += dt;
    if (this.watched < 1.5) {
      return;
    }
    if (this.tried && this.pace > this.tried * 0.85) {
      this.detail /= 0.8;
      this.settled = true;
    } else if (this.pace < 0.022 || this.detail <= 0.5) {
      return;
    } else {
      this.tried = this.pace;
      this.detail *= 0.8;
    }
    this.watched = 0;
    this.size();
  }

  private frame(dt: number): boolean {
    const { gl, now } = this;
    if (!gl || !now || gl.isContextLost()) {
      return false;
    }
    this.govern(dt);
    this.time += dt;
    const turn = (at: number, step: number) =>
      this.toHour > at ? Math.min(this.toHour, at + step) : Math.max(this.toHour, at - step);
    this.hour = turn(this.hour, dt / HOUR_S);
    this.inner = turn(this.inner, dt / GLASS_S);
    if (this.next) {
      this.turn = Math.min(1, this.turn + dt / TURN_S);
      if (this.turn === 1) {
        this.now = this.next;
        this.next = null;
        this.turn = 0;
      }
    }
    const k = 1 - Math.exp(-dt / 0.1);
    this.ground = [
      this.ground[0] + (this.groundTo[0] - this.ground[0]) * k,
      this.ground[1] + (this.groundTo[1] - this.ground[1]) * k,
      this.ground[2] + (this.groundTo[2] - this.ground[2]) * k,
    ];

    const a = this.now ?? now;
    const b = this.next ?? a;
    [a.night, a.day, b.night, b.day].forEach((texture, unit) => {
      gl.activeTexture(gl.TEXTURE0 + unit);
      gl.bindTexture(gl.TEXTURE_2D, texture);
    });
    const mapA = this.map(a);
    gl.uniform4fv(this.spot("mapA"), mapA);
    gl.uniform4fv(this.spot("mapB"), this.map(b));
    // The upright crop shows air and little stone, and light on air is a smear.
    const tall = innerWidth / innerHeight < 0.8;
    gl.uniform3fv(this.spot("rockA"), tall ? [-2, -1, 0] : a.place.rock);
    gl.uniform3fv(this.spot("rockB"), tall ? [-2, -1, 0] : b.place.rock);
    gl.uniform2f(this.spot("view"), innerWidth, innerHeight);
    gl.uniform1f(this.spot("px"), this.px);
    gl.uniform1f(this.spot("blend"), ease(this.turn));
    gl.uniform1f(this.spot("hour"), this.hour);
    gl.uniform1f(this.spot("time"), this.time);
    gl.uniform1f(this.spot("lod"), Math.max(0, Math.log2((Math.abs(mapA[0]) * a.width) / this.px)));
    gl.uniform4f(this.spot("pane"), this.pane[0], this.pane[1], this.pane[2], this.pane[3]);
    gl.uniform1f(this.spot("round_"), this.pane[4]);
    gl.uniform1f(this.spot("tint"), 0.5 + 0.2 * this.inner);
    gl.uniform1f(this.spot("inner"), this.inner);
    gl.uniform3f(
      this.spot("ground"),
      this.ground[0] / 255,
      this.ground[1] / 255,
      this.ground[2] / 255,
    );
    gl.uniform3fv(this.spot("fire"), this.fire);
    gl.uniform4fv(this.spot("light"), this.sparks.lights.subarray(0, LIGHTS * 4));
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    const settled =
      Math.abs(this.ground[0] - this.groundTo[0]) < 0.2 &&
      Math.abs(this.ground[1] - this.groundTo[1]) < 0.2 &&
      Math.abs(this.ground[2] - this.groundTo[2]) < 0.2;
    return this.hour !== this.toHour || this.next !== null || !settled || this.sparks.glowing;
  }
}

/** Colours the page for a theme: its ground tints the glass, its scheme sets the hour. */
export function dress(theme: ThemeEntry): void {
  const root = document.documentElement;
  root.dataset["scheme"] = theme.scheme;
  root.style.setProperty("--torch", torchOf(theme));
  root.style.setProperty("--ground", channels(theme.bg).join(" "));
  root.style.setProperty("--code-fg", theme.fg);
  $<HTMLMetaElement>("meta[name=theme-color]").content =
    theme.scheme === "light" ? "#e6edf3" : "#39414d";
}
