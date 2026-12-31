import { t } from "nsh/i18n";
import { coreText, qualityLabel } from "./messages";
import { computed, createMotion, List, Text, View } from "nsh";
import type { PreparedView, QualityView } from "downkyi/native";
import { Action, Check, Choice } from "./controls";
import { panelEnter } from "./motion";

/** A page's editable confirmation draft. Rust revalidates it at admission. */
export type EpisodePlan = { id: string; title: string; prepared: PreparedView; quality: number; codec: number; ready?: boolean; error?: string };

function qualityItems(qualities: QualityView[]) {
  return qualities.filter((q, index, all) => all.findIndex((other) => other.id === q.id) === index)
    .map((q) => ({ value: String(q.id), title: qualityLabel(q.label) }));
}
function formatItems(qualities: QualityView[], quality: number | null) {
  return qualities.filter((q) => q.id === quality).map((q) => ({ value: String(q.codec), title: q.codec === 0 ? t("episode.default") : q.codecLabel }));
}
function commonQualities(plans: EpisodePlan[]) {
  return plans[0]?.prepared.qualities.filter((q) => plans.every((plan) => plan.prepared.qualities.some((other) => other.id === q.id && other.codec === q.codec))) ?? [];
}
function commonValue(plans: EpisodePlan[], field: "quality" | "codec") {
  return plans.length && plans.every((plan) => plan[field] === plans[0][field]) ? plans[0][field] : null;
}

function existingLabel(state?: string) {
  switch (state) {
    case "completed": return t("selection.completed");
    case "active": return t("selection.active");
    case "paused": return t("selection.paused");
    case "failed": return t("selection.failed");
    case "missing": return t("selection.missing");
    default: return "";
  }
}

