import "../../ui/theme";
import { Text, View, mount, signal } from "nsh";
import type { ProgressView, TaskView } from "downkyi/native";
import { TaskWorkspace, type TaskCommand } from "../../ui/task-workspace";
import { Action } from "../../ui/controls";

function Fixture() {
  const tasks = signal<TaskView[]>(Array.from({ length: 40 }, (_, i) => ({
    id: String(i + 1), title: ["01 下载中", "02 已暂停", "03 失败", "04 已完成", "05 等待"][i] ?? `${String(i + 1).padStart(2, "0")} 分集标题`,
    phase: ["downloading", "paused", "failed", "completed", "queued"][i] ?? "paused",
    status: i === 0 ? "正在下载媒体" : "等待操作", error: i === 2 ? "连接已中断，检查点已保留，可以重试" : "",
    speed: i === 0 ? 2 * 1024 * 1024 : 0, received: i === 0 ? 32 * 1024 * 1024 : 0, total: i === 0 ? 64 * 1024 * 1024 : 0,
    group: "av123", groupTitle: "示例视频", quality: 80, outputFile: i === 3 ? "/downloads/示例视频/04.mp4" : null, outputDir: "/downloads/示例视频",
  })));
  const progress = signal(new Map<string, ProgressView>());
  const last = signal("无操作"), hold = signal(false), calls = signal(0);
  let release: (() => void) | undefined;
  const eligible = (command: TaskCommand, task: TaskView) => command === "pause" ? task.phase === "queued" || task.phase === "downloading" : task.phase === (command === "start" ? "paused" : "failed");
  return <View class="flex-1 flex-row bg-background">
    <View class="w-48 p-4 border-r border-border bg-sidebar"><Text class="text-sidebar-foreground text-lg font-semibold px-3 py-3">DownKyi</Text><Text class="text-sidebar-foreground text-sm px-3 py-2">下载任务</Text></View>
    <View class="flex-1 min-w-0 min-h-0 p-6 gap-2">
    <TaskWorkspace tasks={tasks()} progress={progress()}
      onCommand={async (command, id) => {
        last.set(`${command}:${id}`);
        tasks.update((all) => all.map((task) => task.id === id ? { ...task, phase: command === "pause" ? "paused" : "queued", error: "" } : task));
      }}
      onBulk={async (command) => {
        calls.update((n) => n + 1); last.set(`${command}:all`);
        if (hold()) await new Promise<void>((resolve) => { release = resolve; });
        const changed = tasks().filter((task) => eligible(command, task)).length;
        tasks.update((all) => all.map((task) => eligible(command, task) ? { ...task, phase: command === "pause" ? "paused" : "queued", error: "" } : task));
        return { changed, errors: [] };
      }}
      onReveal={async (file) => { last.set("reveal:" + file); }}
      onOpen={async (directory) => { last.set(`open:${directory}`); }}
      onRemove={async (id) => { last.set(`remove:${id}`); tasks.update((all) => all.filter((t) => t.id !== id)); }} />
    <Text class="text-muted-foreground text-xs">{last()} · 批量调用 {calls()}</Text>
    <View class="flex-row gap-2">
      <Action label="接收进度" size="small" onPress={() => progress.set(new Map([["1",
        { id: "1", status: "正在下载媒体", received: 48 * 1024 * 1024, total: 64 * 1024 * 1024, speed: 1024 * 1024 },
      ]]))} />
      <Action label="等待批量完成" size="small" onPress={() => hold.set(true)} />
      <Action label="完成批量操作" size="small" onPress={() => { release?.(); release = undefined; hold.set(false); }} />
    </View>
    </View>
  </View>;
}
mount(Fixture);
