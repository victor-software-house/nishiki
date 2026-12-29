import { Effect, Match, Schema } from "effect";

export const Mode = Schema.Literals(["html", "ranges"]);
export type Mode = typeof Mode.Type;

export interface Inspection {
  readonly token: string;
  readonly scopes: ReadonlyArray<string>;
  readonly selector: string | null;
}

export const badge = (mode: Mode, spans: number) =>
  Match.value(mode).pipe(
    Match.when("ranges", () => "0 <span> nodes"),
    Match.when("html", () => `${spans} <span> nodes`),
    Match.exhaustive,
  );

export const program = Effect.sync(() => badge("ranges", 0));
