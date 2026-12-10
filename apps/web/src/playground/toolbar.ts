import type { StabilityMode, StreamSpeed } from "@/playground/persistence";
import { STREAM_SPEEDS } from "@/playground/persistence";
import type { LanguageEntry, ThemeEntry } from "@/wasm/nishiki-wasm";

export const STABILITY_OPTIONS: ReadonlyArray<{
  readonly value: StabilityMode;
  readonly label: string;
}> = [
  { value: "zero-flicker", label: "ZeroFlicker" },
  { value: "balanced", label: "Balanced" },
  { value: "fast", label: "Fast" },
];

/** A speed as the speed select shows it: `60 tok/s`, or `2k tok/s` from a thousand up. */
export function speedLabel(tps: StreamSpeed): string {
  return tps >= 1000 ? `${tps / 1000}k tok/s` : `${tps} tok/s`;
}

export function speedFromValue(value: string): StreamSpeed | undefined {
  return STREAM_SPEEDS.find((tps) => String(tps) === value);
}

export function stabilityFromValue(value: string): StabilityMode | undefined {
  return STABILITY_OPTIONS.find((option) => option.value === value)?.value;
}

/** The languages whose id or one of whose aliases contains the query, ignoring case. */
export function matchLanguages(
  languages: ReadonlyArray<LanguageEntry>,
  query: string,
): ReadonlyArray<LanguageEntry> {
  const q = query.trim().toLowerCase();
  if (!q) {
    return languages;
  }
  return languages.filter(
    (l) => l.id.toLowerCase().includes(q) || l.aliases.some((a) => a.toLowerCase().includes(q)),
  );
}

/** The themes whose name contains the query, ignoring case. */
export function matchThemes(
  themes: ReadonlyArray<ThemeEntry>,
  query: string,
): ReadonlyArray<ThemeEntry> {
  const q = query.trim().toLowerCase();
  return q ? themes.filter((t) => t.name.toLowerCase().includes(q)) : themes;
}
