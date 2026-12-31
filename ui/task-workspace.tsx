import { t } from "nsh/i18n";
import { coreText } from "./messages";
import { List, Text, View, batch, computed, effect, keymap, resource, signal, type InputRef } from "nsh";
import { AlertDialog } from "nsh/base";
import type { BatchResultView, ProgressView, TaskView } from "downkyi/native";
import { Action, Check, Choice, DownloadProgress, ErrorMessage, Field, Section } from "./controls";
import { bytes } from "./format";
import { TaskMenu, accepts, type QueueCommand, type TaskCommand } from "./task-menu";

export type { TaskCommand } from "./task-menu";
const pageSize = 100;
function phaseName(phase: string) {
  switch (phase) {
    case "downloading": case "completed": case "canceled": case "queued":
    case "paused": case "pausing": case "failed": return t(`task.${phase}` as const);
    default: return phase;
  }
}
const canPause = (task: TaskView) => accepts("pause", task);
const errorText = (cause: unknown) => String(cause).replace(/^Error: /, "");

function progressText(task: ProgressView, position?: number | null) {
  const status = position ? t("queue.position", { n: position }) : coreText(task.status);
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
  return { query: signal(""), filter: signal("all"), collapsed: signal(new Set<string>()), oldestFirst: signal(false), offset: signal(0) };
}
function toggleKey(old: Set<string>, key: string) {
  const next = new Set(old);
  if (next.has(key)) next.delete(key); else next.add(key);
  return next;
}

