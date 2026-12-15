import { View } from "nsh";
import { PendingDownloads } from "./new-download-form";
import { draft } from "./new-download";
import { createQueueView, TaskWorkspace } from "./task-workspace";
import { backend, refresh, snapshot } from "./state";
import { Desktop } from "downkyi/native";

const view = createQueueView();

export function TasksPage() {
  return <View class="flex-1 min-h-0 gap-3">
    <PendingDownloads draft={draft} api={backend} refresh={refresh} />
    <TaskWorkspace view={view} tasks={snapshot()?.tasks ?? []}
    onCommand={async (command, id) => {
      if (command === "pause") await backend.pause(id);
      else await backend.resume(id);
      await refresh();
    }}
    onBulk={async (command) => {
      const result = command === "pause" ? await backend.pauseAll() : command === "start" ? await backend.startAll() : await backend.retryFailed();
      await refresh(); return result;
    }}
    onOpen={(directory) => Desktop.openDirectory(directory)}
    onRemove={async (id) => { await backend.remove(id); await refresh(); }} />
  </View>;
}
