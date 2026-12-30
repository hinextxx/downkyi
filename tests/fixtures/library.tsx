import "../../ui/theme";
import { mount, signal, Text, View } from "nsh";
import type { LibraryItem, LibraryPageView } from "downkyi/native";
import { createWorkspace, NewDownload, Sidebar } from "../../ui/new-download";
import { Action } from "../../ui/controls";

const item = (address: string, title: string, author = "山野放映室"): LibraryItem =>
  ({ address, title, author, count: 8, duration: 745, progress: 0, detail: "" });
const clips = [item("av123", "初春的海岸线"), item("av456", "山间的小路", "行走笔记")];
const page = (items: LibraryItem[], next = "", title = ""): LibraryPageView => ({ items, next, title });

function Fixture() {
  const session = signal({ loggedIn: true, name: "用户", mid: "7", persistence: "saved" });
  const history = clips.concat([item("av987", "一座城市的清晨"), item("av665", "漫步老街 · 散步与建筑记录", "行走笔记"),
    item("av885", "春天的列车"), item("av675", "山谷里的云海", "沿途风景"), item("av302", "雨后的小镇")])
    .map((r, i) => ({ ...r, progress: i % 3 === 1 ? -1 : (i + 1) * 81, duration: 745 + i * 43 }));
  let failed = false, unavailable = true, expired = false;
  let finishHistory: (() => void) | undefined;
  const api = {
    async libraryPage(feed: string, target: string, cursor: string) {
      switch (feed) {
        case "favorites": return page([item("10", "自然与旅行"), item("12", "待整理")]);
        case "collected": return page([]);
        case "folder": return target === "10" ? page(clips, "", "自然与旅行") : page([item("av123", "初春的海岸线"), item("av777", "失效视频"), item("av789", "重复片段")]);
        case "history":
          if (session().mid === "9") {
            await new Promise<void>((done) => { finishHistory = done; });
            return page([item("av989", "旧请求的结果")]);
          }
          return cursor === "8:327:archive" ? page([item("av888", "新的一页")]) : page(history, "8:327:archive");
        case "later":
          if (session().mid === "9") { expired = true; throw new Error("Bilibili 返回错误 -101"); }
          return page(clips);
        case "space":
          if (!session().loggedIn) throw new Error("Bilibili 暂时限制了访问，请稍后重试");
          return page(Array.from({ length: 20 }, (_, i) => item("av" + (1000+i), "旅行日记 " + (i + 1))));
        case "anime":
          finishHistory?.();
          return page([item("ss20", "海岛生活")]);
        case "series": {
          if (!failed) { failed = true; throw new Error("网络请求失败"); }
          return page([item("ss21", "大山深处")]);
        }
        default: throw new Error("Unexpected feed");
      }
    },
    async libraryTarget(input: string) { return { kind: "space", value: input }; },
    async resolve(address: string) {
      if (address === "av777" && unavailable) { unavailable = false; throw new Error("不可用"); }
      const parts = address === "av456" ? [1, 2] : [1];
      return { interactive: false, title: address, description: "", cover: "", preferredId: parts.length === 2 ? address + "-2" : "",
        pages: parts.map((i) => ({ id: address + "-" + i, cid: (address === "av789" ? "av123" : address) + "-" + i, title: parts.length === 1 ? "正片" : "第 " + i + " 部", index: i, duration: 745 })) };
    },
    async prepare() { return { audioAvailable: true, transport: "dash", qualities: [{ id: 80, label: "1080P 高清", codec: 7, codecLabel: "AVC" }] }; },
    async enqueue() { return "queued"; },
  };
  const workspace = createWorkspace(api, session, async () => {
    if (expired) session.set({ loggedIn: false, name: "", mid: "", persistence: "expired" });
  });
  workspace.showLibrary("history");
  return <View class="flex-1 flex-row bg-background">
    <Sidebar workspace={workspace} />
    <View class="flex-1 min-w-0 min-h-0 p-6 gap-4">
      <NewDownload workspace={workspace} session={session()} />
      <If when={workspace.inAccount()}>
        <Text>账号</Text>
        <Action label="退出登录" onPress={() => session.set({ loggedIn: false, name: "", mid: "", persistence: "" })} />
        <Action label="登录其他账号" onPress={() => session.set({ loggedIn: true, name: "访客", mid: "9", persistence: "memory" })} />
      </If>
    </View>
  </View>;
}
mount(Fixture);
