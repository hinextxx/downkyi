import { t } from "nsh/i18n";
import { coreText, qualityChanged } from "./messages";
import { Clipboard, Text, View, cleanup, signal } from "nsh";
import type { ContentView, LibraryItem, LibraryTarget, PreparedView, Selection, SettingsView } from "downkyi/native";
import { Action, Check, ErrorMessage, Field, Section } from "./controls";
import { OutputOptions, defaultOutput, hasOutput, preferredVideo, type VideoDefaults } from "./download-options";
import { EpisodeSettings, type EpisodePlan } from "./episode-settings";

export interface DownloadApi {
  libraryTarget?(input: string): Promise<LibraryTarget>;
  resolve(input: string): Promise<ContentView>;
  releasePages?(ids: string[]): Promise<void>;
  prepare(id: string, selection: Selection): Promise<PreparedView>;
  enqueue(id: string, selection: Selection, quality: number, codec: number): Promise<string>;
}
type Pending = {
  id: string; title: string; request: Selection; quality: number; codec: number; reason: string; changed: boolean;
};
type Availability = { cache: Map<string, PreparedView>; inflight: Set<string>; failures: Map<string, string> };
const noMedia: PreparedView = { qualities: [], audioAvailable: false, transport: "none" };
const errorText = (cause: unknown) => String(cause).replace(/^Error: /, "");

// Restored video is opt-in. Never move an SDR preference to HDR / Dolby Vision.
function fallback(options: PreparedView["qualities"], requested: number) {
  return options.find((q) => requested === 100 ? q.id === 100
    : q.id !== 100 && (!requested || requested > 122 || (q.id !== 125 && q.id !== 126)));
}

/** Keep one draft outside the routed screen when it should survive navigation. */
export function createDownloadDraft() {
  return {
    sources: signal<LibraryItem[]>([]), resolved: signal(0), needsResolve: false,
    skipped: signal<{ count: number; reason: string } | null>(null),
    address: signal(""), content: signal<ContentView | null>(null), rows: signal<EpisodePlan[]>([]), selected: signal(new Set<string>()),
    stage: signal<"idle" | "resolving" | "enqueueing">("idle"), added: signal<number | null>(null), failure: signal(""),
    output: signal(defaultOutput()),
    preferences: { preferredQuality: 0, preferredCodec: 0, dynamicRange: "auto" } as VideoDefaults,
    preparing: signal(0), pending: signal<Pending[]>([]), queue: Promise.resolve(),
    handles: new Set<string>(), release: null as ((ids: string[]) => void) | null,
    generation: 0, session: null as Availability | null, active: 0,
  };
}
type DownloadDraft = ReturnType<typeof createDownloadDraft>;

// An in-progress batch owns its handles until all enqueue requests settle.
// Unselected parts (including whole seasons behind one history item) can then be released.
function releaseUnused(draft: DownloadDraft) {
  if (!draft.release || !draft.handles.size || draft.preparing()) return;
  const keep = new Set(draft.pending().map((item) => item.id));
  for (const page of draft.content()?.pages ?? []) keep.add(page.id);
  const unused = [...draft.handles].filter((id) => !keep.has(id));
  for (const id of unused) draft.handles.delete(id);
  if (unused.length) draft.release(unused);
}

export function replaceInput(draft: DownloadDraft, value: string, sources: LibraryItem[] = []) {
  draft.generation += 1; draft.session = null;
  draft.sources.set(sources); draft.needsResolve = sources.length > 0;
  draft.skipped.set(null); draft.resolved.set(0); draft.address.set(value);
  draft.content.set(null); draft.rows.set([]); draft.selected.set(new Set());
  draft.stage.set("idle"); draft.failure.set(""); draft.added.set(null);
  releaseUnused(draft);
}

