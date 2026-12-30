import "../../ui/theme";
import { defaultOutput } from "../../ui/download-options";
import { mount, signal, Text, View } from "nsh";
import type { PreparedView } from "downkyi/native";
import { NewDownloadForm, PendingDownloads, createDownloadDraft, type DownloadApi } from "../../ui/new-download-form";
import { Action } from "../../ui/controls";

const available: PreparedView = { audioAvailable: true, transport: "dash", qualities: [
  { id: 80, label: "1080P 高清", codec: 7, codecLabel: "AVC" },
  { id: 80, label: "1080P 高清", codec: 12, codecLabel: "HEVC" },
  { id: 64, label: "720P 高清", codec: 7, codecLabel: "AVC" },
  { id: 64, label: "720P 高清", codec: 13, codecLabel: "AV1" },
] };

function Fixture() {
  const draft = createDownloadDraft(), expired = signal(false);
  const custom = signal(false);
  const uhd = signal(false);
  const defaults = () => ({ preferredQuality: uhd() ? 120 : 64, preferredCodec: 13, dynamicRange: uhd() ? "auto" : "sdr",
    defaults: { ...defaultOutput(), subtitle: true, subtitleLanguage: "ja", danmaku: true, danmakuFormat: "ass" } });
  const calls = signal(0), submitted = signal<string[]>([]), hold = signal(false), holdSubmit = signal(false);
  const failPrepare = signal(false), failSubmit = signal(false);
  const attempts = new Map<string, number>(), submissions = new Map<string, number>();
  const releases: (() => void)[] = [], submitReleases: (() => void)[] = [];
  let resolution = 0;
  const api: DownloadApi = {
    async resolve(input) {
      resolution++;
      uhd.set(input === "4k");
      const prefix = input === "new" ? "new" : input === "refresh" ? "r" + resolution + "-" : "p";
      return { interactive: input === "story", preferredId: input === "part" ? "p2" : "", title: prefix === "new" ? "新内容" : "示例内容", description: "", cover: "", pages: (input === "story" ? [1] : [1, 2, 3]).map((i) => ({
        id: `${prefix}${i}`, cid: String(i), index: i, title: i === 3 ? "第 3 集：较长的分集标题，与勾选、画质及格式同时展示" : `第 ${i} 集`, duration: 30,
      })) };
    },
    async prepare(id) {
      calls.update((n) => n + 1);
      const attempt = (attempts.get(id) ?? 0) + 1; attempts.set(id, attempt);
      if (failPrepare() && id === "p2" && attempt === 1) throw new Error("模拟媒体接口失败");
      if (hold()) await new Promise<void>((resolve) => releases.push(resolve));
      if (uhd()) return { ...available, qualities: [
        { id: 126, label: "杜比视界", codec: 12, codecLabel: "HEVC" },
        { id: 125, label: "HDR", codec: 12, codecLabel: "HEVC" },
        { id: 120, label: "4K", codec: 12, codecLabel: "HEVC" },
        { id: 120, label: "4K", codec: 13, codecLabel: "AV1" },
      ] };
      return id.startsWith("new") ? { ...available, qualities: available.qualities.filter((q) => q.id === 64 && q.codec === 13) } : available;
    },
    async enqueue(id, selection, quality, codec) {
      const attempt = (submissions.get(id) ?? 0) + 1; submissions.set(id, attempt);
      if (holdSubmit()) await new Promise<void>((resolve) => submitReleases.push(resolve));
      if (expired() && id !== "p3" && attempt === 1) throw new Error("所选画质或编码已不可用，请重新选择");
      if (failSubmit() && id === "p2" && attempt === 1) throw new Error("输出位置已被占用");
      submitted.update((old) => [...old, `${id}:${quality}:${codec}:${selection.video ? "V" : ""}${selection.audio ? "A" : ""}${selection.cover ? "C" : ""}${selection.nfo ? "N" : ""}`]);
      if (custom()) submitted.update((old) => [...old, [selection.audioPreference, selection.subtitleLanguage, selection.subtitleType, selection.danmakuFormat].join("/")]);
      return id;
    },
  };
  return <View class="flex-1 flex-row bg-background">
    <View class="w-48 p-4 border-r border-border bg-sidebar"><Text class="text-sidebar-foreground text-lg font-semibold px-3 py-3">DownKyi</Text><Text class="text-sidebar-foreground text-sm px-3 py-2">新建下载</Text></View>
    <View class="flex-1 min-w-0 min-h-0 p-6 gap-2">
      <NewDownloadForm api={api} draft={draft} settings={custom() ? defaults() : undefined} />
      <If when={expired()}><PendingDownloads draft={draft} api={api} /></If>
      <Text class="text-muted-foreground text-xs">媒体请求 {calls()} · 提交 {submitted().join(", ") || "无"}</Text>
      <View class="flex-row gap-2 flex-wrap">
        <Action label="应用下载偏好" size="small" onPress={() => custom.set(true)} />
        <Action label="模拟画质过期" size="small" onPress={() => expired.set(true)} />
        <Action label="延迟媒体选项" size="small" onPress={() => hold.set(true)} />
        <Action label="返回媒体选项" size="small" onPress={() => { hold.set(false); releases.splice(0).forEach((release) => release()); }} />
        <Action label="分集2加载失败" size="small" onPress={() => failPrepare.set(true)} />
        <Action label="分集2提交失败" size="small" onPress={() => failSubmit.set(true)} />
        <Action label="延迟加入任务" size="small" onPress={() => holdSubmit.set(true)} />
        <Action label="完成加入任务" size="small" onPress={() => { holdSubmit.set(false); submitReleases.splice(0).forEach((release) => release()); }} />
      </View>
    </View>
  </View>;
}
mount(Fixture);
