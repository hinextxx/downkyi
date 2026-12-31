import { t } from "nsh/i18n";
import { coreText } from "./messages";
import { List, Text, View, computed, keymap, signal, type InputRef } from "nsh";
import { AlertDialog } from "nsh/base";
import type { BatchResultView, ProgressView, TaskView } from "downkyi/native";
import { Action, Check, Choice, DownloadProgress, ErrorMessage, Field, Section } from "./controls";
import { bytes } from "./format";

export type TaskCommand = "pause" | "start" | "retry";
function phaseName(phase: string) {
  switch (phase) {
    case "downloading": case "completed": case "canceled": case "queued":
    case "paused": case "pausing": case "failed": return t(`task.${phase}` as const);
    default: return phase;
  }
}
const canPause = (task: TaskView) => task.phase === "queued" || task.phase === "downloading";
const errorText = (cause: unknown) => String(cause).replace(/^Error: /, "");

function progressText(task: ProgressView) {
  const status = coreText(task.status);
  if (task.total <= 0) return status;
  const percent = Math.min(100, Math.floor(task.received / task.total * 100));
  // Keep both sizes and their units together when the progress line wraps.
  const sizes = `${bytes(task.received)} / ${bytes(task.total)}`.replaceAll(" ", "\u00a0");
  return `${status} · ${percent}% · ${sizes}`;
}

function speedText(task: ProgressView) {
  const rate = bytes(task.speed) + "/s";
  if (task.total <= task.received) return rate;
  const seconds = Math.ceil((task.total - task.received) / task.speed);
  const minutes = String(Math.floor(seconds / 60) % 60).padStart(2, "0");
  const time = (seconds >= 3600 ? Math.floor(seconds / 3600) + ":" : "") + minutes + ":" + String(seconds % 60).padStart(2, "0");
  return rate + " · " + t("prefs.eta", { time });
}

export function createQueueView() {
  return { query: signal(""), filter: signal("all"), collapsed: signal(new Set<string>()), oldestFirst: signal(false) };
}
function toggleKey(old: Set<string>, key: string) {
  const next = new Set(old);
  if (next.has(key)) next.delete(key); else next.add(key);
  return next;
}