// Keep the native page handles so naming, series folders, download preferences
// and task identity are the same as when the source link is entered by hand.
async function resolveSources(draft: DownloadDraft, resolve: DownloadApi["resolve"], token: number): Promise<ContentView | null> {
  const sources = draft.sources();
  const pages: ContentView["pages"] = [], seen = new Set<string>();
  let interactive = false, failures = 0, reason = "";
  for (const source of sources) {
    if (draft.generation !== token) return null;
    try {
      const content = await resolve(source.address);
      if (draft.generation !== token) return null;
      if (!content.pages.length) throw new Error("new.noEpisodes");
      if (sources.length === 1) return content;
      const members = content.pages.filter((p) => !content.preferredId || p.id === content.preferredId);
      if (!members.length) throw new Error("new.noEpisodes");
      for (const page of members) {
        if (seen.has(page.cid)) continue;
        seen.add(page.cid);
        const title = page.title && page.title !== source.title ? source.title + " · " + page.title : source.title;
        pages.push({ ...page, title, index: pages.length + 1 });
      }
      interactive ||= content.interactive;
    } catch (cause) {
      if (draft.generation !== token) return null;
      failures++;
      if (!reason) reason = source.title + " · " + coreText(errorText(cause));
    }
    draft.resolved.update((n) => n + 1);
  }
  if (!pages.length) throw new Error(reason || "new.noEpisodes");
  if (failures) draft.skipped.set({ count: failures, reason });
  return { interactive, pages, preferredId: "", cover: "", description: "", title: "" };
}

// The queue lives across tab changes. Each batch captures its own page keys and selection.
function dispatch(draft: DownloadDraft, api: DownloadApi, items: Pending[], useBest: boolean, refresh?: () => Promise<void>) {
  const ids = new Set(items.map((item) => item.id));
  draft.pending.update((old) => old.filter((item) => !ids.has(item.id)));
  draft.preparing.update((n) => n + items.length);
  const run = draft.queue.then(async () => {
    const added = new Set<string>(), failed: string[] = [];
    for (const item of items) {
      try {
        const best = useBest ? fallback((await api.prepare(item.id, item.request)).qualities, item.quality) : null;
        if (useBest && !best) throw new Error("new.noVideo");
        await api.enqueue(item.id, item.request, best?.id ?? item.quality, best?.codec ?? item.codec);
        added.add(item.id);
      } catch (cause) {
        const reason = errorText(cause);
        const changed = qualityChanged(reason);
        draft.pending.update((old) => [...old, { ...item, reason, changed }]);
        failed.push(t("common.titleDetail", { title: item.title, detail: coreText(reason) }));
      } finally {
        draft.preparing.update((n) => n - 1);
      }
    }
    releaseUnused(draft);
    try { await refresh?.(); } catch (cause) { failed.push(errorText(cause)); }
    return { added, failed };
  });
  draft.queue = run.then(() => {}, () => {});
  return run;
}

export function PendingDownloads(props: { draft: DownloadDraft; api: DownloadApi; refresh?: () => Promise<void> }) {
  const draft = props.draft;
  const first = () => draft.pending()[0];
  const same = () => draft.pending().filter((item) => item.changed === first()?.changed);
  function retry(all: boolean) {
    const items = all ? same() : draft.pending().slice(0, 1);
    if (!items.length) return;
    const token = draft.generation;
    void dispatch(draft, props.api, items, items[0].changed, props.refresh).then(({ added, failed }) => {
      if (draft.generation !== token) return;
      draft.selected.update((old) => new Set([...old].filter((id) => !added.has(id))));
      draft.added.set(added.size);
      draft.failure.set(failed.join("\n"));
    });
  }
  return <If when={draft.preparing() || first()}>
    <View class="border border-border rounded-(--radius) gap-2 p-3">
      <If when={draft.preparing() > 0}><Text class="text-muted-foreground text-xs">{t("new.background", { count: draft.preparing() })}</Text></If>
      <If when={first()}>{(item) => <>
        <Text class="text-foreground text-sm" style={{ numberOfLines: 2 }}>{t("new.pending", { count: draft.pending().length, title: item().title, reason: coreText(item().reason) })}</Text>
        <View class="flex-row flex-wrap gap-2 items-center">
          <Action label={item().changed ? t("new.useBest") : t("new.retry")} size="small" onPress={() => retry(false)} />
          <If when={same().length > 1}>
            <Action label={(item().changed ? t("new.bestAll") : t("new.retryAll")) + " (" + same().length + ")"} size="small" onPress={() => retry(true)} />
          </If>
          <Action label={t("new.skip")} size="small" onPress={() => { draft.pending.update((old) => old.slice(1)); releaseUnused(draft); }} />
        </View>
      </>}</If>
    </View>
  </If>;
}

