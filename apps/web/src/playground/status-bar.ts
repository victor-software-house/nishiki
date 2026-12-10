import { Schema } from "effect";
import type { RenderMode } from "@/playground/persistence";

/**
 * What the status bar reports about the last highlight.
 *
 * `renderer` is the renderer that painted the code.
 * It is HTML when the Highlight API fell back.
 */
export const StatusFactsSchema = Schema.Struct({
  language: Schema.String,
  tier: Schema.String,
  elapsedMs: Schema.Number,
  lines: Schema.Number,
  tokens: Schema.Number,
  renderer: Schema.Literals(["html", "highlight-api"]),
  spanCount: Schema.Number,
});
export type StatusFacts = typeof StatusFactsSchema.Type;

export interface RendererIndicator {
  readonly text: string;
  readonly title: string;
}

export interface StatusFactsText {
  readonly language: string;
  readonly timing: string;
  readonly counts: string;
}

export function countOf(n: number, one: string, many: string): string {
  return `${n.toLocaleString("en")} ${n === 1 ? one : many}`;
}

/** The renderer indicator's words and its tooltip. */
export function rendererIndicator(
  renderer: RenderMode,
  spanCount: number,
  highlightApiSupported: boolean,
): RendererIndicator {
  if (renderer === "highlight-api") {
    return {
      text: "Zero-DOM highlights",
      title:
        "CSS Custom Highlight API: paints colours over plain text with no extra DOM nodes. " +
        "Click to render HTML spans instead.",
    };
  }
  const spans = countOf(spanCount, "span", "spans");
  const next = highlightApiSupported
    ? "Click to paint with the CSS Custom Highlight API instead."
    : "This browser lacks the CSS Custom Highlight API.";
  return {
    text: `HTML · ${spans}`,
    title: `HTML renderer: runs of one style merge into ${spans}. ${next}`,
  };
}

/** The status bar's facts line, such as `markdown · compiled`, `1.50 ms`, `35 lines · 216 tokens`. */
export function statusFactsText(facts: StatusFacts): StatusFactsText {
  return {
    language: `${facts.language} · ${facts.tier}`,
    timing: `${facts.elapsedMs.toFixed(2)} ms`,
    counts: `${countOf(facts.lines, "line", "lines")} · ${countOf(facts.tokens, "token", "tokens")}`,
  };
}
