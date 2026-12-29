import "./ui/theme";
import { t } from "nsh/i18n";
import { cleanup, effect, keymap, mount, signal, Text, View } from "nsh";
import { Application, Menu, currentWindow, isAvailable } from "nsh/desktop";
import { Action, ErrorMessage, Navigation, NavItem } from "./ui/controls";
import { backend, error, ready, refresh, snapshot } from "./ui/state";
import { NewDownload } from "./ui/new-download";
import { TasksPage } from "./ui/tasks";
import { SettingsPage } from "./ui/settings";
import { AccountPage } from "./ui/account";
import { flushPreferences, restorePreferences } from "./ui/preferences";
import { downloadsBusy, requestUpdate, watchUpdates } from "./ui/updates";

function App() {
  const page = signal("tasks"); let disposed = false; let refreshing = false; let quitting = false;
  async function initialize() {
    error.set("");
    try {
      const initial = await backend.initialize();
      if (disposed) return;
      await restorePreferences();
      if (!disposed) { snapshot.set(initial); ready.set(true); }
    }
    catch (cause) { if (!disposed) error.set(String(cause)); }
  }
  let stopping: Promise<void> | undefined;
  function shutdown() {
    quitting = true;
    // Also start checkpointing on a restart initiated by the NSH update window.
    return stopping ??= flushPreferences().then(async () => {
      if (ready()) await backend.shutdown();
    });
  }
  async function quit() {
    if (quitting) return;
    try { await shutdown(); Application.quit(); }
    catch (cause) { error.set(String(cause)); stopping = undefined; quitting = false; Application.cancelQuitRequest(); }
  }
  void initialize();
  const timer = setInterval(() => {
    if (!ready() || refreshing || disposed || quitting) return;
    if (!downloadsBusy()) return;
    refreshing = true;
    void refresh()
      .catch((cause) => { if (!disposed) error.set(String(cause)); }).finally(() => { refreshing = false; });
  }, 500);
  cleanup(() => { disposed = true; clearInterval(timer); });
  keymap.bind("mod+n", () => page.set("new"));
  if (isAvailable) {
    watchUpdates();
    cleanup(Application.on("quitRequest", () => { void quit(); }));
    cleanup(Application.on("quit", shutdown));
    const window = currentWindow();
    window.set({ closeOnPress: false, minSize: { width: 840, height: 600 } });
    window.on("closePress", () => { void quit(); });
    effect(() => Menu.setApplicationMenu([
      { label: "DownKyi", submenu: [
        { label: t("update.check"), onSelect: () => { void requestUpdate(); } },
        { label: t("menu.settings"), shortcut: "mod+,", onSelect: () => page.set("settings") },
        { type: "separator" }, { label: t("menu.quit"), shortcut: "mod+q", onSelect: () => { void quit(); } },
      ] },
      { label: t("menu.file"), submenu: [{ label: t("menu.new"), shortcut: "mod+n", onSelect: () => page.set("new") }] },
      { label: t("menu.edit"), submenu: [{ role: "undo", label: t("menu.undo") }, { role: "redo", label: t("menu.redo") }, { type: "separator" }, { role: "cut", label: t("menu.cut") }, { role: "copy", label: t("menu.copy") }, { role: "paste", label: t("menu.paste") }, { role: "selectAll", label: t("menu.selectAll") }] },
    ]));
  }
  return <View class="flex-1 flex-row bg-background">
    <View testID="sidebar" class="w-48 border-r border-border p-4 gap-2 bg-sidebar">
      <Text class="text-sidebar-foreground font-semibold text-lg px-3 py-3">DownKyi</Text>
      <Navigation>
        <NavItem label={t("nav.tasks")} selected={page() === "tasks"} onPress={() => page.set("tasks")} />
        <NavItem label={t("nav.new")} selected={page() === "new"} onPress={() => page.set("new")} />
        <View class="flex-1" />
        <NavItem label={t("nav.account")} selected={page() === "account"} onPress={() => page.set("account")} />
        <NavItem label={t("nav.settings")} selected={page() === "settings"} onPress={() => page.set("settings")} />
      </Navigation>
    </View>
    <View class="flex-1 min-w-0 min-h-0 p-6 gap-4">
      <ErrorMessage text={error()} />
      <If when={ready()} else={<View class="gap-3"><Text class="text-muted-foreground">{t("app.restoring")}</Text><If when={error()}><Action label={t("app.retry")} onPress={() => { void initialize(); }} /></If></View>}>
        <If when={page() === "tasks"}><TasksPage /></If>
        <If when={page() === "new"}><NewDownload /></If>
        <If when={page() === "settings"}><SettingsPage /></If>
        <If when={page() === "account"}><AccountPage /></If>
      </If>
    </View>
  </View>;
}
mount(App);