/** Compact task controls; Rust owns durable state, this view owns filters and pending commands. */
export function TaskWorkspace(props: {
  tasks: TaskView[];
  progress?: ReadonlyMap<string, ProgressView>;
  blocked?: boolean;
  onReveal: (file: string) => Promise<void>;
  onRemoved?: () => Promise<void>;
  view?: ReturnType<typeof createQueueView>;
  onCommand: (command: TaskCommand, id: string) => Promise<void>;
  onBulk: (command: TaskCommand) => Promise<BatchResultView>;
  onOpen: (directory: string) => Promise<void>;
  onRemove: (id: string) => Promise<void>;
}) {
  const { query, filter, collapsed, oldestFirst } = props.view ?? createQueueView();
  const locale = () => t("app.locale");
  let search: InputRef | undefined;
  keymap.bind("mod+f", () => {
    if (props.blocked) return;
    search?.focus();
    search?.setSelection(0, query().length);
  });
  const live = (task: TaskView) => task.phase === "downloading" ? props.progress?.get(task.id) ?? task : task;
  const pending = signal(new Set<string>()), bulkBusy = signal(false), marked = signal(new Set<string>());
  const failure = signal(""), notice = signal("");
  const tasks = computed(() => {
    const needle = query().trim().toLowerCase();
    const matches = props.tasks.filter((t) => (filter() === "all" || t.phase === filter())
      && (!needle || [t.title, t.group, t.groupTitle].some((s) => s.toLowerCase().includes(needle))));
    return oldestFirst() ? matches.reverse() : matches;
  });
  const rows = computed(() => {
    const groups = new Map<string, TaskView[]>();
    for (const task of tasks()) {
      if (!groups.has(task.group)) groups.set(task.group, []);
      groups.get(task.group)!.push(task);
    }
    const result: (TaskView & { header?: number })[] = [];
    for (const [key, entries] of groups) {
      if (entries.length > 1) {
        result.push({ ...entries[0], id: "header:" + key, header: entries.length });
        if (collapsed().has(key)) continue;
      }
      result.push(...entries);
    }
    return result;
  });
  const visible = computed(() => rows().filter((row) => !row.header));
  const chosen = computed(() => visible().filter((row) => marked().has(row.id)));
  async function removeChosen() {
    const scope = chosen().slice();
    if (!scope.length || bulkBusy() || pending().size) return;
    bulkBusy.set(true); failure.set(""); notice.set("");
    try {
      const result = await AlertDialog.show({ title: t("task.removeMany", { count: scope.length }),
        description: t("task.removeManyHint"), actions: [
          { id: "cancel", label: t("common.cancel"), role: "cancel" }, { id: "remove", label: t("common.remove"), role: "destructive" },
        ] });
      if (result.action !== "remove") return;
      const failed: string[] = [], retained = new Set<string>();
      for (const row of scope) {
        try { await props.onRemove(row.id); }
        catch (cause) { retained.add(row.id); failed.push(row.title + " · " + coreText(errorText(cause))); }
      }
      if (retained.size < scope.length) await props.onRemoved?.();
      marked.set(retained); notice.set(t("task.removed", { count: scope.length - failed.length })); failure.set(failed.join("\n"));
    } catch (cause) { failure.set(errorText(cause)); }
    finally { bulkBusy.set(false); }
  }
  const eligible = (command: TaskCommand) => props.tasks.some((task) => command === "pause" ? canPause(task) : task.phase === (command === "start" ? "paused" : "failed"));
  const disabled = (id: string) => bulkBusy() || pending().has(id);

  async function run(id: string, action: () => Promise<void>) {
    if (disabled(id)) return;
    pending.update((old) => new Set([...old, id])); failure.set(""); notice.set("");
    try { await action(); } catch (cause) { failure.set(errorText(cause)); }
    finally { pending.update((old) => { const next = new Set(old); next.delete(id); return next; }); }
  }
  async function bulk(command: TaskCommand) {
    if (bulkBusy() || pending().size > 0) return;
    bulkBusy.set(true); failure.set(""); notice.set("");
    try {
      const result = await props.onBulk(command);
      notice.set(t(command === "pause" ? "task.pauseRequested" : command === "start" ? "task.started" : "task.retried", { count: result.changed }));
      failure.set(result.errors.map(coreText).join("\n"));
    } catch (cause) { failure.set(errorText(cause)); }
    finally { bulkBusy.set(false); }
  }
  async function remove(task: TaskView) {
    await run(task.id, async () => {
      const result = await AlertDialog.show({ title: t("task.removeOne", { title: task.title }),
        description: task.phase === "completed" ? t("task.keepFile") : t("task.removeFiles"),
        actions: [{ id: "cancel", label: t("common.cancel"), role: "cancel" }, { id: "remove", label: t("common.remove"), role: "destructive" }],
      });
      if (result.action === "remove") { await props.onRemove(task.id); await props.onRemoved?.(); }
    });
  }
  async function showError(task: TaskView) {
    await AlertDialog.show({ title: task.title, description: coreText(task.error) || t("task.retryHint"), actions: [{ id: "close", label: t("common.close"), role: "cancel" }] });
  }

  return <View class="flex-1 min-h-0 gap-3">
    <Section title={t("nav.tasks")}>
      <View class="flex-row items-end gap-3">
        <View class="flex-1"><Field inputRef={(ref) => { search = ref; }} label={t("task.search")} value={query()} onChange={(value) => { query.set(value); marked.set(new Set()); }} placeholder={t("task.query")} testID="task-search" /></View>
        <Choice label={t("task.filter")} value={filter()} onChange={(value) => { filter.set(value); marked.set(new Set()); }} items={[
          { value: "all", title: t("task.all") }, { value: "downloading", title: t("task.downloading") }, { value: "queued", title: t("task.queued") },
          { value: "paused", title: t("task.paused") }, { value: "completed", title: t("task.completed") }, { value: "failed", title: t("task.failed") },
        ]} />
        <Action label={oldestFirst() ? t("task.oldest") : t("task.newest")} size="small" onPress={() => oldestFirst.set(!oldestFirst())} />
      </View>
    </Section>
    <View class="flex-row flex-wrap gap-2 items-center">
      <Action label={t("task.startAll")} size="small" disabled={bulkBusy() || pending().size > 0 || !eligible("start")} onPress={() => { void bulk("start"); }} />
      <Action label={t("task.pauseAll")} size="small" disabled={bulkBusy() || pending().size > 0 || !eligible("pause")} onPress={() => { void bulk("pause"); }} />
      <Action label={t("task.retryAll")} size="small" disabled={bulkBusy() || pending().size > 0 || !eligible("retry")} onPress={() => { void bulk("retry"); }} />
      <If when={visible().length > 0}>
        <Check label={t("task.selectVisible")} checked={chosen().length === visible().length} disabled={bulkBusy()}
          onChange={(checked) => marked.set(new Set(checked ? visible().map((t) => t.id) : []))} />
        <If when={chosen().length > 0}>
          <Action label={t("task.removeSelected", { count: chosen().length })} size="small" danger disabled={bulkBusy() || !!pending().size} onPress={() => { void removeChosen(); }} />
        </If>
      </If>
      <If when={bulkBusy()}><Text class="text-muted-foreground text-xs">{t("task.working")}</Text></If>
    </View>
    <ErrorMessage text={failure()} />
    <If when={notice()}><Text class="text-muted-foreground text-xs">{notice()}</Text></If>
    <If when={tasks().length > 0} else={<View class="flex-1 justify-center items-center gap-2">
      <Text class="text-foreground">{props.tasks.length ? t("task.noMatch") : t("task.empty")}</Text>
      <Text class="text-muted-foreground text-sm">{props.tasks.length ? t("task.noResultsHint") : t("task.emptyHint")}</Text>
    </View>}>
      <List each={rows()} keyExtractor={(task) => task.id} estimatedItemSize={60} class="flex-1 min-h-0" testID="task-list">
        {(task) => <If when={task().header} else={<View class="flex-row gap-2 py-2 border-b border-border items-center">
          <View class="flex-1 min-w-0 gap-1">
            <Check label={task().title} lines={1} checked={marked().has(task().id)} disabled={bulkBusy()}
              onChange={() => marked.update((old) => toggleKey(old, task().id))} />
            <Text class="text-muted-foreground text-xs" style={{ numberOfLines: live(task()).total > 0 ? 2 : 1 }}>{progressText(live(task()))}</Text>
            <If when={task().phase === "downloading" && live(task()).speed > 0 && (!live(task()).total || live(task()).received < live(task()).total)}>
              <Text class="text-muted-foreground text-xs">{speedText(live(task()))}</Text>
            </If>
            <If when={live(task()).total > 0}><DownloadProgress label={t("task.progress", { title: task().title })} received={live(task()).received} total={live(task()).total} /></If>
            <If when={task().error}><Text class="text-destructive text-xs" style={{ numberOfLines: 1 }}>{coreText(task().error)}</Text></If>
          </View>
          <View class={locale().startsWith("zh") ? "w-16" : "w-24"}>
            <If when={task().phase === "failed"} else={<Text class="text-muted-foreground text-xs">{phaseName(task().phase)}</Text>}>
              <Action label={t("task.failedButton")} size="small" accessibilityLabel={t("task.viewError", { title: task().title })} onPress={() => { void showError(task()); }} />
            </If>
          </View>
          <View class="w-20">
            <If when={task().phase === "completed" && task().outputFile}>
              <Action label={t("task.reveal")} size="small" disabled={disabled(task().id)}
                accessibilityLabel={t("common.titleDetail", { title: t("task.reveal"), detail: task().title })}
                onPress={() => {
                  const row = task(), file = row.outputFile;
                  if (file) void run(row.id, async () => {
                    try { await props.onReveal(file); } catch { throw new Error(t("task.revealFailed")); }
                  });
                }} />
            </If>
            <If when={canPause(task()) || task().phase === "paused" || task().phase === "failed" || task().phase === "pausing"}>
              <Action label={task().phase === "failed" ? t("common.retry") : task().phase === "paused" ? t("task.start") : task().phase === "pausing" ? t("task.pausing") : t("task.pause")}
                accessibilityLabel={t("common.titleDetail", { title: task().phase === "failed" ? t("common.retry") : task().phase === "paused" ? t("task.start") : t("task.pause"), detail: task().title })} size="small"
                disabled={disabled(task().id) || task().phase === "pausing"} onPress={() => { void run(task().id, () => props.onCommand(canPause(task()) ? "pause" : task().phase === "failed" ? "retry" : "start", task().id)); }} />
            </If>
          </View>
          <View class={locale() === "ja" ? "w-28" : locale() === "en" ? "w-24" : "w-20"}><Action label={t("common.open")} size="small" accessibilityLabel={t("task.openFolder", { title: task().title })} disabled={disabled(task().id)} onPress={() => { void run(task().id, () => props.onOpen(task().outputDir)); }} /></View>
          <View class="w-24"><Action label={task().phase === "completed" ? t("task.removeEntry") : t("task.delete")} size="small" danger accessibilityLabel={t("task.removeLabel", { title: task().title })} disabled={disabled(task().id)} onPress={() => { void remove(task()); }} /></View>
        </View>}>
          <View class="flex-row items-center py-2 gap-2 border-b border-border">
            <Action label={collapsed().has(task().group) ? t("task.expand") : t("task.collapse")} size="small"
              onPress={() => { collapsed.update((old) => toggleKey(old, task().group)); marked.set(new Set()); }} />
            <Text class="flex-1 text-foreground font-semibold text-sm" style={{ numberOfLines: 1 }}>{task().groupTitle}</Text>
            <Text class="text-muted-foreground text-xs">{t("task.items", { count: task().header ?? 0 })}</Text>
          </View>
        </If>}
      </List>
    </If>
    <Text class="text-muted-foreground text-xs">{t("task.showing", { shown: tasks().length, total: props.tasks.length })}</Text>
  </View>;
}
