import "../../ui/theme";
import { currentTheme } from "shadcn-nsh/theme";
import { mount, signal, Text, View } from "nsh";
import type { QualityView } from "downkyi/native";
import { Action } from "../../ui/controls";
import { EpisodeSettings, type EpisodePlan } from "../../ui/episode-settings";

const variants: QualityView[] = [
  { id: 80, label: "1080P 高清", codec: 7, codecLabel: "AVC" },
  { id: 80, label: "1080P 高清", codec: 12, codecLabel: "HEVC" },
  { id: 64, label: "720P 高清", codec: 7, codecLabel: "AVC" },
  { id: 64, label: "720P 高清", codec: 13, codecLabel: "AV1" },
];
function initialPlans(): EpisodePlan[] {
  return Array.from({ length: 120 }, (_, i) => ({
    id: String(i + 1), title: i === 1 ? "第 2 集：较长的分集标题，用于检查画质和格式两列的对齐" : `第 ${i + 1} 集`,
    prepared: { qualities: i === 2 ? variants.filter((q) => q.id === 64) : variants, audioAvailable: true, transport: "dash" },
    quality: i === 2 ? 64 : 80, codec: 7,
  }));
}
function Fixture() {
  const plans = signal(initialPlans()), disabled = signal(false), total = signal(120), video = signal(true);
  return <View testID={`theme-${currentTheme()}`} class="flex-1 min-h-0 p-6 gap-4 bg-background">
    <Text class="text-foreground text-lg font-semibold">确认下载设置</Text>
    <EpisodeSettings plans={plans()} totalEpisodes={total()} video={video()} disabled={disabled()} onChange={(next) => plans.set(next)} />
    <Text testID="confirmation" class="text-muted-foreground text-sm">{plans().slice(0, 3).map((p) => `${p.quality}:${p.codec}`).join(" / ")} · 最后一集 {plans()[plans().length - 1].quality}:{plans()[plans().length - 1].codec}</Text>
    <View class="flex-row gap-2 flex-wrap">
      <Action label="切换忙碌状态" onPress={() => disabled.update((old) => !old)} />
      <Action label="仅选部分分集" onPress={() => total.set(130)} />
      <Action label="无共同格式样本" onPress={() => plans.set(initialPlans().slice(0, 2).map((plan, i) => ({ ...plan, prepared: { ...plan.prepared, qualities: [variants[i * 3]] }, quality: variants[i * 3].id, codec: variants[i * 3].codec })))} />
      <Action label="纯音频样本" onPress={() => video.set(false)} />
    </View>
  </View>;
}
mount(Fixture);
