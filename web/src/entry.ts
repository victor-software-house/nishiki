import { BrowserHost } from "@effect/ui/html";
import { Effect, Layer, Schema } from "effect";
import type { ServerConfig } from "@/app/model";
import { ScenarioMetaSchema, ServerConfigSchema } from "@/app/model";
import { Workbench } from "@/app/workbench";
import { ensureGhosttyReady, registerThemePalettes } from "@/terminal/ghostty-host";
import { loadNishikiWasm, preloadSandboxModule } from "@/wasm/nishiki-wasm";
import "@/styles/fluid.css";

const LocalApiConfigSchema = Schema.Struct({
  title: Schema.String,
  hasPty: Schema.Boolean,
  ptyLabel: Schema.String,
  scenarios: Schema.Array(ScenarioMetaSchema),
  themes: Schema.Array(Schema.String),
});

function isLocalOrigin(): boolean {
  const host = window.location.hostname;
  return host === "127.0.0.1" || host === "localhost" || host === "[::1]" || host === "::1";
}

async function tryLocalPtyConfig(): Promise<ServerConfig | null> {
  if (!isLocalOrigin()) {
    return null;
  }
  try {
    const resp = await fetch("/api/config", { signal: AbortSignal.timeout(250) });
    const ct = resp.headers.get("content-type") ?? "";
    if (resp.ok && ct.includes("application/json")) {
      const raw: unknown = await resp.json();
      const parsed = Schema.decodeUnknownSync(LocalApiConfigSchema)(raw);
      return Schema.decodeUnknownSync(ServerConfigSchema)({
        ...parsed,
        serverMode: "local",
      });
    }
  } catch {
    // Pure Vite dev mode without local PTY server.
  }
  return null;
}

async function resolveConfig(): Promise<ServerConfig> {
  // Start nishiki.wasm and ghostty-web WASM initialization in parallel immediately.
  const ghosttyReady = ensureGhosttyReady().catch(() => undefined);
  const wasmPromise = loadNishikiWasm();
  const localConfigPromise = tryLocalPtyConfig();

  const [wasmResult, localConfig] = await Promise.allSettled([wasmPromise, localConfigPromise]);
  void ghosttyReady;

  if (wasmResult.status === "fulfilled") {
    const meta = wasmResult.value.meta();
    registerThemePalettes(meta.themes);
    const hasPty = localConfig.status === "fulfilled" && Boolean(localConfig.value?.hasPty);
    const ptyLabel =
      localConfig.status === "fulfilled" && localConfig.value ? localConfig.value.ptyLabel : "";
    return {
      title: "nishiki",
      serverMode: "static",
      hasPty,
      ptyLabel,
      scenarios: meta.scenarios.map((s) => ({ id: s.id, group: s.group, label: s.label })),
      themes: meta.themes.map((t) => t.name),
    };
  }

  if (localConfig.status === "fulfilled" && localConfig.value) {
    return localConfig.value;
  }

  return {
    title: "nishiki",
    serverMode: "static",
    hasPty: false,
    ptyLabel: "",
    scenarios: [
      {
        id: "agent-uv-docker",
        group: "corpus",
        label: "uv in Docker · 20 KiB Markdown/Dockerfile/Bash/TOML/Python",
      },
    ],
    themes: ["github-dark", "github-light", "tokyo-night", "catppuccin-mocha", "one-dark-pro"],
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

const config = await resolveConfig();
Layer.launch(Layer.suspend(() => BrowserHost.mount(Workbench, config, host))).pipe(Effect.runFork);
scheduleIdlePreloads();
