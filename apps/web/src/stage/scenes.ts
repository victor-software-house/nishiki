import { Component, Mount } from "@effect/ui";
import { Effect } from "effect";
import scene1Photo from "@/assets/scenes/scene-1.jpg";
import scene1Blur from "@/assets/scenes/scene-1-blur.jpg";
import scene1Thumb from "@/assets/scenes/scene-1-thumb.jpg";
import scene2Photo from "@/assets/scenes/scene-2.jpg";
import scene2Blur from "@/assets/scenes/scene-2-blur.jpg";
import scene2Thumb from "@/assets/scenes/scene-2-thumb.jpg";
import scene3Photo from "@/assets/scenes/scene-3.jpg";
import scene3Blur from "@/assets/scenes/scene-3-blur.jpg";
import scene3Thumb from "@/assets/scenes/scene-3-thumb.jpg";
import scene4Photo from "@/assets/scenes/scene-4.jpg";
import scene4Blur from "@/assets/scenes/scene-4-blur.jpg";
import scene4Thumb from "@/assets/scenes/scene-4-thumb.jpg";
import type { Rgb } from "@/stage/colour";
import { luminance } from "@/stage/colour";
import { stageLook } from "@/stage/look";

/** A photograph behind the stage, at three sizes. */
export interface ScenePhoto {
  readonly full: string;
  readonly blur: string;
  readonly thumb: string;
}

/** One backdrop choice: a photograph, or the plain gradient when `photo` is null. */
export interface Scene {
  readonly caption: string;
  readonly photo: ScenePhoto | null;
}

export const SCENES: ReadonlyArray<Scene> = [
  {
    caption: "fog, north coast",
    photo: { full: scene1Photo, blur: scene1Blur, thumb: scene1Thumb },
  },
  {
    caption: "mist, pine ridge",
    photo: { full: scene2Photo, blur: scene2Blur, thumb: scene2Thumb },
  },
  {
    caption: "blue hour, dunes",
    photo: { full: scene3Photo, blur: scene3Blur, thumb: scene3Thumb },
  },
  {
    caption: "last light, high ridge",
    photo: { full: scene4Photo, blur: scene4Blur, thumb: scene4Thumb },
  },
  { caption: "", photo: null },
];

export const PLAIN_BACKDROP =
  "radial-gradient(120% 90% at 70% 10%, #33404d 0%, #1a222b 55%, #0e1318 100%)";

const CROSSFADE_MS = 1200;

/** Darkens a sampled row as the overlay gradient in `stage.css` does, by its height in the viewport. */
function overlayDarkness(f: number): number {
  return f < 0.36 ? 0.34 - (0.24 * f) / 0.36 : 0.1 + (0.32 * (f - 0.36)) / 0.64;
}

/**
 * Samples the photograph behind the code window.
 *
 * It returns the mean of the brightest quarter of the pixels, which is the ground the token colours must read on.
 */
function samplePhoto(src: string): Promise<Rgb | null> {
  return new Promise((done) => {
    const img = new Image();
    img.addEventListener("load", () => {
      const w = 64;
      const h = Math.round((64 * img.height) / img.width);
      const canvas = document.createElement("canvas");
      canvas.width = w;
      canvas.height = h;
      const ctx = canvas.getContext("2d", { willReadFrequently: true });
      if (!ctx) {
        done(null);
        return;
      }
      ctx.drawImage(img, 0, 0, w, h);
      const vw = window.innerWidth;
      const vh = window.innerHeight;
      const k = Math.max(vw / w, vh / h);
      const ox = (vw - w * k) / 2;
      const oy = (vh - h * k) / 2;
      const win =
        document.querySelector(".win")?.getBoundingClientRect() ??
        new DOMRect(vw * 0.2, vh * 0.3, vw * 0.6, vh * 0.5);
      const x0 = Math.max(0, Math.floor((win.left - ox) / k));
      const x1 = Math.min(w, Math.ceil((win.right - ox) / k));
      const y0 = Math.max(0, Math.floor((Math.max(0, win.top) - oy) / k));
      const y1 = Math.min(h, Math.ceil((Math.min(vh, win.bottom) - oy) / k));
      const data = ctx.getImageData(0, 0, w, h).data;
      const pixels: Array<Rgb> = [];
      for (let y = y0; y < y1; y++) {
        const dark = overlayDarkness(Math.max(0, Math.min(1, (oy + (y + 0.5) * k) / vh)));
        for (let x = x0; x < x1; x++) {
          const p = (y * w + x) * 4;
          pixels.push([
            (data[p] ?? 0) * (1 - dark) + 9 * dark,
            (data[p + 1] ?? 0) * (1 - dark) + 9 * dark,
            (data[p + 2] ?? 0) * (1 - dark) + 9 * dark,
          ]);
        }
      }
      if (pixels.length === 0) {
        done(null);
        return;
      }
      pixels.sort((a, b) => luminance(a) - luminance(b));
      const bright = pixels.slice(Math.floor(pixels.length * 0.75));
      const mean = (i: 0 | 1 | 2) => bright.reduce((sum, p) => sum + p[i], 0) / bright.length;
      done([mean(0), mean(1), mean(2)]);
    });
    img.addEventListener("error", () => done(null));
    img.src = src;
  });
}

