import { View } from "nsh";
import { PendingDownloads } from "./new-download-form";
import { draft } from "./new-download";
import { createQueueView, TaskWorkspace } from "./task-workspace";
import { backend, refresh, snapshot, taskProgress } from "./state";
import { Desktop } from "downkyi/native";

const view = createQueueView();

export function TasksPage(props: { blocked: boolean }) {
  return <View class="flex-1 min-h-0 gap-3">
    <PendingDownloads draft={draft} api={backend} refresh={refresh} />
    <TaskWorkspace view={view} progress={taskProgress()} blocked={props.blocked} tasks={snapshot()?.tasks ?? []}
      revision={snapshot()?.revision}
      loadPage={(query, phase, oldest, offset, limit) => backend.taskPage(query, phase, oldest, offset, limit)}
      groupMembers={(group) => backend.groupMembers(group)}
      onControl={async (command, ids, group) => {
        const result = await backend.controlTasks(command, ids, group);
        await refresh(); return result;
      }}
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
      onReveal={(file) => Desktop.revealFile(file)}
      onRemove={(id) => backend.remove(id)} onRemoved={refresh} />
  </View>;
}
