import { BrowserHost } from "@effect/ui/html";
import { Effect, Layer, Schema } from "effect";
import type { ServerConfig } from "@/app/model";
import { ScenarioMetaSchema, ServerConfigSchema } from "@/app/model";
import { Workbench } from "@/app/workbench";
import { loadNishikiWasm } from "@/wasm/nishiki-wasm";
import "@/styles/fluid.css";

const LocalApiConfigSchema = Schema.Struct({
  title: Schema.String,
  hasPty: Schema.Boolean,
  ptyLabel: Schema.String,
  scenarios: Schema.Array(ScenarioMetaSchema),
  themes: Schema.Array(Schema.String),
});

async function resolveConfig(): Promise<ServerConfig> {
  try {
    const resp = await fetch("/api/config");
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
    // No local serve.ts backend; run purely client-side via nishiki.wasm.
  }

  try {
    const wasm = await loadNishikiWasm();
    const meta = wasm.meta();
    return {
      title: "nishiki",
      serverMode: "static",
      hasPty: false,
      ptyLabel: "",
      scenarios: meta.scenarios.map((s) => ({ id: s.id, group: s.group, label: s.label })),
      themes: meta.themes.map((t) => t.name),
    };
  } catch {
    return {
      title: "nishiki",
      serverMode: "static",
      hasPty: false,
      ptyLabel: "",
      scenarios: [
        {
          id: "polyglot-md",
          group: "probe",
          label: "Polyglot Markdown stream (Fast vs ZeroFlicker)",
        },
      ],
      themes: ["github-dark", "github-light", "tokyo-night", "catppuccin-mocha", "one-dark-pro"],
    };
  }
}

const host = document.getElementById("app");
if (!host) {
  throw new Error("Missing #app container");
}

const config = await resolveConfig();
Layer.launch(Layer.suspend(() => BrowserHost.mount(Workbench, config, host))).pipe(Effect.runFork);