/**
 * The two crossfading layers behind the page.
 *
 * A new scene paints its small blurred photograph first and the full photograph once it loads.
 */
class Backdrop {
  index = 0;
  private layers: readonly [HTMLElement, HTMLElement] | null = null;
  private top: HTMLElement | null = null;
  private readonly captionListeners = new Set<(caption: string) => void>();

  attach(host: HTMLElement): void {
    const a = document.createElement("i");
    const b = document.createElement("i");
    a.className = "bgl";
    b.className = "bgl";
    host.replaceChildren(a, b);
    this.layers = [a, b];
    this.top = null;
    const photo = SCENES[this.index]?.photo;
    if (photo) {
      this.paint(`url(${photo.blur})`, this.index);
    }
    this.show(this.index);
    for (const s of SCENES) {
      if (s.photo) {
        new Image().src = s.photo.full;
      }
    }
  }

  detach(): void {
    this.layers = null;
    this.top = null;
  }

  show(index: number): void {
    this.index = (index + SCENES.length) % SCENES.length;
    const at = this.index;
    const scene = SCENES[at];
    this.announce("");
    if (!scene?.photo) {
      this.paint(PLAIN_BACKDROP, at);
      stageLook.setPhoto(null);
      return;
    }
    const photo = scene.photo;
    const img = new Image();
    img.addEventListener("load", () => {
      if (this.index !== at) {
        return;
      }
      this.paint(`url(${photo.full})`, at);
      this.announce(scene.caption);
      void samplePhoto(photo.blur).then((sample) => {
        if (this.index === at) {
          stageLook.setPhoto(sample);
        }
      });
    });
    img.addEventListener("error", () => {
      this.paint(PLAIN_BACKDROP, at);
      if (this.index === at) {
        stageLook.setPhoto(null);
      }
    });
    img.src = photo.full;
  }

  onCaption(listener: (caption: string) => void): () => void {
    this.captionListeners.add(listener);
    return () => {
      this.captionListeners.delete(listener);
    };
  }

  private announce(caption: string): void {
    for (const listener of this.captionListeners) {
      listener(caption);
    }
  }

  private paint(image: string, at: number): void {
    if (!this.layers || this.index !== at) {
      return;
    }
    const [a, b] = this.layers;
    const next = this.top === a ? b : a;
    const old = this.top;
    next.style.transition = "none";
    next.dataset["on"] = "false";
    next.style.backgroundImage = image;
    next.style.zIndex = "1";
    if (old) {
      old.style.zIndex = "0";
    }
    void next.offsetWidth;
    next.style.transition = "";
    next.dataset["on"] = "true";
    this.top = next;
    if (old) {
      setTimeout(() => {
        if (this.top !== old) {
          old.dataset["on"] = "false";
        }
      }, CROSSFADE_MS);
    }
  }
}

export const backdrop = new Backdrop();

/** Mounts the backdrop layers into the stage's `.bg` element. */
export const MountBackdrop = Mount.make("MountBackdrop", { args: {} }, (host: HTMLElement) =>
  Effect.acquireRelease(
    Effect.sync(() => {
      backdrop.attach(host);
      return () => backdrop.detach();
    }),
    (cleanup) => Effect.sync(cleanup),
  ).pipe(Effect.andThen(Effect.never), Effect.as(Component.noop)),
);

/** Mounts the caption of the current photograph, which fades in once the photograph shows. */
export const MountSceneCaption = Mount.make(
  "MountSceneCaption",
  { args: {} },
  (host: HTMLElement) =>
    Effect.acquireRelease(
      Effect.sync(() =>
        backdrop.onCaption((caption) => {
          if (caption !== "") {
            host.textContent = caption;
          }
          host.dataset["on"] = String(caption !== "");
        }),
      ),
      (cleanup) => Effect.sync(cleanup),
    ).pipe(Effect.andThen(Effect.never), Effect.as(Component.noop)),
);
