import "./ui/theme";
import { t } from "nsh/i18n";
import { cleanup, effect, keymap, mount, signal, Text, View } from "nsh";
import { Application, Menu, currentWindow, isAvailable } from "nsh/desktop";
import { Action, ErrorMessage } from "./ui/controls";
import { backend, error, pollProgress, queueBusy, ready, refresh, snapshot } from "./ui/state";
import { createWorkspace, NewDownload, Sidebar } from "./ui/new-download";
import { TasksPage } from "./ui/tasks";
import { ToolboxPage } from "./ui/toolbox";
import { SettingsPage } from "./ui/settings";
import { AccountPage } from "./ui/account";
import { flushPreferences, restorePreferences, watchRegionalLanguage } from "./ui/preferences";
import { installedVersion, requestUpdate, updateOffer, watchUpdates } from "./ui/updates";
import { watchCompletions } from "./ui/notifications";
import { UpdateDialog } from "./ui/update-dialog";

function App() {
  const workspace = createWorkspace(backend, () => snapshot()?.session, refresh);
  const { page, newDownload } = workspace;
  let disposed = false; let refreshing = false; let quitting = false;
  async function initialize() {
    error.set("");
    try {
      const initial = await backend.initialize();
      if (disposed) return;
      await restorePreferences();
      if (!disposed) {
        snapshot.set(initial); ready.set(true);
        // Restoring a saved account must not block access to the local queue.
        if (initial.session.persistence === "restoring") {
          void backend.refreshSession().catch(() => {}).then(() => {
            if (!disposed && !quitting) return refresh();
          }).catch((cause) => error.set(String(cause)));
        }
      }
    }
    catch (cause) { if (!disposed) error.set(String(cause)); }
  }
  let stopping: Promise<void> | undefined;
  function shutdown() {
    quitting = true;
    // Also start checkpointing on a restart initiated by the NSH updater.
    return stopping ??= flushPreferences().then(async () => {
      if (ready()) await backend.shutdown();
    });
  }
  async function quit() {
    if (quitting) return;
    try { await shutdown(); Application.quit(); }
    catch (cause) { error.set(String(cause)); stopping = undefined; quitting = false; Application.cancelQuitRequest(); }
  }
  watchRegionalLanguage();
  void initialize();
  effect(() => {
    if (!ready() || !queueBusy()) return;
    const timer = setInterval(() => {
      if (refreshing || disposed || quitting) return;
      refreshing = true;
      void pollProgress()
        .catch((cause) => { if (!disposed) error.set(String(cause)); }).finally(() => { refreshing = false; });
    }, 500);
    return () => clearInterval(timer);
  });
  cleanup(() => { disposed = true; });
  keymap.bind("mod+n", () => { if (!updateOffer()) newDownload(); });
  if (isAvailable) {
    watchUpdates();
    watchCompletions(snapshot, () => { if (!updateOffer()) page.set("tasks"); });
    cleanup(Application.on("quitRequest", () => { void quit(); }));
    cleanup(Application.on("quit", shutdown));
    const window = currentWindow();
    window.set({ closeOnPress: false, minSize: { width: 840, height: 600 } });
    window.on("closePress", () => { void quit(); });
    effect(() => Menu.setApplicationMenu([
      { label: "DownKyi", submenu: [
        { label: t("update.check"), disabled: !!updateOffer(), onSelect: () => { void requestUpdate(); } },
        { label: t("menu.settings"), shortcut: "mod+,", disabled: !!updateOffer(), onSelect: () => page.set("settings") },
        { type: "separator" }, { label: t("menu.quit"), shortcut: "mod+q", onSelect: () => { void quit(); } },
      ] },
      { label: t("menu.file"), submenu: [{ label: t("menu.new"), shortcut: "mod+n", disabled: !!updateOffer(), onSelect: newDownload }] },
      { label: t("menu.edit"), submenu: [{ role: "undo", label: t("menu.undo") }, { role: "redo", label: t("menu.redo") }, { type: "separator" }, { role: "cut", label: t("menu.cut") }, { role: "copy", label: t("menu.copy") }, { role: "paste", label: t("menu.paste") }, { role: "selectAll", label: t("menu.selectAll") }] },
    ]));
  }
  return <View class="flex-1 flex-row bg-background">
    <Sidebar workspace={workspace} />
    <View class="flex-1 min-w-0 min-h-0 p-6 gap-4">
      <ErrorMessage text={error()} />
      <If when={ready()} else={<View class="gap-3"><Text class="text-muted-foreground">{t("app.restoring")}</Text><If when={error()}><Action label={t("app.retry")} onPress={() => { void initialize(); }} /></If></View>}>
        <If when={page() === "tasks"}><TasksPage blocked={!!updateOffer()} /></If>
        <NewDownload workspace={workspace} session={snapshot()?.session} settings={snapshot()?.settings} />
        <If when={page() === "tools"}><ToolboxPage /></If>
        <If when={page() === "settings"}><SettingsPage /></If>
        <If when={workspace.inAccount()}><AccountPage /></If>
      </If>
    </View>
    <If when={updateOffer()}>{(offer) =>
      <UpdateDialog offer={offer()} current={installedVersion!} onClose={() => updateOffer.set(null)} />
    }</If>
  </View>;
}
mount(App);
