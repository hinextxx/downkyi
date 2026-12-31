import { t } from "nsh/i18n";
import { cleanup, effect, signal } from "nsh";
import { AlertDialog } from "nsh/base";
import { promptForUpdate, shellInfo } from "nsh/updater";
import { UpdatePromptUi, type UpdateOffer } from "downkyi/native";
import { draft } from "./new-download";
import { error, ready, snapshot, toolBusy } from "./state";

export const installedVersion = shellInfo().version;
export const updateOffer = signal<UpdateOffer | null>(null);
const check = signal<"launch" | "manual" | "checking" | null>(null);
export const checking = () => check() === "checking";
export const deferred = () => check() === "manual";

export function downloadsBusy() {
  return draft.stage() === "enqueueing" || draft.preparing() > 0 || !!snapshot()?.tasks.some((task) =>
    ["queued", "downloading", "pausing"].includes(task.phase));
}

// Own this effect at the application root, so navigation never repeats the check.
export function watchUpdates() {
  if (!installedVersion) return;
  let disposed = false;
  cleanup(() => { disposed = true; });
  check.set("launch");
  effect(() => {
    const request = check();
    if (!request || request === "checking" || !ready()) return;
    const quiet = request === "launch";
    const skip = quiet && !snapshot()?.settings.checkUpdatesOnLaunch;
    if (!skip && (downloadsBusy() || toolBusy())) return;
    // Start after the reactive pass. Invalidate the request if work resumes first.
    let stale = false;
    queueMicrotask(async () => {
      if (stale) return;
      if (skip) { check.set(null); return; }
      check.set("checking");
      try {
        // NSH still owns quiet checks, skipped versions and automatic installation.
        await promptForUpdate({ quiet, locale: t("app.locale") });
        const offer = await UpdatePromptUi.pending();
        if (!disposed) updateOffer.set(offer);
      } catch {
        if (!disposed && !quiet) error.set(t("update.error"));
      } finally {
        if (!disposed) check.set(null);
      }
    });
    return () => { stale = true; };
  });
}

export async function requestUpdate() {
  if (!ready() || checking() || deferred() || updateOffer()) return;
  if (!installedVersion) {
    await AlertDialog.show({ title: t("update.title"), description: t("update.packaged"),
      actions: [{ id: "close", label: t("common.ok"), role: "cancel" }] });
    return;
  }
  if (downloadsBusy() || toolBusy()) {
    const result = await AlertDialog.show({ title: t("update.ask"),
      description: t("update.idle"),
      actions: [{ id: "cancel", label: t("common.cancel"), role: "cancel" }, { id: "wait", label: t("update.defer") }] });
    if (result.action !== "wait" || checking() || updateOffer()) return;
  }
  check.set("manual");
}
