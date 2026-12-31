import { computed, signal } from "nsh";
import type { Backend, ExistingRequest, Selection } from "downkyi/native";
import type { EpisodePlan } from "./episode-settings";
import { hasOutput, type VideoDefaults } from "./download-options";

export type PickMode = "all" | "none" | "gaps" | "new" | "missing";

export function queued(state?: string) {
  return state === "active" || state === "paused" || state === "failed";
}

// A checked row has two distinct meanings. Automatic selection skips matching
// files and tasks. An explicit check lets the user choose a different stream.
// Neither is permission to force another copy of a completed download.
export function createEpisodeSelection() {
  const wanted = signal(new Map<string, boolean>());
  const states = signal(new Map<string, string>());
  const selected = computed(() => {
    const result = new Set<string>();
    for (const [id, explicit] of wanted()) {
      const state = states().get(id);
      if (explicit || (!queued(state) && state !== "completed")) result.add(id);
    }
    return result;
  });
  const checking = signal(false), failure = signal(""), force = signal(false);
  const verified = new Map<string, string>();
  let epoch = 0;
  function reset(choices = new Map<string, boolean>()) {
    epoch++;
    verified.clear();
    checking.set(false); failure.set(""); force.set(false);
    states.set(new Map());
    wanted.set(choices);
  }
  function toggle(id: string, checked: boolean) {
    const next = new Map(wanted());
    if (checked) next.set(id, true); else next.delete(id);
    wanted.set(next); force.set(false);
  }
  function select(rows: EpisodePlan[], mode: PickMode) {
    const next = new Map<string, boolean>();
    for (const row of rows) {
      const state = states().get(row.id) ?? "new";
      if (mode === "all" && !queued(state)) next.set(row.id, state === "completed");
      if (mode === state || (mode === "gaps" && (state === "new" || state === "missing"))) next.set(row.id, false);
    }
    wanted.set(next); force.set(false);
  }
  function submitted(ids: Set<string>) {
    const next = new Map(wanted());
    for (const id of ids) next.delete(id);
    wanted.set(next); force.set(false);
  }
  // Resolve an entire batch locally before asking the server for stream options.
  // A second pass checks only pairs changed by availability or manual edits.
  async function check(lookup: Backend["existing"], rows: EpisodePlan[], output: Selection, prefs: VideoDefaults, reload: boolean) {
    const token = ++epoch;
    if (reload) verified.clear();
    if (!hasOutput(output)) {
      states.set(new Map()); checking.set(false); failure.set(""); return;
    }
    const requests: ExistingRequest[] = [];
    for (const row of rows) {
      const quality = output.video ? row.quality || prefs.preferredQuality : 0;
      const codec = output.video ? (row.quality ? row.codec : prefs.preferredCodec) : 0;
      if (verified.get(row.id) !== quality + ":" + codec) requests.push({ pageId: row.id, quality, codec });
    }
    if (!requests.length) { checking.set(false); failure.set(""); return; }
    checking.set(true); failure.set(""); force.set(false);
    try {
      const result = await lookup(requests, output);
      if (epoch !== token) return;
      const next = new Map(states());
      requests.forEach(({ pageId, quality, codec }, i) => {
        next.set(pageId, result[i]);
        verified.set(pageId, quality + ":" + codec);
      });
      states.set(next);
    } catch (cause) {
      if (token === epoch) failure.set(String(cause).replace(/^Error: /, ""));
    } finally { if (token === epoch) checking.set(false); }
  }
  return { states, selected, checking, failure, force, reset, select, toggle, submitted, check, wanted };
}
