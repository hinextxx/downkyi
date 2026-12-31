import { batch, computed, signal } from "nsh";
import { Backend, type ProgressView, type SnapshotView } from "downkyi/native";

export const backend = new Backend();
export const snapshot = signal<SnapshotView | null>(null);
export const error = signal("");
export const ready = signal(false);
export const toolBusy = signal(false);

// A byte update must not invalidate the history, filters, account or settings.
export const taskProgress = signal<ReadonlyMap<string, ProgressView>>(new Map());
export const queueBusy = computed(() => !!snapshot()?.tasks.some((task) =>
  ["queued", "downloading", "pausing"].includes(task.phase)));
const activeIds = computed(() => snapshot()?.tasks.filter((task) => task.phase === "downloading").map((task) => task.id) ?? []);

let revision = 0;
export async function refresh() {
  const current = ++revision;
  const value = await backend.snapshot();
  if (current === revision) batch(() => {
    snapshot.set(value);
    taskProgress.set(new Map());
  });
}
export async function pollProgress() {
  const base = snapshot(), current = revision;
  if (!base || !queueBusy()) return;
  const updates = await backend.progress(base.revision, activeIds());
  if (current !== revision || snapshot() !== base) return;
  if (updates === null) return refresh();
  if (updates.length) taskProgress.set(new Map(updates.map((row) => [row.id, row])));
}
export async function perform(action: () => Promise<unknown>) {
  error.set("");
  try { await action(); await refresh(); } catch (cause) { error.set(String(cause).replace(/^Error: /, "")); }
}
