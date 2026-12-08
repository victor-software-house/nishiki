import { assert, describe, it } from "@effect/vitest";
import { Schema } from "effect";

import { lineStart, pointAt, textCursor } from "@/playground/highlight-api";
import type { TextPoint } from "@/playground/highlight-api";

const Pieces = Schema.Array(Schema.String).pipe(Schema.check(Schema.isMinLength(1)));

/** A root that contains `pieces` as text nodes, every other one inside a span. */
function rootOf(pieces: ReadonlyArray<string>): HTMLElement {
  const root = document.createElement("pre");
  pieces.forEach((piece, i) => {
    const text = document.createTextNode(piece);
    if (i % 2 === 0) {
      root.append(text);
    } else {
      const span = document.createElement("span");
      span.append(text);
      root.append(span);
    }
  });
  return root;
}

/** The text of `root` before `point`. */
function textBefore(root: Node, point: TextPoint): string {
  const range = document.createRange();
  range.setStart(root, 0);
  range.setEnd(point.node, point.offset);
  return range.toString();
}

describe("highlight-api", () => {
  it.prop("a point at an offset has exactly that much text before it", [Pieces], ([pieces]) => {
    const root = rootOf(pieces);
    const text = pieces.join("");
    for (let offset = 0; offset <= text.length; offset += 1) {
      assert.strictEqual(textBefore(root, pointAt(root, offset)), text.slice(0, offset));
    }
  });

  it.prop(
    "a cursor over rising offsets finds the same points as fresh lookups",
    [Pieces],
    ([pieces]) => {
      const root = rootOf(pieces);
      const length = pieces.join("").length;
      const at = textCursor(root);
      for (let offset = 0; offset <= length; offset += 1) {
        const fresh = pointAt(root, offset);
        assert.strictEqual(textBefore(root, at(offset)), textBefore(root, fresh));
      }
    },
  );

  it("an offset past the end lands on the end of the last text", () => {
    const root = rootOf(["ab", "cd"]);
    assert.strictEqual(textBefore(root, pointAt(root, 99)), "abcd");
  });

  it("a line starts after every earlier line and its line feed", () => {
    const lines = ["fn main() {", "  x", "}"].map((text) => ({ text, runs: [], tokens: [] }));
    assert.deepStrictEqual(
      [0, 1, 2, 3].map((i) => lineStart({ lines }, i)),
      [0, 12, 16, 18],
    );
  });
});
