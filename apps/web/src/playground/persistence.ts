import { Schema } from "effect";

export const STORAGE_KEY = "nishiki.playground.v1";
export const MAX_STORAGE_BYTES = 200 * 1024;

export type RenderMode = "html" | "highlight-api";
export type StabilityMode = "fast" | "balanced" | "zero-flicker";

export interface PersistedState {
  readonly sampleId: string;
  readonly language: string;
  readonly theme: string;
  readonly renderMode: RenderMode;
  readonly stability: StabilityMode;
  readonly code: string;
}

export const PersistedSchema = Schema.Struct({
  sampleId: Schema.String,
  language: Schema.String,
  theme: Schema.String,
  renderMode: Schema.Literals(["html", "highlight-api"]),
  stability: Schema.Literals(["fast", "balanced", "zero-flicker"]),
  code: Schema.String,
});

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