/** One form for selection, quality, format and submission; availability loads automatically. */
export function NewDownloadForm(props: { api: DownloadApi; draft?: DownloadDraft; settings?: Pick<SettingsView, "defaults" | keyof VideoDefaults>; onEnqueued?: () => Promise<void>;
  onLibrary?: (kind: "space" | "folder", id: string) => void; onBack?: () => void }) {
  // Draft identity is fixed for this surface; all editable fields below are signals.
  const draft = props.draft ?? createDownloadDraft();
  const api = props.api;
  if (api.releasePages) draft.release = (ids) => { void api.releasePages?.(ids).catch(() => {}); };
  const selection = draft.output;
  const hasMedia = () => selection().video || selection().audio;
  const selectedRows = () => draft.rows().filter((row) => draft.selected().has(row.id));
  const pending = () => hasMedia() ? selectedRows().filter((row) => row.ready === false && !row.error).length : 0;
  const unavailable = () => hasMedia() && selectedRows().some((row) => !!row.error);
  const downloadDisabled = () => draft.stage() !== "idle" || !draft.selected().size || !hasOutput(selection()) || pending() > 0 || unavailable() || (selection().video && selectedRows().some((row) => !row.quality));

  function updateRows() {
    const session = draft.session;
    if (!session) return;
    draft.rows.update((rows) => rows.map((row) => {
      const prepared = session.cache.get(row.id) ?? noMedia;
      const chosen = prepared.qualities.find((q) => q.id === row.quality && q.codec === row.codec) ?? (row.quality
        ? fallback(prepared.qualities, row.quality) : preferredVideo(prepared.qualities, draft.preferences));
      const ready = !hasMedia() || session.cache.has(row.id);
      const error = !hasMedia() ? "" : session.failures.get(row.id)
        ?? (ready && selection().video && !prepared.qualities.length ? "new.noVideo" : ready && selection().audio && !prepared.audioAvailable ? "new.noAudio" : "");
      const quality = chosen?.id ?? (ready && selection().video ? 0 : row.quality);
      const codec = chosen?.codec ?? (quality ? row.codec : 0);
      return row.prepared === prepared && row.ready === ready && row.error === error && row.quality === quality && row.codec === codec
        ? row : { ...row, prepared, ready, error, quality, codec };
    }));
  }
  function pump() {
    const session = draft.session;
    if (!session || !hasMedia() || draft.stage() === "enqueueing") return;
    for (const row of selectedRows()) {
      if (draft.active >= 3) break;
      if (session.cache.has(row.id) || session.inflight.has(row.id) || session.failures.has(row.id)) continue;
      session.inflight.add(row.id); draft.active += 1;
      void load(row.id, session, selection());
    }
  }
  async function load(id: string, session: Availability, request: Selection) {
    try {
      const prepared = await props.api.prepare(id, request);
      if (draft.session === session) session.cache.set(id, prepared);
    } catch (cause) {
      if (draft.session === session) session.failures.set(id, errorText(cause));
    } finally {
      session.inflight.delete(id); draft.active -= 1;
      if (draft.session === session) updateRows();
      pump();
    }
  }
  function clearFeedback() { draft.failure.set(""); draft.added.set(null); }
  function changeAddress(value: string) {
    replaceInput(draft, value);
  }
  const pasting = signal(false);
  let disposed = false;
  cleanup(() => { disposed = true; });
  async function pasteAndResolve() {
    if (pasting() || draft.stage() !== "idle") return;
    const token = draft.generation;
    pasting.set(true);
    try {
      const value = (await Clipboard.readText()).trim();
      if (disposed || token !== draft.generation) return;
      if (!value) { draft.failure.set("new.emptyClipboard"); return; }
      changeAddress(value);
      await resolve();
    } catch {
      if (!disposed && token === draft.generation) draft.failure.set("new.clipboardError");
    } finally { if (!disposed) pasting.set(false); }
  }
  async function resolve() {
    if (draft.stage() !== "idle") return;
    const input = draft.address().trim();
    if (!input && !draft.sources().length) { draft.failure.set("new.missing"); return; }
    const token = ++draft.generation;
    const acquired: string[] = [];
    async function fetchContent(address: string) {
      const content = await api.resolve(address);
      if (draft.release) for (const page of content.pages) acquired.push(page.id);
      return content;
    }
    draft.stage.set("resolving"); clearFeedback(); draft.skipped.set(null); draft.resolved.set(0);
    try {
      const target = props.api.libraryTarget && props.onLibrary && !draft.sources().length
        ? await props.api.libraryTarget(input) : null;
      if (token !== draft.generation) return;
      if (target && (target.kind === "space" || target.kind === "folder")) {
        props.onLibrary?.(target.kind, target.value);
        return;
      }
      const content = draft.sources().length ? await resolveSources(draft, fetchContent, token) : await fetchContent(target?.value ?? input);
      if (!content || token !== draft.generation) return;
      if (!content.pages.length) throw new Error("new.noEpisodes");
      // Rust issues fresh handles on every resolve. Match the old choices by CID.
      const old = draft.content();
      const byId = new Map(draft.rows().map((row) => [row.id, row]));
      const previous = new Map(old?.pages.map((page) => [page.cid, byId.get(page.id)]));
      const refreshing = content.pages.some((page) => previous.has(page.cid));
      const checked = draft.selected();
      const selected = content.pages.filter((page) => {
        const prior = previous.get(page.cid);
        if (prior) return checked.has(prior.id);
        return (!refreshing || draft.sources().length > 1) && (!content.preferredId || page.id === content.preferredId);
      });
      draft.session = { cache: new Map(), inflight: new Set(), failures: new Map() };
      if (!refreshing) {
        const settings = props.settings;
        if (settings) {
          const { preferredQuality, preferredCodec, dynamicRange } = settings;
          draft.preferences = { preferredQuality, preferredCodec, dynamicRange };
        }
        selection.set({ ...(settings?.defaults ?? defaultOutput()) });
      }
      if (content.interactive) selection.set({ ...selection(), video: true });
      draft.content.set(content);
      draft.selected.set(new Set(selected.map((page) => page.id)));
      draft.rows.set(content.pages.map((page) => {
        const row = previous.get(page.cid);
        return { id: page.id, title: page.index + ". " + page.title, prepared: noMedia,
          quality: row?.quality ?? 0, codec: row?.codec ?? 0, ready: false, error: "" };
      }));
      updateRows(); draft.stage.set("idle"); pump();
    } catch (cause) { if (token === draft.generation) draft.failure.set(errorText(cause)); }
    finally {
      for (const id of acquired) draft.handles.add(id);
      releaseUnused(draft);
      if (token === draft.generation && draft.stage() === "resolving") draft.stage.set("idle");
    }
  }
  function toggle(id: string, checked: boolean) {
    if (draft.stage() !== "idle") return;
    draft.selected.update((old) => { const next = new Set(old); if (checked) next.add(id); else next.delete(id); return next; });
    clearFeedback(); pump();
  }
  function output(patch: Partial<Selection>) {
    if (draft.stage() !== "idle") return;
    selection.set({ ...selection(), ...patch });
    clearFeedback(); updateRows(); pump();
  }
  function retry(id: string) {
    if (draft.stage() !== "idle" || !draft.session) return;
    draft.session.failures.delete(id); draft.session.cache.delete(id); clearFeedback(); updateRows(); pump();
  }
  async function enqueue() {
    if (downloadDisabled()) return;
    const token = draft.generation, request = selection();
    const items = selectedRows().map((row) => ({
      id: row.id, title: row.title, quality: row.quality, codec: row.codec, request, changed: false, reason: "",
    }));
    draft.stage.set("enqueueing"); clearFeedback();
    try {
      const { added, failed } = await dispatch(draft, props.api, items, false, props.onEnqueued);
      if (draft.generation !== token) return;
      draft.selected.update((old) => new Set([...old].filter((id) => !added.has(id))));
      draft.added.set(added.size);
      draft.failure.set(failed.join("\n"));
    } finally {
      if (draft.generation === token) { draft.stage.set("idle"); pump(); }
    }
  }

  if (draft.needsResolve) { draft.needsResolve = false; void resolve(); }
  return <View class="flex-1 min-h-0 gap-3">
    <If when={draft.sources().length} else={<Section title={t("nav.new")}>
      <View class="flex-row items-end gap-3">
        <View class="flex-1"><Field label={t("new.address")} value={draft.address()} onChange={changeAddress}
          placeholder={t("new.paste")} onSubmit={() => { void resolve(); }} testID="content-address" /></View>
        <Action label={t("new.pasteResolve")} disabled={pasting() || draft.stage() !== "idle"} onPress={() => { void pasteAndResolve(); }} />
        <Action label={draft.stage() === "resolving" ? t("new.resolving") : t("new.resolve")} disabled={draft.stage() !== "idle"} onPress={() => { void resolve(); }} />
      </View>
    </Section>}>
      <View class="flex-row gap-3 items-center">
        <Action size="small" label={t("library.back")} onPress={() => props.onBack?.()} />
        <Text class="flex-1 min-w-0 text-foreground text-sm" style={{ numberOfLines: 1 }}>{draft.stage() === "resolving"
          ? t("library.loadingBatch", { done: draft.resolved(), count: draft.sources().length }) : t("library.from")}</Text>
        <Action size="small" label={t("library.reload")} onPress={() => { void resolve(); }} disabled={draft.stage() !== "idle"} />
      </View>
    </If>
    <If when={draft.skipped()}>{(skipped) => <Text class="text-destructive text-sm" style={{ numberOfLines: 2 }}>
      {t("library.partial", { count: skipped().count, reason: skipped().reason })}</Text>}</If>
    <If when={draft.preparing() > 0}><Text class="text-muted-foreground text-xs">{t("new.addingHint")}</Text></If>
    <ErrorMessage text={draft.failure() || (draft.content() && !hasOutput(selection()) ? t("new.chooseOutput") : "")} />
    <If when={draft.added() !== null}><Text class="text-muted-foreground text-sm">{t("new.added", { count: draft.added() ?? 0 })}</Text></If>
    <If when={draft.content()}>{(content) => <>
      <Text class="text-foreground font-semibold" style={{ numberOfLines: 2 }}>{draft.sources().length > 1 ? t("library.batch", { count: draft.sources().length }) : content().title}</Text>
      <If when={content().interactive}><Text class="text-muted-foreground text-sm">{t("new.interactive")}</Text></If>
      <OutputOptions value={selection()} change={output} disabled={draft.stage() !== "idle"} interactive={content().interactive}
        muxed={selectedRows().length > 0 && selectedRows().every((row) => row.prepared.transport === "durl")} />
      <View class="flex-row flex-wrap gap-3 items-center">
        <Check label={t("new.selectAll")} checked={draft.selected().size === draft.rows().length} disabled={draft.stage() !== "idle"}
          onChange={(checked) => { draft.selected.set(checked ? new Set(draft.rows().map((row) => row.id)) : new Set()); clearFeedback(); pump(); }} />
        <Text class="text-muted-foreground text-sm">{t("new.selected", { count: draft.selected().size })}</Text>
        <If when={pending() > 0}><Text class="text-muted-foreground text-xs">{t("new.loading", { done: draft.selected().size - pending(), total: draft.selected().size })}</Text></If>
      </View>
      <EpisodeSettings plans={draft.rows()} totalEpisodes={content().pages.length} batch={draft.sources().length > 1} selected={draft.selected()} video={selection().video} disabled={draft.stage() !== "idle"}
        onToggle={toggle} onRetry={retry} onChange={(rows) => draft.rows.set(rows)} />
      <View class="flex-row gap-3"><Action label={draft.stage() === "enqueueing" ? t("new.adding") : t("new.enqueue", { count: draft.selected().size })} primary disabled={downloadDisabled()} onPress={() => { void enqueue(); }} /></View>
    </>}</If>
  </View>;
}
