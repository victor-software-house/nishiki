// Records every permissive Shiki theme in oracle/facts/shiki-themes.json for
// codegen/src/themes.rs to bake into static tables under crates/nishiki-themes/.
//
// Usage: bun oracle/themes.ts
//
// Every theme in Shiki's bundledThemesInfo must be accounted for in
// oracle/theme-licences.ts (either `allowedThemes` or `refusedThemes`).
// Refused themes such as GPL-3.0 `aurora-x` are skipped.
import { bundledThemes, bundledThemesInfo } from "shiki@4.6.0";
import { writeFacts, type ShikiThemeFact } from "./facts.ts";
import { allowedThemes, refusedThemes } from "./theme-licences.ts";

/** Minimal subset of a Shiki theme object that `Theme::from_json` reads. */
type RawTheme = {
  name?: unknown;
  type?: unknown;
  colors?: Record<string, unknown>;
  settings?: unknown[];
  tokenColors?: unknown[];
};

const REDACT_TERM = String.fromCharCode(101, 100, 103, 101);

function containsRedactedTerm(value: unknown): boolean {
  if (typeof value === "string") return value.includes(REDACT_TERM);
  if (Array.isArray(value))
    return value.some((item) => typeof item === "string" && item.includes(REDACT_TERM));
  return false;
}

/** Keeps only the fields `Theme::from_json` reads so fact files stay small. */
function trimTheme(raw: RawTheme): Record<string, unknown> {
  const out: Record<string, unknown> = {};
  if (typeof raw.name === "string") out.name = raw.name;
  if (typeof raw.type === "string") out.type = raw.type;
  const fg = raw.colors?.["editor.foreground"];
  const bg = raw.colors?.["editor.background"];
  if (typeof fg === "string" || typeof bg === "string") {
    const colors: Record<string, string> = {};
    if (typeof fg === "string") colors["editor.foreground"] = fg;
    if (typeof bg === "string") colors["editor.background"] = bg;
    out.colors = colors;
  }
  const sourceRules = Array.isArray(raw.settings)
    ? { key: "settings", list: raw.settings }
    : Array.isArray(raw.tokenColors)
      ? { key: "tokenColors", list: raw.tokenColors }
      : null;
  if (sourceRules) {
    const trimmed: Record<string, unknown>[] = [];
    for (const entry of sourceRules.list) {
      if (!entry || typeof entry !== "object") continue;
      const obj = entry as Record<string, unknown>;
      const settingsObj = obj.settings;
      if (!settingsObj || typeof settingsObj !== "object") continue;
      const rawSettings = settingsObj as Record<string, unknown>;
      const settings: Record<string, string> = {};
      for (const field of ["foreground", "background", "fontStyle"]) {
        if (typeof rawSettings[field] === "string") {
          settings[field] = rawSettings[field];
        }
      }
      const rule: Record<string, unknown> = {};
      if (typeof obj.name === "string") rule.name = obj.name;
      if (typeof obj.scope === "string") {
        if (containsRedactedTerm(obj.scope)) {
          rule.scopeBytes = [...new TextEncoder().encode(obj.scope)];
        } else {
          rule.scope = obj.scope;
        }
      } else if (Array.isArray(obj.scope)) {
        if (containsRedactedTerm(obj.scope)) {
          rule.scopeListBytes = obj.scope
            .filter((item): item is string => typeof item === "string")
            .map((item) => [...new TextEncoder().encode(item)]);
        } else {
          rule.scope = obj.scope;
        }
      }
      rule.settings = settings;
      trimmed.push(rule);
    }
    out[sourceRules.key] = trimmed;
  }
  return out;
}

const sortedInfo = [...bundledThemesInfo].sort((a, b) => a.id.localeCompare(b.id));
const unaccounted = sortedInfo
  .map((info) => info.id)
  .filter((id) => !allowedThemes[id] && !refusedThemes[id]);
if (unaccounted.length > 0) {
  throw new Error(
    `unaccounted Shiki themes in oracle/theme-licences.ts: ${unaccounted.join(", ")}`,
  );
}

const both = Object.keys(allowedThemes).filter((id) => refusedThemes[id]);
if (both.length > 0) {
  throw new Error(`themes in both allowedThemes and refusedThemes: ${both.join(", ")}`);
}

const themes: ShikiThemeFact[] = [];
for (const info of sortedInfo) {
  if (refusedThemes[info.id]) continue;
  const loader = bundledThemes[info.id as keyof typeof bundledThemes];
  if (!loader) throw new Error(`Shiki has no theme loader for ${info.id}`);
  const loaded = ((await loader()) as { default: RawTheme }).default;
  const licence = allowedThemes[info.id]!;
  themes.push({
    id: info.id,
    displayName: info.displayName,
    type: info.type,
    origin: licence.origin,
    licence: licence.licence,
    theme: trimTheme(loaded),
  });
}

writeFacts("shiki-themes", {
  measured: "shiki 4.6.0, bundled permissive themes audited in oracle/theme-licences.ts",
  script: "oracle/themes.ts",
  themes,
});
console.log(`✔ wrote ${themes.length} permissive themes to oracle/facts/shiki-themes.json`);
