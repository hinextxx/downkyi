import { expect, open, test } from "nsh/test";

test("pauses, starts and retries individual tasks with inline directory and removal controls", async () => {
  const app = await open("./tests/fixtures/task-workspace.tsx", { platform: "macos", locale: "zh-CN", width: 1100, height: 760 });
  await app.waitFor("role:progressbar[当前媒体下载进度：01 下载中]");
  expect(app.texts().map((text) => text.replaceAll("\u00a0", " "))).toContain("正在下载媒体 · 50% · 32.0 MB / 64.0 MB");
  expect(app.texts()).toContain("2.0 MB/s · 剩余 00:16");
  await app.press("label:暂停：01 下载中");
  expect(app.shows("2.0 MB/s · 剩余 00:16")).toBe(false);
  expect(app.texts()).toContain("pause:1 · 批量调用 0");
  await app.press("label:开始：01 下载中");
  expect(app.texts()).toContain("start:1 · 批量调用 0");
  await app.press("label:重试：03 失败");
  expect(app.texts()).toContain("retry:3 · 批量调用 0");
  await app.press("label:定位文件：04 已完成");
  expect(app.texts()).toContain("reveal:/downloads/示例视频/04.mp4 · 批量调用 0");
  await app.press("label:打开目录：04 已完成");
  expect(app.texts()).toContain("open:/downloads/示例视频 · 批量调用 0");
  app.onDialog(() => "取消");
  await app.press("label:移除：04 已完成");
  expect(app.texts()).toContain("04 已完成");
  app.onDialog(() => "移除");
  await app.press("label:移除：04 已完成");
  expect(app.texts()).toContain("remove:4 · 批量调用 0");
  expect(app.texts()).toContain("显示 39 / 39 项任务");
});

test("bulk controls include hidden tasks and never restart completed records", async () => {
  const app = await open("./tests/fixtures/task-workspace.tsx", { platform: "macos", locale: "zh-CN", width: 840, height: 600, colorScheme: "dark", reducedMotion: true });
  await app.type("id:task-search", "04 已完成");
  expect(app.texts()).toContain("显示 1 / 40 项任务");
  await app.press("全部开始");
  await app.waitFor("已开始 36 项任务");
  await app.press("重试失败");
  await app.waitFor("已重试 1 项任务");
  await app.press("全部暂停");
  await app.waitFor("已请求暂停 39 项任务");
  expect(app.texts()).toContain("04 已完成");
  expect(app.enabled("全部暂停")).toBe(false);
  expect(app.enabled("重试失败")).toBe(false);
});

test("disables duplicate bulk commands and keeps actions attached to recycled task identities", async () => {
  const app = await open("./tests/fixtures/task-workspace.tsx", { platform: "macos", locale: "zh-CN", width: 1100, height: 760 });
  await app.press("等待批量完成");
  await app.press("全部开始");
  expect(app.enabled("全部开始")).toBe(false);
  expect(app.enabled("label:暂停：01 下载中")).toBe(false);
  await app.press("完成批量操作");
  await app.waitFor("已开始 36 项任务");
  expect(app.texts()).toContain("start:all · 批量调用 1");
  await app.scroll("id:task-list", 4000);
  await app.press("label:暂停：40 分集标题");
  expect(app.texts()).toContain("pause:40 · 批量调用 1");
  await app.scroll("id:task-list", -4000);
  await app.press("label:暂停：01 下载中");
  expect(app.texts()).toContain("pause:1 · 批量调用 1");
}, 60_000); // Allow for both scroll gestures on slower macOS runners.

test("collapses a source and limits removal to selected visible records", async () => {
  const app = await open("./tests/fixtures/task-workspace.tsx", { platform: "macos", locale: "zh-CN", width: 840, height: 600 });
  await app.press("收起");
  expect(app.texts()).not.toContain("01 下载中");
  await app.press("展开");
  await app.type("id:task-search", "04 已完成");
  await app.press("全选可见");
  app.onDialog(() => "取消");
  await app.press("移除所选 (1)…");
  expect(app.texts()).toContain("04 已完成");
  app.onDialog(() => "移除");
  await app.press("移除所选 (1)…");
  await app.waitFor("显示 0 / 39 项任务");
  await app.clear("id:task-search");
  await app.waitFor("01 下载中");
});

