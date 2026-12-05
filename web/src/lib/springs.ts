import { animate } from "motion";

/** Fluid Functionalism three spring tiers with quicker exits. */
export const spring = {
  fast: { type: "spring" as const, duration: 0.08, bounce: 0, exit: { duration: 0.06 } },
  moderate: { type: "spring" as const, duration: 0.16, bounce: 0, exit: { duration: 0.12 } },
  slow: { type: "spring" as const, duration: 0.24, bounce: 0.12, exit: { duration: 0.16 } },
} as const;

export function prefersReducedMotion(): boolean {
  return (
    typeof window !== "undefined" && window.matchMedia("(prefers-reduced-motion: reduce)").matches
  );
}

export function springTo(
  el: HTMLElement,
  keyframes: Record<string, string | number>,
  tier: "fast" | "moderate" | "slow" = "fast",
): void {
  if (prefersReducedMotion()) {
    for (const [prop, val] of Object.entries(keyframes)) {
      el.style.setProperty(prop, typeof val === "number" ? String(val) : val);
    }
    return;
  }
  const s = spring[tier];
  animate(el, keyframes, {
    type: "spring",
    duration: s.duration,
    bounce: s.bounce,
  });
}
