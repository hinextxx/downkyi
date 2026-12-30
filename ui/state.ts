import { signal } from "nsh";
import { Backend, type SnapshotView } from "downkyi/native";

export const backend = new Backend();
export const snapshot = signal<SnapshotView | null>(null);
export const error = signal("");
export const ready = signal(false);
export const toolBusy = signal(false);

let revision = 0;
export async function refresh() {
  const current = ++revision;
  const value = await backend.snapshot();
  if (current === revision) snapshot.set(value);
}
export async function perform(action: () => Promise<unknown>) {
  error.set("");
  try { await action(); await refresh(); } catch (cause) { error.set(String(cause).replace(/^Error: /, "")); }
}
