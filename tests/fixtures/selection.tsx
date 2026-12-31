import "../../ui/theme";
import { mount, signal, Text, View } from "nsh";
import { NewDownloadForm, type DownloadApi } from "../../ui/new-download-form";

function Fixture() {
  const submitted = signal<string[]>([]), sources = signal(0), media = signal(0);
  const existing = ["completed", "missing", "active", "new", "paused", "failed"];
  let readFailed = false, alreadyCompleted = false;
  const api: DownloadApi = {
    async resolve(address) {
      sources.update((n) => n + 1);
      if (address === "av404") throw new Error("模拟解析失败");
      const series = address === "ss1";
      const cid = address === "av42" ? "BV1234567890" : address;
      return { title: address, interactive: false, cover: "", description: "", preferredId: "",
        pages: Array.from({ length: series ? existing.length : 1 }, (_, i) => ({
          id: address + "-" + i, cid: cid + "-" + i, index: i + 1, title: "第 " + (i + 1) + " 集", duration: 60,
        })) };
    },
    async existing(pages, selection) {
      if (pages[0]?.pageId === "av500-0" && !readFailed) { readFailed = true; throw new Error("无法读取下载记录"); }
      if (pages[0]?.pageId === "av409-0" && alreadyCompleted) return ["completed"];
      return pages.map((p) => p.pageId.startsWith("ss1-") && !selection.cover && (!p.quality || p.quality === 80) && (!p.codec || p.codec === 7)
        ? existing[Number(p.pageId.slice(4))] : "new");
    },
    async prepare() {
      media.update((n) => n + 1);
      return { audioAvailable: true, transport: "dash", qualities: [
        { id: 80, label: "1080P 高清", codec: 7, codecLabel: "AVC" },
        { id: 80, label: "1080P 高清", codec: 12, codecLabel: "HEVC" },
        { id: 64, label: "720P 高清", codec: 7, codecLabel: "AVC" },
      ] };
    },
    async enqueue() { throw new Error("Checked admission required"); },
    async enqueueChecked(id, selection, quality, codec, force) {
      if (id === "av409-0" && !force) { alreadyCompleted = true; throw new Error("已下载相同内容"); }
      submitted.update((old) => [...old, id + "/" + quality + "/" + codec + (force ? "/force" : "")]);
      return id;
    },
  };
  return <View class="flex-1 bg-background p-6 gap-2">
    <NewDownloadForm api={api} />
    <Text class="text-muted-foreground text-xs">来源 {sources()} · 媒体 {media()} · 提交 {submitted().join(", ")}</Text>
  </View>;
}
mount(Fixture);
