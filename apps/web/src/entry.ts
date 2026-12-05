import { BrowserHost } from "@effect/ui/html";
import { Effect, Layer } from "effect";
import type { WorkbenchProps } from "@/app/model";
import { Workbench } from "@/app/workbench";
import { ensureGhosttyReady, registerThemePalettes } from "@/terminal/ghostty-host";
import { loadNishikiWasm, preloadSandboxModule } from "@/wasm/nishiki-wasm";
import { warmStreamWorker } from "@/wasm/stream-client";
import "@/styles/fluid.css";

async function loadWorkbenchProps(): Promise<WorkbenchProps> {
  // Initialize nishiki.wasm and ghostty-web in parallel from byte 0.
  const ghosttyReady = ensureGhosttyReady().catch(() => undefined);
  const wasm = await loadNishikiWasm();
  void ghosttyReady;

  const meta = wasm.meta();
  registerThemePalettes(meta.themes);
  return {
    title: "nishiki",
    scenarios: meta.scenarios.map((s) => ({ id: s.id, group: s.group, label: s.label })),
    themes: meta.themes.map((t) => t.name),
  };
}

function scheduleIdlePreloads(): void {
  warmStreamWorker();
  if (typeof window.requestIdleCallback === "function") {
    window.requestIdleCallback(preloadSandboxModule, { timeout: 1500 });
  } else {
    setTimeout(preloadSandboxModule, 900);
  }
}

const host = document.getElementById("app");
if (!host) {
  throw new Error("Missing #app container");
}

const props = await loadWorkbenchProps();
Layer.launch(Layer.suspend(() => BrowserHost.mount(Workbench, props, host))).pipe(Effect.runFork);
scheduleIdlePreloads();
