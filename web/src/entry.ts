import { BrowserHost } from "@effect/ui/html";
import { Effect, Layer, Schema } from "effect";
import { ServerConfigSchema } from "@/app/model";
import { Workbench } from "@/app/workbench";
import "@/styles/fluid.css";

const host = document.getElementById("app");
if (!host) {
  throw new Error("Missing #app container");
}

const raw: unknown = await fetch("/api/config").then((r) => r.json());
const config = Schema.decodeUnknownSync(ServerConfigSchema)(raw);

Layer.launch(Layer.suspend(() => BrowserHost.mount(Workbench, config, host))).pipe(Effect.runFork);
