import { computed, createMotion, List, signal, Text, View } from "nsh";
import { t } from "nsh/i18n";
import type { Backend, LibraryItem, LibraryPageView } from "downkyi/native";
import { Action, Check, ErrorMessage, Field, NavItem, SectionTabs } from "./controls";
import { controlFeedback, panelEnter } from "./motion";

type Feed = "favorites" | "collected" | "folder" | "later" | "history" | "anime" | "series" | "space";
type Location = { feed: Feed; target: string; cursors: string[]; name: string };
const first = (feed: Feed, target = "", name = ""): Location => ({ feed, target, name, cursors: [""] });
const personal = (where: Location) => where.feed !== "space" && where.feed !== "folder";
const folders = (feed: Feed) => feed === "favorites" || feed === "collected";
const following = (feed: Feed) => feed === "anime" || feed === "series";
const feedTitle = (feed: Feed) => {
  switch (feed) {
    case "favorites": case "collected": return t("library.favorites");
    case "folder": return t("library.folder");
    case "later": return t("library.later");
    case "history": return t("library.history");
    case "anime": case "series": return t("library.follows");
    case "space": return t("library.space");
  }
};

// One ephemeral browser per app. Keep the folder location and selected rows while
// editing a download, but never reuse responses after a change of account.
export function createLibrary(api: Pick<Backend, "libraryPage">, refreshSession: () => Promise<void>) {
  const location = signal(first("favorites")), parent = signal<Location | null>(null);
  const result = signal<LibraryPageView | null>(null), loading = signal(false), failure = signal("");
  // Hold only selected rows from other pages. The address retains the linked
  // episode / part and deduplicates a row seen again under another cursor.
  const filter = signal(""), selected = signal(new Map<string, LibraryItem>());
  const feed = () => location().feed;
  const section = () => {
    const source = parent()?.feed ?? feed();
    return folders(source) ? "favorites" : following(source) ? "anime" : source;
  };
  const visible = computed(() => {
    const query = filter().trim().toLowerCase();
    return (result()?.items ?? []).filter((r) => !query || [r.title, r.author, r.detail, r.address].some((v) => v.toLowerCase().includes(query)));
  });
  const chosen = computed(() => [...selected().values()]);
  let generation = 0, account = "";
  function reset(keepSelection = false) {
    generation++; result.set(null); loading.set(false); failure.set("");
    if (!keepSelection) selected.set(new Map());
    filter.set("");
  }
  async function load(where: Location) {
    reset(where.feed === location().feed && where.target === location().target);
    location.set(where);
    if (!account && personal(where)) return;
    const token = generation;
    loading.set(true);
    try {
      const data = await api.libraryPage(where.feed, where.target, where.cursors[where.cursors.length - 1]);
      if (token === generation) result.set(data);
    } catch (cause) {
      // The native session may have expired, even if the user already left this feed.
      // Read the local snapshot without relying on a translated server error string.
      if (account) await refreshSession().catch(() => {});
      if (token === generation) failure.set(String(cause).replace(/^Error: /, ""));
    } finally {
      if (token === generation) loading.set(false);
    }
  }
  function open(feed: Feed, target = "") {
    parent.set(null);
    void load(first(feed, target));
  }
  function identify(mid: string, active: boolean) {
    if (account === mid) return;
    account = mid;
    const where = parent() ?? location();
    parent.set(null);
    reset();
    if (active) open(where.feed, where.target);
  }
  function enter(row: LibraryItem) {
    parent.set(location());
    void load(first("folder", row.address, row.title));
  }
  function back() {
    const where = parent();
    if (!where) return;
    parent.set(null);
    void load(where);
  }
  function page(forward: boolean) {
    const where = location(), next = result()?.next;
    if (loading() || (forward ? !next || where.cursors.includes(next) : where.cursors.length <= 1)) return;
    void load({ ...where, cursors: forward ? [...where.cursors, next!] : where.cursors.slice(0, -1) });
  }
  return { location, parent, result, loading, failure, filter, selected, feed, section, visible, chosen,
    open, identify, enter, back, page, retry: () => { void load(location()); }, reset };
}

function time(seconds: number) {
  const minutes = Math.floor(seconds / 60);
  return (minutes >= 60 ? Math.floor(minutes / 60) + ":" + String(minutes % 60).padStart(2, "0") : String(minutes))
    + ":" + String(seconds % 60).padStart(2, "0");
}
function metadata(item: LibraryItem, feed: Feed) {
  const duration = item.duration > 0 ? time(item.duration) : "";
  const watched = item.progress < 0 ? t("library.done") : item.progress > 0 ? time(item.progress) : "";
  return [item.author, item.detail, folders(feed) ? t("library.total", { count: item.count }) :
    [watched, duration].filter(Boolean).join(" / ")].filter(Boolean).join("  ·  ");
}

