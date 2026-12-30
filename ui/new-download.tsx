import { computed, effect, signal, Text, untracked, View } from "nsh";
import { t } from "nsh/i18n";
import type { Backend, SessionView, SettingsView } from "downkyi/native";
import { Navigation, NavItem } from "./controls";
import { NewDownloadForm, createDownloadDraft, replaceInput, type DownloadApi } from "./new-download-form";
import { createLibrary, LibraryPage } from "./library";

export const draft = createDownloadDraft();

export function createWorkspace(backend: DownloadApi & Pick<Backend, "libraryPage">,
  session: () => SessionView | undefined, refresh: () => Promise<void>) {
  const page = signal("tasks");
  const inAccount = () => page() === "account" || page() === "library-login";
  const library = createLibrary(backend, refresh);
  const inLibrary = () => page() === "library" || page() === "selection";
  const libraryActive = (section: string) => inLibrary() && library.section() === section;
  const account = computed(() => session()?.mid ?? "");
  let owner = "";
  effect(() => {
    const mid = account();
    if (mid === owner) return;
    owner = mid;
    untracked(() => {
      if (mid && page() === "library-login") page.set("library");
      library.identify(mid, inLibrary());
      if (draft.sources().length) {
        replaceInput(draft, "");
        if (page() === "selection") page.set("library");
      }
    });
  });
  function showLibrary(feed: Parameters<typeof library.open>[0], target = "") {
    library.open(feed, target);
    page.set("library");
  }
  function newDownload() {
    if (draft.sources().length) replaceInput(draft, draft.address());
    page.set("new");
  }
  return { backend, library, page, showLibrary, newDownload, libraryActive, inAccount, refresh };
}

type Workspace = ReturnType<typeof createWorkspace>;

export function Sidebar(props: { workspace: Workspace }) {
  const { page, showLibrary, newDownload, libraryActive } = props.workspace;
  return <View testID="sidebar" class="w-48 border-r border-border p-4 gap-2 bg-sidebar">
      <Text class="text-sidebar-foreground font-semibold text-lg px-3 py-3">DownKyi</Text>
      <Navigation>
        <NavItem label={t("nav.tasks")} selected={page() === "tasks"} onPress={() => page.set("tasks")} />
        <NavItem label={t("nav.new")} selected={page() === "new" || libraryActive("space") || libraryActive("folder")} onPress={newDownload} />
        <Text class="text-muted-foreground text-xs font-semibold px-3 pt-4">{t("library.mine")}</Text>
        <NavItem label={t("library.favorites")} selected={libraryActive("favorites")} onPress={() => showLibrary("favorites")} />
        <NavItem label={t("library.later")} selected={libraryActive("later")} onPress={() => showLibrary("later")} />
        <NavItem label={t("library.history")} selected={libraryActive("history")} onPress={() => showLibrary("history")} />
        <NavItem label={t("library.follows")} selected={libraryActive("anime")} onPress={() => showLibrary("anime")} />
        <View class="flex-1" />
        <NavItem label={t("tools.title")} selected={page() === "tools"} onPress={() => page.set("tools")} />
        <NavItem label={t("nav.account")} selected={props.workspace.inAccount()} onPress={() => page.set("account")} />
        <NavItem label={t("nav.settings")} selected={page() === "settings"} onPress={() => page.set("settings")} />
      </Navigation>
    </View>;
}

export function NewDownload(props: { workspace: Workspace; session?: SessionView; settings?: SettingsView }) {
  const { page, showLibrary, library, backend, newDownload, refresh } = props.workspace;
  return <>
    <If when={page() === "new" || page() === "selection"}>
      <NewDownloadForm api={backend} draft={draft} settings={props.settings} onEnqueued={refresh}
        onLibrary={(kind, target) => { if (page() === "new") showLibrary(kind, target); }}
        onBack={() => { replaceInput(draft, draft.address()); page.set("library"); }} />
    </If>
    <If when={page() === "library"}>
      <LibraryPage browser={library} loggedIn={!!props.session?.loggedIn} restoring={props.session?.persistence === "restoring"}
        onLogin={() => page.set("library-login")} onBack={newDownload}
        onChoose={(items) => { replaceInput(draft, draft.address(), items); page.set("selection"); }} />
    </If>
  </>;
}