test("uses Japanese for stored task status, actions and confirmations", async () => {
  const app = await open("./tests/fixtures/task-workspace.tsx", { platform: "macos", locale: "ja-JP", width: 840, height: 600, colorScheme: "dark" });
  await app.waitFor("role:progressbar[01 下载中 のダウンロード進捗]");
  expect(app.texts().join(" ")).toContain("メディアをダウンロード中 · 50%");
  await app.press("label:一時停止：01 下载中");
  expect(app.texts()).toContain("pause:1 · 批量调用 0");
  app.onDialog(() => "キャンセル");
  await app.press("label:04 已完成 を削除");
  expect(app.dialogs()[0].message).toContain("ダウンロード済みのファイルは残ります。");
  expect(app.texts()).toContain("04 已完成");
});

test("updates only live progress and focuses and selects the search query with Find", async () => {
  const app = await open("./tests/fixtures/task-workspace.tsx", { platform: "macos", locale: "zh-CN", width: 1100, height: 760 });
  await app.type("id:task-search", "下载中");
  await app.press("接收进度");
  expect(app.texts().map((text) => text.replaceAll("\u00a0", " "))).toContain("正在下载媒体 · 75% · 48.0 MB / 64.0 MB");
  expect(app.texts()).toContain("1.0 MB/s · 剩余 00:16");
  await app.keyboard.press("mod+f");
  await app.keyboard.press("backspace");
  expect(app.value("id:task-search")).toBe("");
  await app.waitFor("04 已完成");
});

test("targets the whole group even across pages and freezes its IDs before removal", async () => {
  const app = await open("./tests/fixtures/queue-pages.tsx", { platform: "macos", locale: "zh-CN", width: 840, height: 600 });
  await app.waitFor("已完成 97 / 100");
  await app.press("label:整组操作：示例剧集");
  await app.press("重试组内失败项");
  await app.waitFor("retry/series/");
  await app.type("id:task-search", "分集 101");
  await app.waitFor("role:checkbox[分集 101]");
  await app.press("label:整组操作：示例剧集");
  app.onDialog(() => "取消");
  await app.press("移除整组…");
  await app.waitUntil(() => app.dialogs().length > 0);
  expect(app.dialogs()[0].message).toContain("包含其他页");
  expect(app.texts()).toContain("分集 101");
  app.onDialog(() => "移除");
  await app.press("label:整组操作：示例剧集");
  await app.press("移除整组…");
  await app.waitFor("remove/ids/100");
  await app.clear("id:task-search");
  await app.waitFor("另一部作品");
  await app.waitFor("新加入的分集");
  expect(app.texts()).not.toContain("分集 1");
});

test("moves a queued item to the front and limits selected commands to checked rows", async () => {
  const app = await open("./tests/fixtures/queue-pages.tsx", { platform: "macos", locale: "zh-CN", width: 1100, height: 760, colorScheme: "dark" });
  await app.waitFor("排队第 2 位");
  await app.press("label:移到队首：分集 1");
  await app.waitFor("first/ids/0");
  await app.press("role:checkbox[分集 1]");
  await app.press("role:checkbox[分集 3]");
  await app.press("所选操作 (2)");
  await app.press("优先下载所选");
  await app.waitFor("first/ids/0,2");
  await app.press("所选操作 (2)");
  await app.press("暂停所选");
  await app.waitFor("pause/ids/0,2");
  await app.press("所选操作 (2)");
  await app.press("开始所选");
  await app.waitFor("start/ids/0,2");
});

test("returns to the preceding page when the last page becomes empty", async () => {
  const app = await open("./tests/fixtures/queue-pages.tsx", { platform: "macos", locale: "zh-CN", width: 840, height: 600 });
  await app.waitFor("第 1 / 2 页 · 共 101 项");
  await app.press("下一页");
  await app.waitFor("第 2 / 2 页 · 共 101 项");
  await app.press("全选可见");
  app.onDialog(() => "移除");
  await app.press("移除所选 (1)…");
  await app.waitFor("remove/ids/100");
  await app.waitFor("显示 100 / 100 项任务");
  await app.waitFor("分集 1");
  expect(app.texts()).not.toContain("下一页");
});
