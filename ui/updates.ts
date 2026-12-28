import { effect, signal } from "nsh";
import { AlertDialog } from "nsh/base";
import { promptForUpdate, shellInfo } from "nsh/updater";
import { draft } from "./new-download";
import { error, ready, snapshot } from "./state";

export const installedVersion = shellInfo().version;
const waiting = signal<"launch" | "manual" | null>(null);
export const checking = signal(false);
export const deferred = () => waiting() === "manual";

export function downloadsBusy() {
  return draft.stage() === "enqueueing" || draft.preparing() > 0 || !!snapshot()?.tasks.some((task) =>
    ["queued", "downloading", "pausing"].includes(task.phase));
}

// Own this effect at the application root, so navigation never repeats the check.
export function watchUpdates() {
  if (!installedVersion) return;
  waiting.set("launch");
  effect(() => {
    const request = waiting();
    if (!request || !ready()) return;
    if (request === "launch" && !snapshot()?.settings.checkUpdatesOnLaunch) {
      waiting.set(null);
      return;
    }
    if (checking() || downloadsBusy()) return;
    waiting.set(null);
    checking.set(true);
    // NSH owns skip/remind, verification, delta fallback and install on quit.
    void promptForUpdate({ quiet: request === "launch", locale: "zh-CN" })
      .catch(() => { if (request === "manual") error.set("无法检查更新，请稍后重试。"); })
      .finally(() => checking.set(false));
  });
}

export async function requestUpdate() {
  if (!ready() || checking() || deferred()) return;
  if (!installedVersion) {
    await AlertDialog.show({ title: "检查更新", description: "请在打包后的 DownKyi 中检查更新。",
      actions: [{ id: "close", label: "知道了", role: "cancel" }] });
    return;
  }
  if (downloadsBusy()) {
    const result = await AlertDialog.show({ title: "下载完成后检查更新？",
      description: "等下载和合并任务结束或暂停后，再检查新版本。",
      actions: [{ id: "cancel", label: "取消", role: "cancel" }, { id: "wait", label: "稍后检查" }] });
    if (result.action !== "wait" || checking()) return;
  }
  waiting.set("manual");
}
