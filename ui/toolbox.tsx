import { Clipboard, Scroll, Text, View, computed, createMotion, signal } from "nsh";
import { FileDialog } from "nsh/desktop";
import { t } from "nsh/i18n";
import { Desktop, type ToolRequest, type ToolResult } from "downkyi/native";
import { Action, ErrorMessage, Field, NavItem, Section, SectionTabs } from "./controls";
import { LabeledChoice } from "./download-options";
import { panelEnter } from "./motion";
import { backend, perform, toolBusy } from "./state";

// The job belongs to the application. Navigation must not lose its cancel button or its result.
const tab = signal("media");
const request = signal<ToolRequest>({ action: "inspect", source: "", audio: "", folder: "", format: "mp4" });
const result = signal<ToolResult | null>(null);
const failure = signal(""), stopping = signal(false);
const inspect = () => request().action === "inspect";
const merge = () => request().action === "merge";
const canStart = () => !toolBusy() && !!request().source.trim()
  && (inspect() || !!request().folder.trim()) && (!merge() || !!request().audio.trim());

function change(patch: Partial<ToolRequest>) {
  if (toolBusy()) return;
  request.set({ ...request(), ...patch });
  failure.set("");
  result.set(null);
}

async function start() {
  if (!canStart()) return;
  result.set(null); failure.set(""); toolBusy.set(true);
  try {
    const r = request();
    result.set(await backend.runTool({ ...r, source: r.source.trim(), audio: r.audio.trim(), folder: r.folder.trim() }));
  } catch (cause) { failure.set(String(cause)); }
  finally { stopping.set(false); toolBusy.set(false); }
}

async function cancel() {
  if (!toolBusy() || stopping()) return;
  stopping.set(true);
  try { await backend.cancelTool(); }
  catch (cause) { stopping.set(false); failure.set(String(cause)); }
}

type PathKey = "source" | "audio" | "folder";
function ToolPath(props: { field: PathKey; label: string }) {
  const folder = props.field === "folder";
  const edit = (path: string) => change({ [props.field]: path });
  async function pick() {
    try {
      const path = folder ? await FileDialog.openFolder({ title: props.label }) : await FileDialog.openFile({ title: props.label });
      if (!path) return;
      edit(path);
      if (props.field === "source" && !request().folder) {
        const end = Math.max(path.lastIndexOf("/"), path.lastIndexOf("\\"));
        if (end >= 0) change({ folder: path.slice(0, end + 1) });
      }
    } catch (cause) { failure.set(String(cause)); }
  }
  return <View class="flex-row items-end gap-2">
    <View class="flex-1 min-w-0">
      <Field testID={"tool-" + props.field} label={props.label} value={request()[props.field]}
        disabled={toolBusy()} onChange={edit} onSubmit={() => { void start(); }} />
    </View>
    <Action label={folder ? t("settings.choose") : t("tools.pick")} accessibilityLabel={t("common.titleDetail", {
      title: props.label, detail: folder ? t("settings.choose") : t("tools.pick"),
    })} disabled={toolBusy()} onPress={() => { void pick(); }} />
  </View>;
}

function hint() {
  switch (request().action) {
    case "split": return t("tools.hintSplit");
    case "extract": return t("tools.hintExtract");
    case "merge": return t("tools.hintMerge");
    case "remux": return t("tools.hintRemux");
    default: return t("tools.hintInspect");
  }
}

