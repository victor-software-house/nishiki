/** The slowest stream speed the workbench plays, in tokens per second. */
export const TPS_MIN = 10;

/** The fastest stream speed the workbench plays, in tokens per second. */
export const TPS_MAX = 50_000;

/** A speed moved into the playable range and rounded to whole tokens per second. */
export function clampTps(tps: number): number {
  return Math.max(TPS_MIN, Math.min(TPS_MAX, Math.round(tps)));
}

/** A typed speed in whole tokens per second, or `null` when it is no number in the playable range. */
export function parseTps(raw: string): number | null {
  const n = Number(raw.trim());
  if (!Number.isFinite(n) || n < TPS_MIN || n > TPS_MAX) {
    return null;
  }
  return Math.round(n);
}
