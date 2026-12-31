import { Notifications, cleanup, effect, signal, type NotificationsModule } from "nsh";
import { t } from "nsh/i18n";

type Service = Pick<NotificationsModule, "requestPermission" | "permission" | "show" | "on">;
type ReadState = () => { completed: number; settings: { notifyCompleted: boolean } } | null;
const id = "downkyi-completed";
export const notificationIssue = signal<"denied" | "unavailable" | null>(null);

// Only ask from a user gesture. A refused notification must never fail a download.
export async function allowNotifications(service: Service = Notifications) {
  try {
    const permission = await service.requestPermission();
    if (permission === "granted") { notificationIssue.set(null); return true; }
    notificationIssue.set(permission === "unavailable" ? "unavailable" : "denied");
  } catch { notificationIssue.set("unavailable"); }
  return false;
}

async function notify(count: number, snapshot: ReadState, service: Service) {
  try {
    const permission = await service.permission();
    if (!snapshot()?.settings.notifyCompleted) return;
    if (permission !== "granted") {
      notificationIssue.set(permission === "unavailable" ? "unavailable" : "denied");
      return;
    }
    // Keep filenames, account names and paths off the lock screen.
    const shown = await service.show({ id, title: "DownKyi", silent: true,
      body: count === 1 ? t("notify.one") : t("notify.many", { count }) });
    notificationIssue.set(shown ? null : "unavailable");
  } catch { notificationIssue.set("unavailable"); }
}

// Only durable transitions in this process increment the counter. Pagination,
// removing a row and restoring old history cannot generate a notification.
export function watchCompletions(snapshot: ReadState, openDownloads: () => void, service: Service = Notifications) {
  let last = 0, pending = 0;
  let timer: ReturnType<typeof setTimeout> | undefined;
  function cancel() {
    if (timer !== undefined) clearTimeout(timer);
    timer = undefined;
    pending = 0;
  }
  cleanup(cancel);
  effect(() => {
    const state = snapshot();
    if (!state) return;
    const change = state.completed - last;
    last = state.completed;
    if (!state.settings.notifyCompleted) { cancel(); return; }
    if (change <= 0) return;
    pending += change;
    if (timer === undefined) {
      timer = setTimeout(() => {
        const count = pending;
        cancel();
        if (count > 0) void notify(count, snapshot, service);
      }, 1500);
    }
  });
  try {
    cleanup(service.on("press", (event) => {
      if (event.id === id) openDownloads();
    }));
  } catch { /* Hosts without a notification service can still download. */ }
}