function MediaTools() {
  return <View class="gap-5">
    <View class="gap-2">
      <View class="flex-row gap-3">
        <LabeledChoice testID="tool-action" label={t("tools.operation")} value={request().action}
          items={[["inspect", t("tools.inspect")], ["extract", t("tools.extract")], ["split", t("tools.split")],
            ["merge", t("tools.merge")], ["remux", t("tools.remux")]]} disabled={toolBusy()}
          onChange={(action) => change({ action })} />
        <If when={merge() || request().action === "remux"}>
          <LabeledChoice testID="tool-format" label={t("tools.container")} value={request().format} disabled={toolBusy()}
            items={[["mp4", "MP4"], ["mkv", "MKV"]]} onChange={(format) => change({ format })} />
        </If>
      </View>
      <Text class="text-muted-foreground text-sm">{hint()}</Text>
    </View>
    <View class="gap-3">
      <ToolPath field="source" label={t("tools.source")} />
      <If when={merge()}><ToolPath field="audio" label={t("tools.secondary")} /></If>
      <If when={!inspect()}>
        <ToolPath field="folder" label={t("tools.folder")} />
        <Text class="text-muted-foreground text-sm">{t("tools.protect")}</Text>
      </If>
    </View>
    <View class="flex-row items-center gap-3">
      <Action primary testID="tool-run" disabled={!canStart()} label={toolBusy() ? t("tools.running") : inspect() ? t("tools.inspect") : t("tools.start")}
        onPress={() => { void start(); }} />
      <If when={toolBusy()}><Action disabled={stopping()} label={stopping() ? t("tools.cancelling") : t("common.cancel")} onPress={() => { void cancel(); }} /></If>
      <If when={result()?.files.length}><Action label={t("common.open")} onPress={() => { void perform(() => Desktop.openDirectory(request().folder.trim())); }} /></If>
    </View>
    <ErrorMessage text={failure()} />
    <If when={result()}>{(info) =>
      <Section title={inspect() ? t("tools.result") : t("tools.done")} compact>
        <View selectable class="gap-2">
          <Text class="text-foreground text-sm">{inspect() ? info().summary : info().files.join("\n")}</Text>
          <If when={info().video.length}><Text class="text-foreground text-sm">{t("common.titleDetail", { title: t("new.video"), detail: info().video.join("\n") })}</Text></If>
          <If when={info().audio.length}><Text class="text-foreground text-sm">{t("common.titleDetail", { title: t("new.audio"), detail: info().audio.join("\n") })}</Text></If>
        </View>
      </Section>
    }</If>
  </View>;
}

function IdConverter() {
  const input = signal(""), copied = signal(""), failed = signal(false);
  const output = computed(() => Desktop.convertId(input()));
  async function copy() {
    const id = output();
    if (!id) return;
    try {
      const status = await Clipboard.writeText(id);
      if (output() !== id) return;
      failed.set(status === "failed");
      if (status === "written") copied.set(id);
    } catch { if (output() === id) failed.set(true); }
  }
  return <View class="gap-3">
    <Field testID="video-id" label={t("tools.input")} placeholder="BV17x411w7KC / av170001" value={input()}
      onChange={(s) => { input.set(s); copied.set(""); failed.set(false); }} />
    <If when={input().trim() && !output()}><Text class="text-destructive text-sm">{t("tools.invalid")}</Text></If>
    <If when={output()}>
      <View class="flex-row items-center gap-4">
        <View selectable><Text class="text-foreground font-semibold">{output()}</Text></View>
        <Action label={copied() === output() ? t("tools.copied") : t("tools.copy")} onPress={() => { void copy(); }} />
      </View>
      <If when={failed()}><Text class="text-destructive text-sm">{t("tools.copyError")}</Text></If>
    </If>
  </View>;
}

export function ToolboxPage() {
  const enter = createMotion({ enter: panelEnter });
  return <View class="flex-1 min-h-0 max-w-3xl gap-5" style={enter.style}>
    <SectionTabs>
      <NavItem label={t("tools.media")} selected={tab() === "media"} onPress={() => tab.set("media")} />
      <NavItem label={t("tools.ids")} selected={tab() === "ids"} onPress={() => tab.set("ids")} />
    </SectionTabs>
    <Scroll class="flex-1"><If when={tab() === "media"} else={<IdConverter />}><MediaTools /></If></Scroll>
  </View>;
}
