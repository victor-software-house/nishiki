import { Mount } from "@effect/ui";
import type { Html } from "@effect/ui/html";
import type { WorkbenchModelType, WorkbenchMsgType } from "@/app/model";
import { WorkbenchMsg } from "@/app/model";
import { revealDelay, SANDBOX_INTRO, SANDBOX_NOTICE } from "@/app/options";
import type { SelectOption } from "@/components/ui";
import { FluidBadge, FluidButton, FluidSelect } from "@/components/ui";
import { MountLinuxSandbox } from "@/sandbox/sandbox-mount";

const M = WorkbenchMsg;

export function SandboxTab(h: Html.H<WorkbenchMsgType>, model: WorkbenchModelType) {
  const themeOptions: Array<SelectOption> = model.themes.map((t) => ({ value: t, label: t }));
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
                .class("strip cv")
                .attr("style", revealDelay(40))
                .children(
                  h.div.class("dots").attr("aria-hidden", "true").children(h.i, h.i, h.i),
                  h.div.class("path").children(h.b.children("Linux 7.x"), " on WebAssembly"),
                  FluidBadge(h, {
                    text: model.sandboxStatus,
                    tone: model.sandboxReady ? "good" : "neutral",
                    dot: true,
                  }),
                  h.div.class("where cmds").children(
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
                    FluidButton(h, {
                      label: "nishiki --help",
                      variant: "ghost",
                      onPress: M.RunSandboxCmd({ cmd: "nishiki --help" }),
                    }),
                    FluidButton(h, {
                      label: "demo.rs",
                      variant: "ghost",
                      onPress: M.RunSandboxCmd({ cmd: "nishiki /work/demo.rs" }),
                    }),
                    FluidButton(h, {
                      label: "Pipe + Detect",
                      variant: "ghost",
                      onPress: M.RunSandboxCmd({ cmd: "cat /work/demo.ts | nishiki --detect" }),
                    }),
                    FluidButton(h, {
                      label: "ls -la",
                      variant: "ghost",
                      onPress: M.RunSandboxCmd({ cmd: "ls -la /work" }),
                    }),
                    FluidButton(h, {
                      label: "Reboot",
                      variant: "secondary",
                      onPress: M.RestartSandbox(),
                    }),
                  ),
                ),
              h.div
                .key(`sandbox-${model.sandboxBootId}`)
                .class("term-host cv")
                .attr("style", revealDelay(80))
                .onMount(
                  MountLinuxSandbox({ bootId: model.sandboxBootId, theme: model.theme }).pipe(
                    Mount.map(({ status, ready }) => M.SandboxStatusUpdated({ status, ready })),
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
