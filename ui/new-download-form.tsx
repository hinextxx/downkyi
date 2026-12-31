import { t } from "nsh/i18n";
import { coreText, qualityChanged } from "./messages";
import { Clipboard, Text, View, cleanup, computed, signal } from "nsh";
import type { Backend, ContentView, LibraryItem, PreparedView, Selection, SettingsView } from "downkyi/native";
import { Action, Check, ErrorMessage, Field, Section } from "./controls";
import { OutputOptions, defaultOutput, hasOutput, preferredVideo, type VideoDefaults } from "./download-options";
import { EpisodeSettings, type EpisodePlan } from "./episode-settings";
import { createEpisodeSelection, queued, type PickMode } from "./episode-selection";

export type DownloadApi = Pick<Backend, "resolve" | "prepare" | "enqueue">
  & Partial<Pick<Backend, "libraryTarget" | "releasePages" | "existing" | "enqueueChecked">>;
type Pending = {
  id: string; title: string; request: Selection; quality: number; codec: number; force: boolean; reason: string; changed: boolean;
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
  const history = createEpisodeSelection();
  return {
    sources: signal<LibraryItem[]>([]), sourceCount: signal(0), resolved: signal(0), needsResolve: false,
    skipped: signal<{ count: number; reason: string } | null>(null),
    address: signal(""), content: signal<ContentView | null>(null), rows: signal<EpisodePlan[]>([]), history,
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
  draft.content.set(null); draft.rows.set([]); draft.history.reset(); draft.sourceCount.set(0);
  draft.stage.set("idle"); draft.failure.set(""); draft.added.set(null);
  releaseUnused(draft);
}

// The native resolver still validates each URL/ID and expands short links.
// Preserve the case-sensitive part of BV IDs when normalizing pasted prefixes.
function addresses(input: string) {
  const distinct = new Set<string>();
  for (const line of input.split(/[\r\n]+/)) {
    const text = line.trim();
    if (!text) continue;
    const words = text.split(/\s+/);
    if (words.every((w) => /^(?:https?:\/\/|BV[\da-z]{10}$|(?:av|ep|ss)\d+$)/i.test(w))) {
      for (const word of words) {
        if (/^https?:\/\//i.test(word)) distinct.add(word);
        else distinct.add(/^BV/i.test(word) ? "BV" + word.slice(2) : word.toLowerCase());
      }
    } else {
      // A share caption may precede a link without any space.
      for (const address of text.match(/https?:\/\/[^\s<>]+/gi) ?? [text]) distinct.add(address);
    }
  }
  return [...distinct];
}

// Keep the native page handles so naming, series folders, download preferences
// and task identity are the same as when the source link is entered by hand.
async function resolveSources(draft: DownloadDraft, sources: { address: string; title?: string }[], resolve: DownloadApi["resolve"], token: number): Promise<ContentView | null> {
  const pages: ContentView["pages"] = [], seen = new Set<string>();
  let interactive = false, failures = 0, reason = "";
  for (const source of sources) {
    if (draft.generation !== token) return null;
    try {
      const content = await resolve(source.address);
      if (draft.generation !== token) return null;
      if (!content.pages.length) throw new Error("new.noEpisodes");
      const members = content.pages.filter((p) => !content.preferredId || p.id === content.preferredId);
      if (!members.length) throw new Error("new.noEpisodes");
      for (const page of members) {
        if (seen.has(page.cid)) continue;
        seen.add(page.cid);
        const name = source.title || content.title;
        const title = page.title && page.title !== name ? name + " · " + page.title : name;
        pages.push({ ...page, title, index: pages.length + 1 });
      }
      interactive ||= content.interactive;
    } catch (cause) {
      if (draft.generation !== token) return null;
      failures++;
      if (!reason) reason = (source.title || t("selection.inputNumber", { number: draft.resolved() + 1 })) + " · " + coreText(errorText(cause));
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
        const quality = best?.id ?? item.quality, codec = best?.codec ?? item.codec;
        if (api.enqueueChecked) await api.enqueueChecked(item.id, item.request, quality, codec, item.force && !useBest);
        else await api.enqueue(item.id, item.request, quality, codec);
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
      draft.history.submitted(added);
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
  const history = draft.history;
  const hasMedia = () => selection().video || selection().audio;
  const selectedRows = computed(() => draft.rows().filter((row) => history.selected().has(row.id)));
  const inQueue = computed(() => selectedRows().some((row) => queued(history.states().get(row.id))));
  const completed = computed(() => selectedRows().filter((row) => history.states().get(row.id) === "completed").length);
  const selectable = computed(() => draft.rows().filter((row) => !queued(history.states().get(row.id))));
  const hasMatches = computed(() => draft.rows().some((row) => (history.states().get(row.id) ?? "new") !== "new"));
  const hasMissing = computed(() => draft.rows().some((row) => history.states().get(row.id) === "missing"));
  const pending = () => hasMedia() ? selectedRows().filter((row) => row.ready === false && !row.error).length : 0;
  const unavailable = () => hasMedia() && selectedRows().some((row) => !!row.error);
  const checking = () => history.checking() || !!history.failure();
  const downloadDisabled = () => draft.stage() !== "idle" || checking() || inQueue() || (!!completed() && !history.force())
    || !history.selected().size || !hasOutput(selection()) || pending() > 0 || unavailable() || (selection().video && selectedRows().some((row) => !row.quality));

  function checkHistory(reload = false) {
    if (!api.existing) { pump(); return; }
    const session = draft.session;
    void history.check((pages, output) => api.existing!(pages, output), draft.rows(), selection(), draft.preferences, reload)
      .then(() => { if (draft.session === session) pump(); });
  }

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
    if (!session || !hasMedia() || checking() || draft.stage() !== "idle") return;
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
      if (draft.session === session && !session.inflight.size && !history.failure()) checkHistory();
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
    const batch = draft.sources().length ? draft.sources() : addresses(input).map((address) => ({ address }));
    draft.sourceCount.set(batch.length);
    draft.stage.set("resolving"); clearFeedback(); draft.skipped.set(null); draft.resolved.set(0);
    try {
      const target = api.libraryTarget && props.onLibrary && !draft.sources().length && batch.length === 1
        ? await api.libraryTarget(batch[0].address) : null;
      if (token !== draft.generation) return;
      if (target && (target.kind === "space" || target.kind === "folder")) {
        props.onLibrary?.(target.kind, target.value);
        return;
      }
      const content = batch.length > 1 ? await resolveSources(draft, batch, fetchContent, token) : await fetchContent(target?.value ?? batch[0].address);
      if (!content || token !== draft.generation) return;
      if (!content.pages.length) throw new Error("new.noEpisodes");
      // Rust issues fresh handles on every resolve. Match the old choices by CID.
      const old = draft.content();
      const byId = new Map(draft.rows().map((row) => [row.id, row]));
      const previous = new Map(old?.pages.map((page) => [page.cid, byId.get(page.id)]));
      const refreshing = content.pages.some((page) => previous.has(page.cid));
      const checked = history.wanted();
      const selected = new Map<string, boolean>();
      for (const page of content.pages) {
        const prior = previous.get(page.cid);
        if (prior) {
          const explicit = checked.get(prior.id);
          if (explicit !== undefined) selected.set(page.id, explicit);
        } else if (!content.preferredId || page.id === content.preferredId) selected.set(page.id, false);
      }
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
      history.reset(selected);
      draft.rows.set(content.pages.map((page) => {
        const row = previous.get(page.cid);
        return { id: page.id, title: page.index + ". " + page.title, prepared: noMedia,
          quality: row?.quality ?? 0, codec: row?.codec ?? 0, ready: false, error: "" };
      }));
      updateRows(); draft.stage.set("idle"); checkHistory(true);
    } catch (cause) { if (token === draft.generation) draft.failure.set(errorText(cause)); }
    finally {
      for (const id of acquired) draft.handles.add(id);
      releaseUnused(draft);
      if (token === draft.generation && draft.stage() === "resolving") {
        draft.stage.set("idle"); pump();
      }
    }
  }
  function toggle(id: string, checked: boolean) {
    if (draft.stage() !== "idle") return;
    history.toggle(id, checked);
    clearFeedback(); pump();
  }
  function pick(mode: PickMode) {
    if (draft.stage() !== "idle" || checking()) return;
    history.select(draft.rows(), mode); clearFeedback(); pump();
  }
  function output(patch: Partial<Selection>) {
    if (draft.stage() !== "idle") return;
    selection.set({ ...selection(), ...patch });
    clearFeedback(); updateRows(); checkHistory(true);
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
      force: history.force() && history.states().get(row.id) === "completed",
    }));
    draft.stage.set("enqueueing"); clearFeedback();
    try {
      const { added, failed } = await dispatch(draft, props.api, items, false, props.onEnqueued);
      if (draft.generation !== token) return;
      history.submitted(added);
      draft.added.set(added.size);
      draft.failure.set(failed.join("\n"));
    } finally {
      if (draft.generation === token) { draft.stage.set("idle"); checkHistory(true); }
    }
  }

  if (draft.needsResolve) { draft.needsResolve = false; void resolve(); }
  else if (draft.content() && draft.stage() === "idle") checkHistory(true);
  return <View class="flex-1 min-h-0 gap-3">
    <If when={draft.sources().length} else={<Section title={t("nav.new")}>
      <View class="flex-row items-end gap-3">
        <View class="flex-1 min-w-0"><Field label={t("new.address")} value={draft.address()} onChange={changeAddress}
          multiline grow={2} submitBehavior="submit" placeholder={t("selection.paste")} onSubmit={() => { void resolve(); }} testID="content-address" /></View>
        <Action label={t("new.pasteResolve")} disabled={pasting() || draft.stage() !== "idle"} onPress={() => { void pasteAndResolve(); }} />
        <Action label={draft.stage() === "resolving" ? t("new.resolving") : t("new.resolve")} disabled={draft.stage() !== "idle"} onPress={() => { void resolve(); }} />
      </View>
      <If when={draft.stage() === "resolving" && draft.sourceCount() > 1}>
        <Text class="text-muted-foreground text-sm">{t("library.loadingBatch", { done: draft.resolved(), count: draft.sourceCount() })}</Text>
      </If>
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
      <Text class="text-foreground font-semibold" style={{ numberOfLines: 2 }}>{draft.sourceCount() > 1 ? t("selection.parts", { count: content().pages.length }) : content().title}</Text>
      <If when={content().interactive}><Text class="text-muted-foreground text-sm">{t("new.interactive")}</Text></If>
      <OutputOptions value={selection()} change={output} disabled={draft.stage() !== "idle"} interactive={content().interactive}
        muxed={selectedRows().length > 0 && selectedRows().every((row) => row.prepared.transport === "durl")} />
      <View class="flex-row flex-wrap gap-2 items-center">
        <Check label={t("new.selectAll")} checked={!!selectable().length && selectable().every((row) => history.selected().has(row.id))}
          disabled={draft.stage() !== "idle" || checking() || !selectable().length} onChange={(checked) => pick(checked ? "all" : "none")} />
        <If when={hasMatches()}>
          <Action label={t("selection.gaps")} size="small" disabled={draft.stage() !== "idle" || checking()} onPress={() => pick("gaps")} />
          <If when={hasMissing()}>
            <Action label={t("selection.new")} size="small" disabled={draft.stage() !== "idle" || checking()} onPress={() => pick("new")} />
            <Action label={t("selection.lost")} size="small" disabled={draft.stage() !== "idle" || checking()} onPress={() => pick("missing")} />
          </If>
        </If>
        <Text class="text-muted-foreground text-sm">{t("new.selected", { count: history.selected().size })}</Text>
        <If when={history.checking()}><Text class="text-muted-foreground text-xs">{t("selection.checking")}</Text></If>
        <If when={!checking() && pending() > 0}><Text class="text-muted-foreground text-xs">{t("new.loading", { done: history.selected().size - pending(), total: history.selected().size })}</Text></If>
      </View>
      <EpisodeSettings plans={draft.rows()} totalEpisodes={content().pages.length} batch={draft.sourceCount() > 1} selected={history.selected()} states={history.states()} video={selection().video} disabled={draft.stage() !== "idle"}
        onToggle={toggle} onRetry={retry} onChange={(rows) => { draft.rows.set(rows); clearFeedback(); checkHistory(); }} />
      <View class="flex-row gap-3 items-center">
        <Action label={draft.stage() === "enqueueing" ? t("new.adding") : t("new.enqueue", { count: history.selected().size })} primary disabled={downloadDisabled()} onPress={() => { void enqueue(); }} />
        <If when={history.failure()}>
          <Action label={t("common.retry")} size="small" onPress={() => checkHistory(true)} />
          <Text class="flex-1 text-destructive text-xs" style={{ numberOfLines: 2 }}>{coreText(history.failure())}</Text>
        </If>
        <If when={!checking() && inQueue()}>
          <Text class="flex-1 text-muted-foreground text-xs">{t("selection.conflict")}</Text>
        </If>
        <If when={!checking() && !inQueue() && completed() > 0}>
          <Check label={t("selection.force", { count: completed() })} checked={history.force()} disabled={draft.stage() !== "idle"} onChange={(force) => history.force.set(force)} />
        </If>
      </View>
    </>}</If>
  </View>;
}
