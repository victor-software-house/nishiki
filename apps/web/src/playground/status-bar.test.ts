import { describe, expect, it } from "vitest";
import { countOf, rendererIndicator, statusFactsText } from "@/playground/status-bar";

describe("playground status bar", () => {
  it("names the renderer in plain words", () => {
    expect(rendererIndicator("highlight-api", 0, true).text).toBe("Zero-DOM highlights");
    expect(rendererIndicator("html", 86, true).text).toBe("HTML · 86 spans");
    expect(rendererIndicator("html", 1, true).text).toBe("HTML · 1 span");
    expect(rendererIndicator("html", 86, false).title).toContain("lacks");
  });

  it("counts in singular and plural", () => {
    expect(countOf(1, "line", "lines")).toBe("1 line");
    expect(countOf(1200, "token", "tokens")).toBe("1,200 tokens");
  });

  it("writes one row of facts without the theme or the stack count", () => {
    const text = statusFactsText({
      language: "python",
      tier: "compiled",
      elapsedMs: 1.5,
      lines: 20,
      tokens: 167,
      renderer: "html",
      spanCount: 86,
    });
    expect(text).toEqual({
      language: "python · compiled",
      timing: "1.50 ms",
      counts: "20 lines · 167 tokens",
    });
  });
});
