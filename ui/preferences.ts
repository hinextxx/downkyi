import { effect, localeSettings, platform, setColorScheme, signal } from "nsh";
import { setLocale, t } from "nsh/i18n";
import { Desktop } from "downkyi/native";
import { backend, error, ready } from "./state";
import { coreText } from "./messages";

type Appearance = Parameters<typeof setColorScheme>[0];
type Language = "system" | "zh" | "zh-Hant" | "en" | "ja";
let writes = Promise.resolve();

// Apply immediately. Only roll back a failed write if the user hasn't changed it again.
function preference<T extends string>(initial: T, apply: (value: T) => void,
  write: (value: T) => Promise<void>, failure: (reason: string) => string) {
  const current = signal(initial);
  let saved = initial, revision = 0;
  function update(value: T) {
    apply(value);
    current.set(value);
  }
  function select(value: T) {
    if (value === current()) return;
    const change = ++revision;
    update(value);
    writes = writes.then(async () => {
      try {
        await write(value);
        saved = value;
      } catch (cause) {
        if (revision === change) {
          update(saved);
          error.set(failure(coreText(String(cause))));
        }
      }
    });
  }
  return { current, select, restore(value: T) { saved = value; update(value); } };
}

const theme = preference<Appearance>("system", (mode) => {
  setColorScheme(mode);
  if (platform.os === "macos") Desktop.setWindowAppearance(mode);
}, (mode) => backend.setAppearance(mode), (reason) => t("settings.saveAppearance", { reason }));

const translation = preference<Language>("system", (value) => setLocale(value === "system" ? null : value),
  (value) => backend.setLanguage(value), (reason) => t("settings.saveLanguage", { reason }));

export const appearance = theme.current, selectAppearance = theme.select;
export const language = translation.current;
// NSH strips the last subtag when looking up a language. A region alone
// (zh-TW, zh-HK or zh-MO) would otherwise fall back to Simplified Chinese.
export function watchRegionalLanguage() {
  let override: string | null = null;
  effect(() => {
    if (!ready() || language() !== "system") { override = null; return; }
    // setLocale puts the app's override ahead of the system languages.
    const preferred = localeSettings().languages.find((tag) =>
      tag !== override && /^(zh|en|ja)(-|$)/i.test(tag));
    const region = preferred?.match(/^zh-(TW|HK|MO)(-|$)/i);
    const next = region ? "zh-Hant-" + region[1].toUpperCase() : null;
    if (next === override) return;
    let stale = false;
    queueMicrotask(() => {
      if (stale) return;
      override = next;
      setLocale(next);
    });
    return () => { stale = true; };
  });
}

export function selectLanguage(value: string) {
  if (value === "system" || value === "zh" || value === "zh-Hant" || value === "en" || value === "ja") translation.select(value);
}

export async function restorePreferences() {
  const [mode, lang] = await Promise.all([backend.appearance(), backend.language()]);
  translation.restore(lang === "zh" || lang === "zh-Hant" || lang === "en" || lang === "ja" ? lang : "system");
  theme.restore(mode === "light" || mode === "dark" ? mode : "system");
}

export const flushPreferences = () => writes;
