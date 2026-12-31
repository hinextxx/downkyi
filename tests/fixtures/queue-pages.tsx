import "../../ui/theme";
import { Text, View, mount, signal } from "nsh";
import type { TaskView } from "downkyi/native";
import { TaskWorkspace } from "../../ui/task-workspace";

function Fixture() {
  const records = signal<TaskView[]>(Array.from({ length: 101 }, (_, i) => ({
    id: String(i), title: i === 1 ? "另一部作品" : `分集 ${i + 1}`,
    group: i === 1 ? "other" : "series", groupTitle: i === 1 ? "另一部作品" : "示例剧集",
    phase: i === 100 ? "failed" : i < 2 ? "queued" : i === 2 ? "paused" : "completed",
    queuePosition: i < 2 ? 2 - i : null,
    quality: 80, total: 0, received: 0, speed: 0, outputDir: "/downloads", status: "", error: "",
  })));
  const result = signal("idle");
  let confirmations = 0;
  return <View class="flex-1 p-4 bg-background">
    <TaskWorkspace tasks={records().filter((row) => row.phase !== "completed")}
      loadPage={async (query, phase, oldest, offset, limit) => {
        const all = records();
        const matches = all.filter((row) => (phase === "all" || row.phase === phase) && row.title.includes(query));
        if (oldest) matches.reverse();
        return { total: matches.length, tasks: matches.slice(offset, offset + limit).map((row) => {
          const group = all.filter((other) => other.group === row.group);
          return { ...row, groupTotal: group.length, groupCompleted: group.filter((item) => item.phase === "completed").length };
        }) };
      }}
      groupMembers={async (group) => {
        const ids = records().filter((row) => row.group === group).map((row) => row.id);
        // An episode joins the series after membership is frozen for the second confirmation.
        if (++confirmations === 2) records.update((rows) => [...rows, {
          ...rows[0], id: "late", title: "新加入的分集", phase: "paused", queuePosition: null,
        }]);
        return ids;
      }}
      onControl={async (command, ids, group) => {
        result.set([command, group || "ids", ids.length > 3 ? String(ids.length) : ids.join(",")].join("/"));
        if (command === "remove") records.update((all) => all.filter((row) => !ids.includes(row.id)));
        return { changed: group ? 1 : ids.length, errors: [] };
      }}
      onBulk={async () => ({ changed: 0, errors: [] })}
      onCommand={async () => {}} onOpen={async () => {}} onReveal={async () => {}} onRemove={async () => {}} />
    <Text class="text-foreground">{result()}</Text>
  </View>;
}
mount(Fixture);
