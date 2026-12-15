import { List, Text, View, computed, signal } from "nsh";
import { AlertDialog } from "nsh/base";
import type { BatchResultView, TaskView } from "downkyi/native";
import { Action, Check, Choice, DownloadProgress, ErrorMessage, Field, Section } from "./controls";
import { bytes } from "./format";

export type TaskCommand = "pause" | "start" | "retry";
const phaseNames: Record<string, string> = { queued: "等待中", downloading: "下载中", pausing: "暂停中", paused: "已暂停", completed: "已完成", failed: "失败", canceled: "已取消" };
const canPause = (task: TaskView) => task.phase === "queued" || task.phase === "downloading";
const errorText = (cause: unknown) => String(cause).replace(/^Error: /, "");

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
  view?: ReturnType<typeof createQueueView>;
  onCommand: (command: TaskCommand, id: string) => Promise<void>;
  onBulk: (command: TaskCommand) => Promise<BatchResultView>;
  onOpen: (directory: string) => Promise<void>;
  onRemove: (id: string) => Promise<void>;
}) {
  const { query, filter, collapsed, oldestFirst } = props.view ?? createQueueView();
  const pending = signal(new Set<string>()), bulkBusy = signal(false), marked = signal(new Set<string>());
  const failure = signal(""), notice = signal("");
  const tasks = computed(() => {
    const needle = query().trim().toLowerCase();
    const matches = props.tasks.filter((t) => (filter() === "all" || t.phase === filter())
      && [t.title, t.group, t.groupTitle].some((s) => s.toLowerCase().includes(needle)));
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
      const result = await AlertDialog.show({ title: "移除选中的 " + scope.length + " 项任务？",
        description: "已完成的文件会保留。未完成的任务会停止并清理临时文件。", actions: [
          { id: "cancel", label: "取消", role: "cancel" }, { id: "remove", label: "移除", role: "destructive" },
        ] });
      if (result.action !== "remove") return;
      const failed: string[] = [], retained = new Set<string>();
      for (const row of scope) {
        try { await props.onRemove(row.id); }
        catch (cause) { retained.add(row.id); failed.push(row.title + " · " + errorText(cause)); }
      }
      marked.set(retained); notice.set("已移除 " + (scope.length - failed.length) + " 项任务"); failure.set(failed.join("\n"));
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
      notice.set(`已${command === "pause" ? "请求暂停" : command === "start" ? "开始" : "重试"} ${result.changed} 项任务`);
      failure.set(result.errors.join("\n"));
    } catch (cause) { failure.set(errorText(cause)); }
    finally { bulkBusy.set(false); }
  }
  async function remove(task: TaskView) {
    await run(task.id, async () => {
      const result = await AlertDialog.show({ title: `移除“${task.title}”？`,
        description: task.phase === "completed" ? "已下载文件会保留。" : "下载将停止，已产生的任务文件会被清理。",
        actions: [{ id: "cancel", label: "取消", role: "cancel" }, { id: "remove", label: "移除", role: "destructive" }],
      });
      if (result.action === "remove") await props.onRemove(task.id);
    });
  }
  async function showError(task: TaskView) {
    await AlertDialog.show({ title: task.title, description: task.error || "下载失败，可使用重试继续。", actions: [{ id: "close", label: "关闭", role: "cancel" }] });
  }

  return <View class="flex-1 min-h-0 gap-3">
    <Section title="下载任务">
      <View class="flex-row items-end gap-3">
        <View class="flex-1"><Field label="搜索任务" value={query()} onChange={(value) => { query.set(value); marked.set(new Set()); }} placeholder="搜索标题、BV 或 AV 号" testID="task-search" /></View>
        <Choice label="任务状态" value={filter()} onChange={(value) => { filter.set(value); marked.set(new Set()); }} items={[
          { value: "all", title: "全部状态" }, { value: "downloading", title: "下载中" }, { value: "queued", title: "等待中" },
          { value: "paused", title: "已暂停" }, { value: "completed", title: "已完成" }, { value: "failed", title: "失败" },
        ]} />
        <Action label={oldestFirst() ? "最早优先" : "最新优先"} size="small" onPress={() => oldestFirst.set(!oldestFirst())} />
      </View>
    </Section>
    <View class="flex-row gap-2 items-center">
      <Action label="全部开始" size="small" disabled={bulkBusy() || pending().size > 0 || !eligible("start")} onPress={() => { void bulk("start"); }} />
      <Action label="全部暂停" size="small" disabled={bulkBusy() || pending().size > 0 || !eligible("pause")} onPress={() => { void bulk("pause"); }} />
      <Action label="重试失败" size="small" disabled={bulkBusy() || pending().size > 0 || !eligible("retry")} onPress={() => { void bulk("retry"); }} />
      <If when={visible().length > 0}>
        <Check label="全选可见" checked={chosen().length === visible().length} disabled={bulkBusy()}
          onChange={(checked) => marked.set(new Set(checked ? visible().map((t) => t.id) : []))} />
        <If when={chosen().length > 0}>
          <Action label={"移除所选 (" + chosen().length + ")…"} size="small" danger disabled={bulkBusy() || !!pending().size} onPress={() => { void removeChosen(); }} />
        </If>
      </If>
      <If when={bulkBusy()}><Text class="text-muted-foreground text-xs">正在处理全部任务…</Text></If>
    </View>
    <ErrorMessage text={failure()} />
    <If when={notice()}><Text class="text-muted-foreground text-xs">{notice()}</Text></If>
    <If when={tasks().length > 0} else={<View class="flex-1 justify-center items-center gap-2">
      <Text class="text-foreground">{props.tasks.length ? "没有匹配任务" : "暂无下载任务"}</Text>
      <Text class="text-muted-foreground text-sm">{props.tasks.length ? "调整搜索或任务状态筛选" : "通过“新建下载”添加内容"}</Text>
    </View>}>
      <List each={rows()} keyExtractor={(task) => task.id} estimatedItemSize={60} class="flex-1 min-h-0" testID="task-list">
        {(task) => <If when={task().header} else={<View class="flex-row gap-2 py-2 border-b border-border items-center">
          <View class="flex-1 min-w-0 gap-1">
            <Check label={task().title} lines={1} checked={marked().has(task().id)} disabled={bulkBusy()}
              onChange={() => marked.update((old) => toggleKey(old, task().id))} />
            <Text class="text-muted-foreground text-xs" style={{ numberOfLines: 1 }}>{task().status}{task().total > 0 ? ` · ${Math.min(100, Math.floor(task().received / task().total * 100))}% · ${bytes(task().received)} / ${bytes(task().total)}` : ""}</Text>
            <If when={task().total > 0}><DownloadProgress title={task().title} received={task().received} total={task().total} /></If>
            <If when={task().error}><Text class="text-destructive text-xs" style={{ numberOfLines: 1 }}>{task().error}</Text></If>
          </View>
          <View class="w-16">
            <If when={task().phase === "failed"} else={<Text class="text-muted-foreground text-xs">{phaseNames[task().phase] ?? task().phase}</Text>}>
              <Action label="失败…" size="small" accessibilityLabel={`查看错误：${task().title}`} onPress={() => { void showError(task()); }} />
            </If>
          </View>
          <View class="w-16">
            <If when={canPause(task()) || task().phase === "paused" || task().phase === "failed" || task().phase === "pausing"}>
              <Action label={task().phase === "failed" ? "重试" : task().phase === "paused" ? "开始" : task().phase === "pausing" ? "暂停中" : "暂停"}
                accessibilityLabel={`${task().phase === "failed" ? "重试" : task().phase === "paused" ? "开始" : "暂停"}：${task().title}`} size="small"
                disabled={disabled(task().id) || task().phase === "pausing"} onPress={() => { void run(task().id, () => props.onCommand(canPause(task()) ? "pause" : task().phase === "failed" ? "retry" : "start", task().id)); }} />
            </If>
          </View>
          <View class="w-20"><Action label="打开目录" size="small" accessibilityLabel={`打开目录：${task().title}`} disabled={disabled(task().id)} onPress={() => { void run(task().id, () => props.onOpen(task().outputDir)); }} /></View>
          <View class="w-24"><Action label={task().phase === "completed" ? "移除记录…" : "删除任务…"} size="small" danger accessibilityLabel={`移除：${task().title}`} disabled={disabled(task().id)} onPress={() => { void remove(task()); }} /></View>
        </View>}>
          <View class="flex-row items-center py-2 gap-2 border-b border-border">
            <Action label={collapsed().has(task().group) ? "展开" : "收起"} size="small"
              onPress={() => { collapsed.update((old) => toggleKey(old, task().group)); marked.set(new Set()); }} />
            <Text class="flex-1 text-foreground font-semibold text-sm" style={{ numberOfLines: 1 }}>{task().groupTitle}</Text>
            <Text class="text-muted-foreground text-xs">{task().header} 项</Text>
          </View>
        </If>}
      </List>
    </If>
    <Text class="text-muted-foreground text-xs">显示 {tasks().length} / {props.tasks.length} 项任务</Text>
  </View>;
}