/** Compact task controls; Rust owns durable state, this view owns filters and pending commands. */
export function TaskWorkspace(props: {
  tasks: TaskView[];
  revision?: number;
  loadPage?: (query: string, phase: string, oldest: boolean, offset: number, limit: number) => Promise<{ tasks: TaskView[]; total: number }>;
  groupMembers?: (group: string) => Promise<string[]>;
  onControl?: (command: QueueCommand, ids: string[], group: string) => Promise<BatchResultView>;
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
  const { query, filter, collapsed, oldestFirst, offset } = props.view ?? createQueueView();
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
  const busy = () => bulkBusy() || pending().size > 0;
  function navigate(to: number, change?: () => void) {
    batch(() => {
      marked.set(new Set()); offset.set(to); change?.();
    });
  }
  // Keep typing responsive and avoid scanning history on every keystroke.
  const searchTerm = signal(query().trim());
  const typing = () => !!props.loadPage && query().trim() !== searchTerm();
  effect(() => {
    if (!typing()) return;
    const text = query().trim();
    const timer = setTimeout(() => searchTerm.set(text), 150);
    return () => clearTimeout(timer);
  });
  // The full app asks Turso for one page. A byte update never reloads history.
  // Keep the last usable page through a refresh, but never across a change of filter.
  const criteria = computed(() => ({ query: searchTerm(), phase: filter(), oldest: oldestFirst(), offset: offset() }));
  const page = resource(() => props.loadPage && !typing() ? {
    load: props.loadPage, criteria: criteria(), revision: props.revision, active: props.tasks,
  } : null, async ({ load, criteria: request }, { signal }) => {
    const result = await load(request.query, request.phase, request.oldest, request.offset, pageSize);
    // Removing the last item on the last page goes back to the new last page.
    if (!signal.aborted && request.offset > 0 && request.offset >= result.total) {
      navigate(Math.max(0, Math.ceil(result.total / pageSize) - 1) * pageSize);
    }
    return { ...result, request };
  });
  const current = () => !typing() && page()?.request === criteria() ? page() : undefined;
  const tasks = computed(() => {
    if (props.loadPage) return current()?.tasks ?? [];
    const needle = query().trim().toLowerCase();
    const matches = props.tasks.filter((t) => (filter() === "all" || t.phase === filter())
      && (!needle || [t.title, t.group, t.groupTitle].some((s) => s.toLowerCase().includes(needle))));
    return oldestFirst() ? matches.reverse() : matches;
  });
  const total = () => current()?.total ?? props.tasks.length;
  const groupCounts = computed(() => {
    const byGroup = new Map<string, { total: number; completed: number }>();
    if (!props.loadPage) for (const task of props.tasks) {
      const counts = byGroup.get(task.group) ?? { total: 0, completed: 0 };
      counts.total++; if (task.phase === "completed") counts.completed++;
      byGroup.set(task.group, counts);
    }
    return byGroup;
  });
  const rows = computed(() => {
    const groups = new Map<string, TaskView[]>();
    for (const task of tasks()) {
      if (!groups.has(task.group)) groups.set(task.group, []);
      groups.get(task.group)!.push(task);
    }
    const result: (TaskView & { header?: number })[] = [];
    for (const [key, entries] of groups) {
      const group = groupCounts().get(key), count = entries[0].groupTotal ?? group?.total ?? entries.length;
      if (count > 1) {
        result.push({ ...entries[0], id: "header:" + key, header: count,
          groupCompleted: entries[0].groupCompleted ?? group?.completed ?? 0 });
        if (collapsed().has(key)) continue;
      }
      result.push(...entries);
    }
    return result;
  });
  const visible = computed(() => rows().filter((row) => !row.header));
  const chosen = computed(() => visible().filter((row) => marked().has(row.id)));
  const eligible = (command: TaskCommand) => props.tasks.some((task) => accepts(command, task));
  const disabled = (id: string) => bulkBusy() || pending().has(id);

  async function run(id: string, action: () => Promise<void>) {
    if (disabled(id)) return;
    pending.update((old) => new Set([...old, id])); failure.set(""); notice.set("");
    try { await action(); } catch (cause) { failure.set(errorText(cause)); }
    finally { pending.update((old) => { const next = new Set(old); next.delete(id); return next; }); }
  }
  async function bulk(command: QueueCommand, action: () => Promise<BatchResultView | undefined>) {
    if (busy()) return;
    bulkBusy.set(true); failure.set(""); notice.set("");
    try {
      const result = await action();
      if (!result) return;
      const messages = { pause: "task.pauseRequested", start: "task.started", retry: "task.retried",
        first: "queue.moved", remove: "task.removed" } as const;
      notice.set(t(messages[command], { count: result.changed }));
      const errors = result.errors.slice(0, 2).map(coreText);
      if (result.errors.length > 2) errors.push(t("queue.moreErrors", { count: result.errors.length - 2 }));
      failure.set(errors.join("\n"));
    } catch (cause) { failure.set(errorText(cause)); }
    finally { bulkBusy.set(false); }
  }
  function all(command: TaskCommand) {
    void bulk(command, () => props.onBulk(command));
  }
  function scoped(command: QueueCommand, group?: TaskView, selection = chosen()) {
    const target = group?.group ?? "";
    if (!target && !selection.length) return;
    void bulk(command, async () => {
      let ids = target ? [] : selection.map((row) => row.id);
      if (command === "remove") {
        // Confirm and delete the same IDs even if another batch joins the group.
        if (target) ids = props.groupMembers ? await props.groupMembers(target)
          : props.tasks.filter((task) => task.group === target).map((task) => task.id);
        if (!ids.length) return;
        const result = await AlertDialog.show({
          title: group ? t("queue.confirmGroup", { title: group.groupTitle, count: ids.length }) : t("task.removeMany", { count: ids.length }),
          description: (group ? t("queue.allPages") + "\n" : "") + t("task.removeManyHint"),
          actions: [{ id: "cancel", label: t("common.cancel"), role: "cancel" }, { id: "remove", label: t("common.remove"), role: "destructive" }],
        });
        if (result.action !== "remove") return;
      }
      if (props.onControl) return props.onControl(command, ids, command === "remove" ? "" : target);
      if (command !== "remove") return;
      const errors: string[] = [];
      for (const id of ids) {
        try { await props.onRemove(id); } catch (cause) { errors.push(errorText(cause)); }
      }
      if (errors.length < ids.length) await props.onRemoved?.();
      return { changed: ids.length - errors.length, errors };
    });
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
        <View class="flex-1"><Field inputRef={(ref) => { search = ref; }} label={t("task.search")} value={query()} onChange={(value) => navigate(0, () => query.set(value))} placeholder={t("task.query")} testID="task-search" /></View>
        <Choice label={t("task.filter")} value={filter()} onChange={(value) => navigate(0, () => filter.set(value))} items={[
          { value: "all", title: t("task.all") }, { value: "downloading", title: t("task.downloading") }, { value: "queued", title: t("task.queued") },
          { value: "paused", title: t("task.paused") }, { value: "completed", title: t("task.completed") }, { value: "failed", title: t("task.failed") },
        ]} />
        <Action label={oldestFirst() ? t("task.oldest") : t("task.newest")} size="small" onPress={() => navigate(0, () => oldestFirst.set(!oldestFirst()))} />
      </View>
    </Section>
    <View class="flex-row flex-wrap gap-2 items-center">
      <Action label={t("task.startAll")} size="small" disabled={busy() || !eligible("start")} onPress={() => all("start")} />
      <Action label={t("task.pauseAll")} size="small" disabled={busy() || !eligible("pause")} onPress={() => all("pause")} />
      <Action label={t("task.retryAll")} size="small" disabled={busy() || !eligible("retry")} onPress={() => all("retry")} />
      <If when={visible().length > 0}>
        <Check label={t("task.selectVisible")} checked={chosen().length === visible().length} disabled={bulkBusy()}
          onChange={(checked) => marked.set(new Set(checked ? visible().map((t) => t.id) : []))} />
        <If when={chosen().length > 0}>
          <If when={!!props.onControl}>
            <TaskMenu tasks={chosen()} disabled={busy()} onChoose={(command) => scoped(command)} />
          </If>
          <Action label={t("task.removeSelected", { count: chosen().length })} size="small" danger disabled={busy()} onPress={() => scoped("remove")} />
        </If>
      </If>
      <If when={bulkBusy()}><Text class="text-muted-foreground text-xs">{t("queue.working")}</Text></If>
    </View>
    <If when={!!page.error()}>
      <View class="flex-row items-center gap-2">
        <View class="flex-1"><ErrorMessage text={errorText(page.error())} /></View>
        <Action label={t("common.retry")} size="small" onPress={page.refetch} disabled={page.loading()} />
      </View>
    </If>
    <ErrorMessage text={failure()} />
    <If when={notice()}><Text class="text-muted-foreground text-xs">{notice()}</Text></If>
    <If when={tasks().length > 0} else={<View class="flex-1 justify-center items-center gap-2">
      <If when={!page.error()}>
        <If when={typing() || page.loading()} else={<>
          <Text class="text-foreground">{query().trim() || filter() !== "all" ? t("task.noMatch") : t("task.empty")}</Text>
          <Text class="text-muted-foreground text-sm">{query().trim() || filter() !== "all" ? t("task.noResultsHint") : t("task.emptyHint")}</Text>
        </>}>
          <Text class="text-muted-foreground text-sm">{t("queue.loading")}</Text>
        </If>
      </If>
    </View>}>
      <List each={rows()} keyExtractor={(task) => task.id} estimatedItemSize={60} class="flex-1 min-h-0" testID="task-list">
        {(task) => <If when={task().header} else={<View class="flex-row gap-2 py-2 border-b border-border items-center">
          <View class="flex-1 min-w-0 gap-1">
            <Check label={task().title} lines={1} checked={marked().has(task().id)} disabled={bulkBusy()}
              onChange={() => marked.update((old) => toggleKey(old, task().id))} />
            <Text class="text-muted-foreground text-xs" style={{ numberOfLines: live(task()).total > 0 ? 2 : 1 }}>
              {progressText(live(task()), task().phase === "queued" ? task().queuePosition : null)}
            </Text>
            <If when={task().phase === "downloading" && live(task()).speed > 0 && (!live(task()).total || live(task()).received < live(task()).total)}>
              <Text class="text-muted-foreground text-xs">{speedText(live(task()))}</Text>
            </If>
            <If when={live(task()).total > 0}><DownloadProgress label={t("task.progress", { title: task().title })} received={live(task()).received} total={live(task()).total} /></If>
            <If when={task().error}><Text class="text-destructive text-xs" style={{ numberOfLines: 1 }}>{coreText(task().error)}</Text></If>
          </View>
          <View class={locale().startsWith("zh") ? "w-20" : locale() === "en" ? "w-28" : "w-24"}>
            <If when={task().phase === "failed"} else={<If when={!!props.onControl && task().phase === "queued" && task().queuePosition !== 1}
              else={<Text class="text-muted-foreground text-xs">{phaseName(task().phase)}</Text>}>
              <Action label={t("queue.first")} size="small" disabled={busy()}
                accessibilityLabel={t("common.titleDetail", { title: t("queue.first"), detail: task().title })}
                onPress={() => scoped("first", undefined, [task()])} />
            </If>}>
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
              onPress={() => {
                const key = task().group;
                marked.set(new Set(chosen().filter((row) => row.group !== key).map((row) => row.id)));
                collapsed.update((old) => toggleKey(old, key));
              }} />
            <Text class="flex-1 text-foreground font-semibold text-sm" style={{ numberOfLines: 1 }}>{task().groupTitle}</Text>
            <Text class="text-muted-foreground text-xs">{t("queue.done", { done: task().groupCompleted ?? 0, total: task().header ?? 0 })}</Text>
            <If when={!!props.onControl}>
              <TaskMenu group={task()} tasks={props.tasks} disabled={busy()} onChoose={(command) => scoped(command, task())} />
            </If>
          </View>
        </If>}
      </List>
    </If>
    <If when={!props.loadPage || current()}>
      <If when={!!props.loadPage && total() > pageSize} else={
        <Text class="text-muted-foreground text-xs">{t("task.showing", { shown: tasks().length, total: total() })}</Text>
      }>
        <View class="flex-row gap-2 items-center">
          <Text class="flex-1 text-muted-foreground text-xs">{t("queue.page", { page: 1 + offset() / pageSize, pages: Math.ceil(total() / pageSize), total: total() })}</Text>
          <Action label={t("library.prev")} size="small" disabled={busy() || !offset()} onPress={() => navigate(offset() - pageSize)} />
          <Action label={t("library.next")} size="small" disabled={busy() || offset() + pageSize >= total()} onPress={() => navigate(offset() + pageSize)} />
        </View>
      </If>
    </If>
  </View>;
}
