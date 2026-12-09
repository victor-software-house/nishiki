import { Effect, Match, Schema } from "effect";

export const RenderMode = Schema.Literals(["html", "highlight-api"]);
export type RenderMode = typeof RenderMode.Type;

export interface ScopeInspection {
  readonly token: string;
  readonly stackId: number;
  readonly scopes: ReadonlyArray<string>;
  readonly winningSelector: string | null;
}

export const formatBadge = (mode: RenderMode, spans: number): string =>
  Match.value(mode).pipe(
    Match.when("highlight-api", () => "CSS.highlights · 0 <span> nodes"),
    Match.when("html", () => `Coalesced HTML · ${spans} <span> nodes`),
    Match.exhaustive,
  );

export const program = Effect.sync(() => formatBadge("highlight-api", 0));
