import { Schema } from "effect";

export const STORAGE_KEY = "nishiki.playground.v1";
export const MAX_STORAGE_BYTES = 200 * 1024;

export type RenderMode = "html" | "highlight-api";
export type StabilityMode = "fast" | "balanced" | "zero-flicker";

/** The stream speed presets the playground offers, in tokens per second. */
export const STREAM_SPEEDS = [60, 150, 400, 2000] as const;
export type StreamSpeed = (typeof STREAM_SPEEDS)[number];

/**
 * The saved playground state.
 *
 * The layout keys are optional, so entries saved before they existed still decode.
 * `layoutOf` fills in their defaults.
 */
export const PersistedSchema = Schema.Struct({
  sampleId: Schema.String,
  language: Schema.String,
  theme: Schema.String,
  renderMode: Schema.Literals(["html", "highlight-api"]),
  stability: Schema.Literals(["fast", "balanced", "zero-flicker"]),
  code: Schema.String,
  wrap: Schema.optionalKey(Schema.Boolean),
  speedTps: Schema.optionalKey(Schema.Literals(STREAM_SPEEDS)),
  inspectorOpen: Schema.optionalKey(Schema.Boolean),
  inspectorWidth: Schema.optionalKey(Schema.Finite),
});
export type PersistedState = typeof PersistedSchema.Type;

/** The playground layout, with every key that a saved entry may lack filled in. */
export interface PlaygroundLayout {
  readonly wrap: boolean;
  readonly speedTps: StreamSpeed;
  readonly inspectorOpen: boolean;
  readonly inspectorWidth: number;
}

export const INSPECTOR_MIN_WIDTH = 220;
export const INSPECTOR_MAX_WIDTH = 520;

export const DEFAULT_LAYOUT: PlaygroundLayout = {
  wrap: true,
  speedTps: 150,
  inspectorOpen: true,
  inspectorWidth: 300,
};

/** Resolves layout fields from a saved entry, filling missing keys with defaults. */
export function layoutOf(saved: PersistedState | null): PlaygroundLayout {
  const rawWidth = saved?.inspectorWidth ?? DEFAULT_LAYOUT.inspectorWidth;
  return {
    wrap: saved?.wrap ?? DEFAULT_LAYOUT.wrap,
    speedTps: saved?.speedTps ?? DEFAULT_LAYOUT.speedTps,
    inspectorOpen: saved?.inspectorOpen ?? DEFAULT_LAYOUT.inspectorOpen,
    inspectorWidth: Math.round(
      Math.min(INSPECTOR_MAX_WIDTH, Math.max(INSPECTOR_MIN_WIDTH, rawWidth)),
    ),
  };
}

export function loadPersisted(): PersistedState | null {
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY);
    if (!raw) {
      return null;
    }
    const parsed: unknown = JSON.parse(raw);
    return Schema.decodeUnknownSync(PersistedSchema)(parsed);
  } catch {
    return null;
  }
}

export function savePersisted(state: PersistedState): void {
  try {
    const encoded = JSON.stringify(state);
    if (encoded.length <= MAX_STORAGE_BYTES) {
      window.localStorage.setItem(STORAGE_KEY, encoded);
    }
  } catch {
    // Ignore quota or privacy mode errors.
  }
}
