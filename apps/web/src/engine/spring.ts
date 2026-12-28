export interface SpringSpec {
  /** Seconds to settle, near enough. */
  readonly period: number;
  /** 0 lands without overshoot. */
  readonly bounce: number;
}

/**
 * Closed-form spring.
 * Its position depends only on elapsed time, so motion matches across frame rates.
 * Retargeting starts from the current position and speed without a kink.
 */
export interface Spring extends SpringSpec {
  readonly from: number;
  readonly to: number;
  readonly speed: number;
  readonly at: number;
}

export const still = (value: number): Spring => ({
  from: value,
  to: value,
  speed: 0,
  at: 0,
  period: 0.3,
  bounce: 0,
});

export function read(s: Spring, now: number): { value: number; speed: number; done: boolean } {
  const t = Math.max(0, (now - s.at) / 1000);
  const w = (2 * Math.PI) / s.period;
  const z = Math.min(0.9999, 1 - s.bounce);
  const wd = w * Math.sqrt(1 - z * z);
  const a = s.from - s.to;
  const b = (s.speed + z * w * a) / wd;
  const decay = Math.exp(-z * w * t);
  const c = Math.cos(wd * t);
  const n = Math.sin(wd * t);
  const offset = decay * (a * c + b * n);
  const speed = decay * ((b * wd - z * w * a) * c - (a * wd + z * w * b) * n);
  const done =
    t > s.period * 3 ||
    (Math.abs(offset) < 0.0005 * Math.max(1, Math.abs(a)) && Math.abs(speed) < 0.01);
  return done ? { value: s.to, speed: 0, done } : { value: s.to + offset, speed, done };
}

export function retarget(s: Spring, to: number, spec: SpringSpec, now = performance.now()): Spring {
  const { value, speed } = read(s, now);
  return { ...spec, from: value, to, speed, at: now };
}