export function LibraryPage(props: {
  browser: ReturnType<typeof createLibrary>; loggedIn: boolean; restoring: boolean;
  onLogin: () => void; onBack: () => void; onChoose: (items: LibraryItem[]) => void;
}) {
  const b = props.browser;
  const isFolderList = () => folders(b.feed());
  const direct = () => !personal(b.location()) && !b.parent();
  const signedOut = () => personal(b.location()) && !props.loggedIn;
  const title = () => {
    const author = b.result()?.items[0]?.author;
    if (b.feed() === "space" && author) return t("library.spaceTitle", { author });
    return b.result()?.title || b.location().name || feedTitle(b.feed());
  };
  const enter = createMotion({ enter: panelEnter });
  function toggle(rows: LibraryItem[], value: boolean) {
    b.selected.update((old) => {
      const next = new Map(old);
      for (const row of rows) {
        if (value) next.set(row.address, row); else next.delete(row.address);
      }
      return next;
    });
  }
  return <View class="flex-1 min-h-0 gap-3" testID="library">
    <View class="flex-row gap-3 items-center">
      <If when={b.parent() || direct()}>
        <Action label={b.parent() ? t("library.back") : t("library.backNew")} size="small" onPress={() => b.parent() ? b.back() : props.onBack()} />
      </If>
      <Text role="header" class="flex-1 min-w-0 text-foreground text-lg font-semibold" style={{ numberOfLines: 1 }}>{title()}</Text>
      <If when={!signedOut()}><Action label={t("library.refresh")} size="small" disabled={b.loading()} onPress={b.retry} /></If>
    </View>
    <If when={signedOut()} else={<>
      <If when={isFolderList() || following(b.feed())}>
        <View class="flex-row"><SectionTabs>
          <NavItem label={isFolderList() ? t("library.created") : t("library.anime")} selected={b.feed() === "favorites" || b.feed() === "anime"}
            onPress={() => b.open(isFolderList() ? "favorites" : "anime")} />
          <NavItem label={isFolderList() ? t("library.collected") : t("library.series")} selected={b.feed() === "collected" || b.feed() === "series"}
            onPress={() => b.open(isFolderList() ? "collected" : "series")} />
        </SectionTabs></View>
      </If>
      <If when={b.loading()}><Text class="text-muted-foreground text-sm">{t("library.loading")}</Text></If>
      <If when={b.failure()}>
        <ErrorMessage text={b.failure()} />
        <View class="flex-row gap-2">
          <Action label={t("common.retry")} onPress={b.retry} />
          <If when={!props.loggedIn && !props.restoring}><Action label={t("library.signIn")} onPress={props.onLogin} /></If>
        </View>
      </If>
      <If when={b.result()}>
        <If when={b.result()?.items.length}>
          <View class="flex-row gap-3 items-end">
            <View class="flex-1 min-w-0"><Field label={t("library.filter")} testID="library-filter" placeholder={t("library.placeholder")}
              value={b.filter()} onChange={(v) => b.filter.set(v)} /></View>
            <If when={b.filter()}><Action size="small" label={t("library.clear")} onPress={() => b.filter.set("")} /></If>
            <If when={!isFolderList() && b.visible().length}>
              <Check label={b.filter() ? t("task.selectVisible") : t("library.select")} checked={b.visible().every((row) => b.selected().has(row.address))}
                onChange={(value) => toggle(b.visible(), value)} />
            </If>
          </View>
        </If>
        <If when={b.visible().length} else={<View class="flex-1 justify-center items-center">
          <Text class="text-muted-foreground text-sm">{b.filter() ? t("library.noMatch") : t("library.empty")}</Text>
        </View>}>
          <View style={enter.style} class="flex-1 min-h-0">
            <List each={b.visible()} keyExtractor={(r) => r.address} estimatedItemSize={68} class="flex-1 min-h-0" testID="library-list">
              {(row) => <View class={`flex-row items-center gap-3 border-b border-border px-2 py-2 ${controlFeedback} ${b.selected().has(row().address) ? "bg-muted" : "hover:bg-accent/50"}`}>
                <View class="flex-1 min-w-0 gap-1">
                  <If when={isFolderList()} else={<Check label={row().title} lines={2} checked={b.selected().has(row().address)}
                    onChange={(checked) => toggle([row()], checked)} />}>
                    <Text class="text-sm text-foreground font-semibold" style={{ numberOfLines: 2 }}>{row().title}</Text>
                  </If>
                  <If when={metadata(row(), b.feed())}>
                    <Text class={`text-xs text-muted-foreground ${isFolderList() ? "" : "pl-6"}`} style={{ numberOfLines: 1 }}>{metadata(row(), b.feed())}</Text>
                  </If>
                </View>
                <If when={isFolderList()}><Action label={t("library.open")} size="small" accessibilityLabel={t("library.openFolder", { name: row().title })} onPress={() => b.enter(row())} /></If>
              </View>}
            </List>
          </View>
        </If>
      </If>
      <View class="flex-row flex-wrap items-center gap-2">
        <If when={b.location().cursors.length > 1 || b.result()?.next}>
          <Action label={t("library.prev")} size="small" disabled={b.loading() || b.location().cursors.length <= 1} onPress={() => b.page(false)} />
          <Text class="text-muted-foreground text-sm">{t("library.page", { page: b.location().cursors.length })}</Text>
          <Action label={t("library.next")} size="small" disabled={b.loading() || !b.result()?.next} onPress={() => b.page(true)} />
        </If>
        <View class="flex-1" />
        <If when={!isFolderList() && (b.result()?.items.length || b.chosen().length)}>
          <If when={b.chosen().length}>
            <Action size="small" label={t("selection.clear")} onPress={() => b.selected.set(new Map())} />
          </If>
          <Action primary label={t("library.prepare", { count: b.chosen().length })} disabled={!b.chosen().length}
            onPress={() => { if (b.chosen().length) props.onChoose(b.chosen()); }} />
        </If>
      </View>
    </>}>
      <Text class="text-sm text-muted-foreground">{props.restoring ? t("library.restoring") : t("library.login", { name: feedTitle(b.feed()) })}</Text>
      <If when={!props.restoring}><View class="flex-row"><Action label={t("library.signIn")} primary onPress={props.onLogin} /></View></If>
    </If>
  </View>;
}
