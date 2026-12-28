/** A tune in four bars of four notes, in half tones above D4, over one low note for each bar. */
export interface Tune {
  readonly notes: ReadonlyArray<number>;
  readonly low: ReadonlyArray<number>;
}

export const TUNES = {
  // Dm9, B flat with a raised fourth, Gm7, A7sus4: up through each chord and back.
  embers: {
    notes: [0, 7, 10, 14, 15, 14, 10, 7, 5, 8, 12, 15, 17, 15, 12, 7],
    low: [0, -4, -7, -5],
  },
  // D major with a raised fourth in the third bar.
  morning: { notes: [0, 7, 4, 9, 14, 12, 7, 4, 6, 9, 14, 11, 9, 7, 2, 0], low: [0, -3, 2, -5] },
  // D dorian, in wider steps.
  river: { notes: [0, 3, 7, 14, 12, 7, 10, 5, 3, 7, 12, 14, 10, 7, 5, 0], low: [0, -2, -4, -7] },
} as const satisfies Record<string, Tune>;
export type TuneName = keyof typeof TUNES;

export const hz = (halfTones: number) => 293.66 * 2 ** (halfTones / 12);

/** Steps of a list, up and down a scale that sounds right in any order. */
const STEPS = [0, 2, 5, 7, 9, 12, 14, 17, 19];
export const stepOf = (index: number) => {
  const span = (STEPS.length - 1) * 2;
  const at = index % span;
  return STEPS[at < STEPS.length ? at : span - at] ?? 0;
};

/** How the stream plays a tune: eight beats to a bar, and four notes on the beats that sound. */
const RHYTHMS = [
  [0, 2, 3, 5],
  [0, 2, 4, 5],
  [0, 3, 5, 6],
] as const;
const ORDERS = [
  [0, 1, 2, 3],
  [0, 1, 2, 3],
  [0, 2, 1, 3],
  [0, 3, 2, 1],
] as const;

/** Seconds a beat lasts. Faster writing plays a little faster. */
export const beatOf = (tps: number) =>
  0.27 - 0.105 * Math.min(1, Math.max(0, Math.log(tps / 60) / Math.log(10_000 / 60)));

/** What sounds on one beat of the stream. Every fourth time through, the tune rests on its first notes. */
export function beat(
  tune: Tune,
  count: number,
): { readonly note: number | null; readonly low: number | null; readonly level: number } {
  const bar = Math.floor(count / 8);
  const pass = Math.floor(bar / 4);
  const place = count % 8;
  const four = (bar % 4) * 4;
  const rhythm: ReadonlyArray<number> = RHYTHMS[(bar + pass) % RHYTHMS.length] ?? RHYTHMS[0];
  const hit = rhythm.indexOf(place);
  const sparse = pass % 4 === 3;
  const sounds = hit >= 0 && !(sparse && hit > 1);
  const order = ORDERS[pass % 4] ?? ORDERS[0];
  const offset = order[hit];
  return {
    note: sounds && offset !== undefined ? (tune.notes[four + offset] ?? null) : null,
    low: place === 0 ? (tune.low[bar % 4] ?? null) : null,
    level: hit === 0 ? 1 : 0.7,
  };
}
