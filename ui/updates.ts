import { t } from "nsh/i18n";
import { effect, signal } from "nsh";
import { AlertDialog } from "nsh/base";
import { promptForUpdate, shellInfo } from "nsh/updater";
import { draft } from "./new-download";
import { error, ready, snapshot, toolBusy } from "./state";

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
    if (checking() || downloadsBusy() || toolBusy()) return;
    waiting.set(null);
    checking.set(true);
    // NSH owns skip/remind, verification, delta fallback and install on quit.
    void promptForUpdate({ quiet: request === "launch", locale: t("app.locale") })
      .catch(() => { if (request === "manual") error.set(t("update.error")); })
      .finally(() => checking.set(false));
  });
}

export async function requestUpdate() {
  if (!ready() || checking() || deferred()) return;
  if (!installedVersion) {
    await AlertDialog.show({ title: t("update.title"), description: t("update.packaged"),
      actions: [{ id: "close", label: t("common.ok"), role: "cancel" }] });
    return;
  }
  if (downloadsBusy() || toolBusy()) {
    const result = await AlertDialog.show({ title: t("update.ask"),
      description: t("update.idle"),
      actions: [{ id: "cancel", label: t("common.cancel"), role: "cancel" }, { id: "wait", label: t("update.defer") }] });
    if (result.action !== "wait" || checking()) return;
  }
  waiting.set("manual");
}
