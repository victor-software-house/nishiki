import { Story } from "@effect/ui/testing";
import { assert, describe, it } from "@effect/vitest";
import { Effect } from "effect";

import { WorkbenchMsg } from "@/app/model";
import type { WorkbenchProps } from "@/app/model";
import { Workbench } from "@/app/workbench";

const props: WorkbenchProps = {
  title: "nishiki",
  scenarios: [
    { id: "agent-uv-docker", group: "corpus", label: "uv in Docker" },
    { id: "recolor-stress", group: "probe", label: "Recolor stress probe" },
  ],
  themes: ["github-dark-default", "catppuccin-mocha"],
};

describe("Workbench", () => {
  it.effect("story: clamps a speed to 10 to 50,000 tok/s and closes the open menu", () =>
    Effect.gen(function* () {
      const s = yield* Story.make(Workbench, props);
      s.send(WorkbenchMsg.SetOpenSelect({ key: "tps" }));
      s.send(WorkbenchMsg.SetTps({ tps: 99_999 }));
      assert.strictEqual(s.model.tps, 50_000);
      assert.isNull(s.model.openSelect);
      s.send(WorkbenchMsg.SetTps({ tps: 1 }));
      assert.strictEqual(s.model.tps, 10);
    }),
  );

  it.effect("story: a tab change closes the palette and the tune dialog", () =>
    Effect.gen(function* () {
      const s = yield* Story.make(Workbench, props);
      s.send(WorkbenchMsg.ToggleTune());
      assert.isTrue(s.model.tuneOpen);
      s.send(WorkbenchMsg.SetTab({ tab: "playground" }));
      assert.strictEqual(s.model.tab, "playground");
      assert.isFalse(s.model.tuneOpen);
      assert.isFalse(s.model.paletteOpen);
    }),
  );

  it("story: the palette and the tune dialog are never open together", () => {
    const explored = Story.explore(Workbench, props, {
      messages: [
        WorkbenchMsg.OpenPalette(),
        WorkbenchMsg.ClosePalette(),
        WorkbenchMsg.ToggleTune(),
        WorkbenchMsg.CloseTune(),
        WorkbenchMsg.SetTab({ tab: "playground" }),
      ],
      commands: [],
      invariant: (story) => !(story.model.paletteOpen && story.model.tuneOpen),
      depth: 4,
    });
    assert.isAbove(explored.states, 1);
  });
});
