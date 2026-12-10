import { assert, describe, it } from "@effect/vitest";
import { loadPersisted } from "@/playground/persistence";
import {
  flushPendingPlaygroundSave,
  importJsonText,
  persistedOf,
  queuePendingPlaygroundSave,
} from "@/playground/playground-commands";
import { INITIAL_PLAYGROUND } from "@/playground/playground-panel";
import type {
  MetaResponse,
  RegisterGrammarResponse,
  RegisterThemeResponse,
} from "@/wasm/nishiki-wasm";

const META: MetaResponse = {
  languages: [{ id: "lox", aliases: [], tier: "custom" }],
  themes: [],
  scenarios: [],
};

const GRAMMAR_OK: RegisterGrammarResponse = {
  ok: true,
  name: "lox",
  scope: "source.lox",
  error: null,
};

const THEME_FAILED: RegisterThemeResponse = {
  ok: false,
  name: null,
  scheme: null,
  fg: null,
  bg: null,
  swatches: null,
  error: "missing tokenColors",
};

/** A wasm stand-in that records which register call each import made. */
function fakeWasm(calls: Array<string>) {
  return {
    meta: () => META,
    registerGrammar: (name: string) => {
      calls.push(`grammar:${name}`);
      return GRAMMAR_OK;
    },
    registerTheme: (name: string) => {
      calls.push(`theme:${name}`);
      return THEME_FAILED;
    },
  };
}

describe("importJsonText", () => {
  it("loads a grammar when the JSON has a scopeName, with the catalog it adds", () => {
    const calls: Array<string> = [];
    const message = importJsonText(fakeWasm(calls), "lox.json", '{"scopeName":"source.lox"}');
    assert.deepStrictEqual(calls, ["grammar:lox"]);
    assert.strictEqual(message._tag, "SucceededImportPlaygroundJson");
    if (message._tag === "SucceededImportPlaygroundJson") {
      assert.strictEqual(message.kind, "grammar");
      assert.strictEqual(message.name, "lox");
      assert.deepStrictEqual(message.catalog.languages, META.languages);
    }
  });

  it("reports the theme error when the wasm refuses a theme", () => {
    const calls: Array<string> = [];
    const message = importJsonText(fakeWasm(calls), "dusk.json", '{"name":"dusk"}');
    assert.deepStrictEqual(calls, ["theme:dusk"]);
    assert.deepInclude(message, {
      _tag: "FailedImportPlaygroundJson",
      notice: "Theme error: missing tokenColors",
    });
  });

  it("reports invalid JSON without calling the wasm", () => {
    const calls: Array<string> = [];
    const message = importJsonText(fakeWasm(calls), "broken.json", "{");
    assert.deepStrictEqual(calls, []);
    assert.deepInclude(message, {
      _tag: "FailedImportPlaygroundJson",
      notice: "Invalid JSON: broken.json",
    });
  });
});

describe("persistedOf", () => {
  it("saves the desktop inspector state, not the compact drawer state", () => {
    const state = persistedOf({ ...INITIAL_PLAYGROUND, inspectorOpen: false });
    assert.isTrue(state.inspectorOpen);
    assert.strictEqual(state.inspectorWidth, 300);
  });

  it("flushes debounced edits immediately on pagehide", () => {
    localStorage.clear();
    const state = persistedOf({ ...INITIAL_PLAYGROUND, code: "fn flushed() {}" });
    queuePendingPlaygroundSave(state);
    assert.isNull(loadPersisted());
    window.dispatchEvent(new Event("pagehide"));
    assert.strictEqual(loadPersisted()?.code, "fn flushed() {}");
    flushPendingPlaygroundSave();
  });
});