/** Confirms whole-series defaults and optional per-episode overrides. */
export function EpisodeSettings(props: { plans: EpisodePlan[]; totalEpisodes: number; batch?: boolean; video: boolean; disabled?: boolean; onChange: (plans: EpisodePlan[]) => void; selected?: Set<string>; states?: ReadonlyMap<string, string>; onToggle?: (id: string, checked: boolean) => void; onRetry?: (id: string) => void }) {
  const enter = createMotion({ enter: panelEnter });
  const isSelected = (id: string) => !props.selected || props.selected.has(id);
  const selected = computed(() => props.plans.filter((p) => isSelected(p.id)));
  const loading = () => selected().some((p) => p.ready === false && !p.error);
  const failed = () => selected().some((p) => !!p.error);
  const common = computed(() => loading() || failed() ? [] : commonQualities(selected()));
  const sharedQuality = () => commonValue(selected(), "quality");
  const sharedCodec = () => commonValue(selected(), "codec");
  const scope = () => selected().length === props.totalEpisodes ? (props.batch ? t("library.all") : t("episode.all")) : t("episode.selected");
  const placeholder = (plan: EpisodePlan) => !isSelected(plan.id) ? t("episode.none") : plan.error ? t("episode.unavailable") : plan.ready === false ? t("episode.loading") : t("common.choose");

  function setAllQuality(value: string) {
    const quality = Number(value), available = common().filter((q) => q.id === quality);
    const chosen = available.find((q) => q.codec === sharedCodec()) ?? available[0];
    if (!chosen || props.disabled) return;
    props.onChange(props.plans.map((plan) => isSelected(plan.id) ? { ...plan, quality, codec: chosen.codec } : plan));
  }
  function setAllFormat(value: string) {
    const quality = sharedQuality(), codec = Number(value);
    if (props.disabled || !common().some((q) => q.id === quality && q.codec === codec)) return;
    props.onChange(props.plans.map((plan) => isSelected(plan.id) ? { ...plan, codec } : plan));
  }
  function setPageQuality(id: string, value: string) {
    if (props.disabled) return;
    const quality = Number(value);
    props.onChange(props.plans.map((plan) => {
      if (plan.id !== id) return plan;
      const choices = plan.prepared.qualities.filter((q) => q.id === quality);
      const chosen = choices.find((q) => q.codec === plan.codec) ?? choices[0];
      return chosen ? { ...plan, quality, codec: chosen.codec } : plan;
    }));
  }
  function setPageFormat(id: string, value: string) {
    if (props.disabled) return;
    const codec = Number(value);
    props.onChange(props.plans.map((plan) => plan.id === id && plan.prepared.qualities.some((q) => q.id === plan.quality && q.codec === codec) ? { ...plan, codec } : plan));
  }

  return <View class="flex-1 min-h-0 gap-2" style={enter.style}>
    <If when={props.video}>
      <View class="flex-row gap-3">
        <Text class="flex-1 text-muted-foreground text-sm">{t("episode.title")}</Text>
        <Text class="w-40 text-muted-foreground text-sm">{t("episode.quality")}</Text>
        <Text class="w-32 text-muted-foreground text-sm">{t("episode.codec")}</Text>
      </View>
      <If when={props.plans.length > 1}>
        <View class="gap-2 border-b border-border pb-2">
          <View class="flex-row gap-3 items-center">
            <Text class="flex-1 text-foreground text-sm font-semibold">{scope()}</Text>
            <View class="w-40"><Choice label={t("episode.forQuality", { name: scope() })} testID="series-quality"
              value={sharedQuality() === null ? "" : String(sharedQuality())} items={qualityItems(common())}
              placeholder={loading() ? t("episode.loading") : failed() ? t("episode.someUnavailable") : common().length ? t("episode.mixed") : selected().length ? t("episode.noCommon") : t("episode.none")} disabled={props.disabled || !common().length} onChange={setAllQuality} /></View>
            <View class="w-32"><Choice label={t("episode.forCodec", { name: scope() })} testID="series-format"
              value={sharedQuality() === null || sharedCodec() === null ? "" : String(sharedCodec())} items={formatItems(common(), sharedQuality())}
              placeholder={t("episode.mixed")} disabled={props.disabled || formatItems(common(), sharedQuality()).length === 0} onChange={setAllFormat} /></View>
          </View>
          <Text class="text-muted-foreground text-xs">{loading() ? t("episode.loadingHint") : failed() ? t("episode.failedHint") : common().length ? t("episode.applyHint", { count: selected().length }) : selected().length ? t("episode.noCommonHint") : t("episode.selectHint")}</Text>
        </View>
      </If>
    </If>
    <List each={props.plans} keyExtractor={(plan) => plan.id} estimatedItemSize={56} class="flex-1 min-h-0" testID="episode-plans">
      {(plan) => <View class="flex-row gap-3 items-center py-2 border-b border-border">
        <View class="flex-1 min-w-0 gap-1">
          <If when={props.onToggle} else={<Text class="text-foreground text-sm">{plan().title}</Text>}>
            <Check label={plan().title} checked={isSelected(plan().id)} disabled={props.disabled} lines={2} onChange={(checked) => props.onToggle?.(plan().id, checked)} />
          </If>
          <If when={existingLabel(props.states?.get(plan().id))}>
            <Text class="pl-6 text-muted-foreground text-xs">{existingLabel(props.states?.get(plan().id))}</Text>
          </If>
          <If when={isSelected(plan().id) && plan().error}>
            <Text class="text-destructive text-xs">{coreText(plan().error ?? "")}</Text>
            <If when={props.onRetry}><Action label={t("episode.retry")} size="small" disabled={props.disabled} accessibilityLabel={t("episode.retryLabel", { name: plan().title })} onPress={() => props.onRetry?.(plan().id)} /></If>
          </If>
        </View>
        <If when={props.video}>
          <View class="w-40"><Choice label={t("episode.forQuality", { name: plan().title })} testID={`episode-quality-${plan().id}`}
            value={String(plan().quality)} items={qualityItems(plan().prepared.qualities)} placeholder={placeholder(plan())} disabled={props.disabled || !isSelected(plan().id) || plan().ready === false || !!plan().error}
            onChange={(value) => setPageQuality(plan().id, value)} /></View>
          <View class="w-32"><Choice label={t("episode.forCodec", { name: plan().title })} testID={`episode-format-${plan().id}`}
            value={String(plan().codec)} items={formatItems(plan().prepared.qualities, plan().quality)} placeholder={placeholder(plan())} disabled={props.disabled || !isSelected(plan().id) || plan().ready === false || !!plan().error}
            onChange={(value) => setPageFormat(plan().id, value)} /></View>
        </If>
      </View>}
    </List>
  </View>;
}
