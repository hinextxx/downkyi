import { Text, View } from "nsh";
import { t } from "nsh/i18n";
import type { QualityView, Selection, SettingsView } from "downkyi/native";
import { Check, Choice } from "./controls";

export const defaultOutput = (): Selection => ({
  video: true, audio: true, cover: false, subtitle: false, danmaku: false, nfo: false,
  audioPreference: "best", subtitleLanguage: "all", subtitleType: "all", danmakuFormat: "both",
});
export const hasOutput = (s: Selection) => s.video || s.audio || s.cover || s.subtitle || s.danmaku || s.nfo;
export type VideoDefaults = Pick<SettingsView, "preferredQuality" | "preferredCodec" | "dynamicRange">;

// Preference order is range, best tier at or below the target, then codec.
// Smart restoration (100) stays an explicit per-episode choice.
export function preferredVideo(choices: QualityView[], prefs: VideoDefaults) {
  let pool = choices.filter((q) => q.id !== 100);
  const target = prefs.preferredQuality;
  const within = pool.filter((q) => !target || q.id <= target || (target >= 120 && (q.id === 125 || q.id === 126)));
  if (within.length) pool = within;
  const range = prefs.dynamicRange;
  const matching = pool.filter((q) => range === "sdr" ? q.id !== 125 && q.id !== 126
    : range === "hdr" ? q.id === 125 : range === "dolby" ? q.id === 126 : true);
  if (matching.length) pool = matching;
  if (!pool.length) return undefined;
  // HDR and Dolby Vision have distinct IDs above 4K. An explicit tier
  // takes precedence over these alternatives unless a range was requested.
  if (target && pool.some((q) => q.id === target)) pool = pool.filter((q) => q.id === target);
  const tier = pool.reduce((id, q) => within.length ? Math.max(id, q.id) : Math.min(id, q.id), pool[0].id);
  return pool.find((q) => q.id === tier && q.codec === prefs.preferredCodec) ?? pool.find((q) => q.id === tier);
}

export function LabeledChoice(props: {
  label: string; testID: string; value: string; items: [string, string][];
  onChange: (s: string) => void; disabled?: boolean;
}) {
  return <View class="flex-1 min-w-0 max-w-64 gap-1">
    <Text class="text-muted-foreground text-xs">{props.label}</Text>
    <Choice label={props.label} testID={props.testID} value={props.value} disabled={props.disabled}
      items={props.items.map(([value, title]) => ({ value, title }))} onChange={props.onChange} />
  </View>;
}

export function VideoOptions(props: { value: VideoDefaults; change: (v: Partial<VideoDefaults>) => void }) {
  return <View class="flex-row gap-3">
    <LabeledChoice label={t("episode.quality")} testID="preferred-quality" value={String(props.value.preferredQuality)}
      items={[["0", t("prefs.best")], ["127", "8K"], ["122", "4K · SDR+"], ["120", "4K"], ["116", "1080P 60 fps"],
        ["112", t("feedback.highBitrate", { name: "1080P" })], ["80", "1080P"], ["74", "720P 60 fps"], ["64", "720P"], ["32", "480P"], ["16", "360P"]]}
      onChange={(v) => props.change({ preferredQuality: Number(v) })} />
    <LabeledChoice label={t("episode.codec")} testID="preferred-codec" value={String(props.value.preferredCodec)}
      items={[["0", t("prefs.auto")], ["7", "AVC"], ["12", "HEVC"], ["13", "AV1"]]}
      onChange={(v) => props.change({ preferredCodec: Number(v) })} />
    <LabeledChoice label={t("prefs.range")} testID="preferred-range" value={props.value.dynamicRange}
      items={[["auto", t("prefs.auto")], ["sdr", t("prefs.sdr")], ["hdr", t("prefs.hdr")], ["dolby", t("prefs.dolby")]]}
      onChange={(dynamicRange) => props.change({ dynamicRange })} />
  </View>;
}

export function OutputOptions(props: {
  value: Selection; change: (v: Partial<Selection>) => void; disabled?: boolean; interactive?: boolean; defaults?: boolean; muxed?: boolean;
}) {
  return <View class="gap-2">
    <View class="flex-row gap-4 flex-wrap">
      <Check label={t("new.video")} checked={props.value.video} disabled={props.interactive || props.disabled} onChange={(video) => props.change({ video })} />
      <Check label={t("new.audio")} checked={props.value.audio} disabled={props.disabled} onChange={(audio) => props.change({ audio })} />
      <Check label={t("new.cover")} checked={props.value.cover} disabled={props.disabled} onChange={(cover) => props.change({ cover })} />
      <Check label={t("new.comments")} checked={props.value.danmaku} disabled={props.disabled} onChange={(danmaku) => props.change({ danmaku })} />
      <Check label={t("new.subtitles")} checked={props.value.subtitle} disabled={props.disabled} onChange={(subtitle) => props.change({ subtitle })} />
      <Check label={t("files.nfo")} checked={props.value.nfo} disabled={props.disabled} onChange={(nfo) => props.change({ nfo })} />
    </View>
    <If when={props.defaults || (props.value.audio && !props.muxed) || props.value.danmaku || props.value.subtitle}>
      <View class="flex-row gap-2">
        <If when={props.defaults || (props.value.audio && !props.muxed)}>
          <LabeledChoice label={t("prefs.audio")} testID="audio-preference" value={props.value.audioPreference} disabled={props.disabled}
            items={[["best", t("prefs.best")], ["flac", t("prefs.lossless")], ["eac3", t("prefs.surround")], ["aac", t("prefs.standard")]]}
            onChange={(audioPreference) => props.change({ audioPreference })} />
        </If>
        <If when={props.defaults || props.value.danmaku}>
          <LabeledChoice label={t("prefs.danmaku")} testID="danmaku-format" value={props.value.danmakuFormat} disabled={props.disabled}
            items={[["both", "XML + ASS"], ["xml", "XML"], ["ass", "ASS"]]} onChange={(danmakuFormat) => props.change({ danmakuFormat })} />
        </If>
        <If when={props.defaults || props.value.subtitle}>
          <LabeledChoice label={t("prefs.language")} testID="subtitle-language" value={props.value.subtitleLanguage} disabled={props.disabled}
            items={[["all", t("prefs.all")], ["zh-Hans", "简体中文"], ["zh-Hant", "繁體中文"], ["en", "English"], ["ja", "日本語"], ["ko", "한국어"]]}
            onChange={(subtitleLanguage) => props.change({ subtitleLanguage })} />
          <LabeledChoice label={t("prefs.type")} testID="subtitle-type" value={props.value.subtitleType} disabled={props.disabled}
            items={[["all", t("prefs.all")], ["standard", t("prefs.human")], ["ai", t("prefs.ai")]]}
            onChange={(subtitleType) => props.change({ subtitleType })} />
        </If>
      </View>
    </If>
  </View>;
}
