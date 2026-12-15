import { platform, setColorScheme, signal } from "nsh";
import { Desktop } from "downkyi/native";
import { backend, error } from "./state";

export type Appearance = Parameters<typeof setColorScheme>[0];
export const appearance = signal<Appearance>("system");
let saved: Appearance = "system";
let writes = Promise.resolve();
let revision = 0;

function apply(mode: Appearance) {
  setColorScheme(mode);
  if (platform.os === "macos") Desktop.setWindowAppearance(mode);
  appearance.set(mode);
}

export async function restoreAppearance() {
  const value = await backend.appearance();
  saved = value === "light" || value === "dark" ? value : "system";
  apply(saved);
}

export function selectAppearance(mode: Appearance) {
  if (mode === appearance()) return;
  const change = ++revision;
  apply(mode);
  writes = writes.then(async () => {
    try {
      await backend.setAppearance(mode);
      saved = mode;
    } catch (cause) {
      if (change === revision) {
        apply(saved);
        error.set(`无法保存主题：${String(cause).replace(/^Error: /, "")}`);
      }
    }
  });
}

export const flushAppearance = () => writes;
