import { BrowserHost } from "@effect/ui/html";
import { Effect, Layer } from "effect";
import type { WorkbenchProps } from "@/app/model";
import { WorkbenchLive } from "@/app/workbench";
import { fontsReady, startReveal } from "@/stage/boot";
import { stageLook } from "@/stage/look";
import { ensureGhosttyReady, registerThemePalettes } from "@/terminal/ghostty-viewport";
import { loadNishikiWasm, preloadSandboxModule } from "@/wasm/nishiki-wasm";
import "@/styles/fluid.css";
import "@/styles/stage.css";

async function loadWorkbenchProps(): Promise<WorkbenchProps> {
  const [wasm] = await Promise.all([
    loadNishikiWasm(),
    ensureGhosttyReady().catch(() => undefined),
    fontsReady(),
  ]);
  const meta = wasm.meta();
  registerThemePalettes(meta.themes);
  stageLook.registerThemes(meta.themes);
  return {
    title: "nishiki",
    scenarios: meta.scenarios.map((s) => ({ id: s.id, group: s.group, label: s.label })),
    themes: meta.themes.map((t) => t.name),
  };
}

function scheduleIdlePreloads(): void {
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
Layer.launch(Layer.suspend(() => BrowserHost.mount(WorkbenchLive, props, host))).pipe(
  Effect.runFork,
);
startReveal();
scheduleIdlePreloads();
