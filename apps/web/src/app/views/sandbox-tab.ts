import { Mount } from "@effect/ui";
import type { Html } from "@effect/ui/html";
import { Button as KitButton } from "@effect/ui-kit";
import type { WorkbenchModelType, WorkbenchMsgType } from "@/app/model";
import { WorkbenchMsg } from "@/app/model";
import { revealDelay, SANDBOX_INTRO, SANDBOX_NOTICE, themeSelectOptions } from "@/app/options";
import { FluidBadge, FluidSelect } from "@/components/ui";
import { MountLinuxSandbox } from "@/sandbox/sandbox-mount";

const M = WorkbenchMsg;

interface SandboxPreset {
  readonly label: string;
  readonly cmd: string;
}

const SANDBOX_PRESETS: ReadonlyArray<SandboxPreset> = [
  { label: "nishiki --help", cmd: "nishiki --help" },
  { label: "demo.rs", cmd: "nishiki /work/demo.rs" },
  { label: "Pipe + Detect", cmd: "cat /work/demo.ts | nishiki --detect" },
  { label: "--themes", cmd: "nishiki --themes" },
  { label: "--langs", cmd: "nishiki --langs" },
  { label: "ls -la /work", cmd: "ls -la /work" },
  { label: "tree /work", cmd: "tree /work" },
];

export function SandboxTab(h: Html.H<WorkbenchMsgType>, model: WorkbenchModelType) {
  const themeOptions = themeSelectOptions(model.themes);
  return h.section
    .key("tab-sandbox")
    .id("sandbox-host-shell")
    .class(model.tab === "sandbox" ? "tab tab-fill" : "hidden")
    .children(
      model.sandboxBooted
        ? h.div
            .key("sandbox-live")
            .class("win glass panel cv")
            .attr("style", revealDelay(0))
            .children(
              h.div
                .class("strip nk-sb-strip cv")
                .attr("style", revealDelay(40))
                .children(
                  h.div.class("dots").attr("aria-hidden", "true").children(h.i, h.i, h.i),
                  h.div.class("path nk-sb-title").children(h.b.children("Linux 7.x")),
                  FluidBadge(h, {
                    text: model.sandboxStatus,
                    tone: model.sandboxReady ? "good" : "neutral",
                    dot: true,
                    title: model.sandboxStatus,
                  }),
                  h.div.class("nk-sb-actions").children(
                    FluidSelect(h, {
                      key: "sel-sandbox-theme",
                      label: "Sandbox theme",
                      hideLabel: true,
                      value: model.theme,
                      open: model.openSelect === "sandbox-theme",
                      items: themeOptions,
                      onOpenChange: (open) =>
                        M.SetOpenSelect({ key: open ? "sandbox-theme" : null }),
                      onPick: (theme) => M.SetTheme({ theme }),
                    }),
                    KitButton(h, {
                      props: { type: "button" },
                      onPress: M.RestartSandbox(),
                    })
                      .class("nk-pg-icon")
                      .attrs({
                        "aria-label": "Reboot",
                        title: "Reboot Linux 7.x",
                      })
                      .children(
                        h.span.class("ic ic-refresh").attr("aria-hidden", "true"),
                        h.span.class("sr-only").children("Reboot"),
                      ),
                  ),
                ),
              h.div
                .class("nk-sb-cmds cv")
                .attr("style", revealDelay(60))
                .attr("role", "toolbar")
                .attr("aria-label", "Sandbox command shortcuts")
                .children(
                  ...SANDBOX_PRESETS.map((preset) =>
                    KitButton(h, {
                      props: { type: "button" },
                      onPress: M.RunSandboxCmd({ cmd: preset.cmd }),
                    })
                      .key(preset.cmd)
                      .class("nk-sb-chip")
                      .attrs({ title: preset.cmd })
                      .children(
                        h.span.class("nk-sb-chip-prompt").attr("aria-hidden", "true").children("›"),
                        h.span.children(preset.label),
                      ),
                  ),
                ),
              h.div
                .key("sandbox-term-wrap")
                .class("nk-sb-term-wrap cv")
                .attr("style", revealDelay(80))
                .children(
                  h.div
                    .key(`sandbox-${model.sandboxBootId}`)
                    .class("term-host")
                    .onMount(
                      MountLinuxSandbox({ bootId: model.sandboxBootId, theme: model.theme }).pipe(
                        Mount.map(({ status, ready }) => M.SandboxStatusUpdated({ status, ready })),
                      ),
                    ),
                ),
            )
        : h.div
            .key("sandbox-intro")
            .class("card glass cv")
            .attr("style", revealDelay(0))
            .children(
              h.h2.class("cv").attr("style", revealDelay(40)).children("Linux 7.x Sandbox"),
              h.p.class("cv").attr("style", revealDelay(80)).children(SANDBOX_INTRO),
              h.div.class("notice cv").attr("style", revealDelay(120)).children(SANDBOX_NOTICE),
              h.div
                .class("row cv")
                .attr("style", revealDelay(160))
                .children(
                  h.button
                    .class("copy")
                    .attr("type", "button")
                    .on("click", () => M.BootSandbox())
                    .children("Boot Linux 7.x"),
                  h.a
                    .class("more")
                    .attrs({
                      href: "https://github.com/pithings/unkernel",
                      target: "_blank",
                      rel: "noopener noreferrer",
                    })
                    .children("pithings/unkernel (GPL-2.0) ", h.u.children("→")),
                ),
            ),
    );
}
