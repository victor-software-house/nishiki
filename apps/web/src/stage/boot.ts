/** The page's start-up state, which the reveal and the sparks read. */
export const boot = {
  /** True once the reveal has run and the sparks may start. */
  sparks: false,
};

const FONT_WAIT_MS = 1400;
const SPARKS_AFTER_MS = 1000;
/** When the last reveal ends; after it, switching tabs only fades the panel in. */
const SETTLED_AFTER_MS = 2400;

/** Resolves once the page's fonts load, or after 1.4 s, whichever comes first. */
export function fontsReady(): Promise<void> {
  const faces = ['680 48px "Bricolage Grotesque"', '400 16px "Geist"', '400 14px "Geist Mono"'].map(
    (f) => document.fonts.load(f),
  );
  faces.push(document.fonts.load('500 20px "Kin Serif"', "錦"));
  const loaded = Promise.all(faces).then(
    () => undefined,
    () => undefined,
  );
  const timeout = new Promise<void>((done) => {
    setTimeout(done, FONT_WAIT_MS);
  });
  return Promise.race([loaded, timeout]);
}

/**
 * Ends the reveal at once, so the scene's own fades take over the heading.
 *
 * The stream scene calls it on its first move, which can come before the reveal ends.
 */
export function settleReveal(): void {
  document.documentElement.classList.add("settled");
}

/**
 * Starts the reveal on the next frame.
 *
 * Every `.rv` element comes into focus at its own delay.
 * The sparks start one second later, once the window has risen.
 */
export function startReveal(): void {
  const calm = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  requestAnimationFrame(() => {
    document.documentElement.classList.add("go");
    setTimeout(
      () => {
        boot.sparks = true;
      },
      calm ? 0 : SPARKS_AFTER_MS,
    );
    setTimeout(settleReveal, SETTLED_AFTER_MS);
  });
}
