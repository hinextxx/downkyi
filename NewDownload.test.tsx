import { expect, open, test } from "nsh/test";

test("selects episodes and quality in one form and submits without a prepare step", async () => {
  const app = await open("./tests/fixtures/new-download.tsx", { platform: "macos", locale: "zh-CN", width: 1100, height: 900 });
  await app.type("id:content-address", "one"); await app.press("解析内容");
  await app.waitUntil(() => app.enabled("加入 3 个下载任务"));
  expect(app.shows("准备下载")).toBe(false);
  await app.press("2. 第 2 集");
  await app.press("id:series-quality"); await app.press("720P 高清");
  await app.press("id:series-format"); await app.press("AV1");
  await app.press("id:episode-quality-p1"); await app.press("1080P 高清");
  await app.press("封面");
  await app.press("加入 2 个下载任务");
  await app.waitFor("已加入 2 个任务");
  expect(app.texts()).toContain("媒体请求 3 · 提交 p1:80:7:VAC, p3:64:13:VAC");
  expect(app.enabled("加入 0 个下载任务")).toBe(false);
});

test("keeps selection interactive while loading and rejects results from an older address", async () => {
  const app = await open("./tests/fixtures/new-download.tsx", { platform: "macos", locale: "zh-CN", width: 1100, height: 900 });
  await app.press("延迟媒体选项");
  await app.type("id:content-address", "one"); await app.press("解析内容");
  expect(app.enabled("加入 3 个下载任务")).toBe(false);
  await app.press("2. 第 2 集");
  expect(app.texts()).toContain("已选 2 项");
  await app.clear("id:content-address"); await app.type("id:content-address", "new"); await app.press("解析内容");
  await app.press("返回媒体选项");
  await app.waitUntil(() => app.enabled("加入 3 个下载任务"));
  expect(app.texts()).toContain("新内容");
  expect(app.texts()).toContain("媒体请求 6 · 提交 无");
  expect(app.texts()).not.toContain("1080P 高清");
  await app.press("加入 3 个下载任务");
  await app.waitFor("已加入 3 个任务");
  expect(app.texts()).toContain("媒体请求 6 · 提交 new1:64:13:VA, new2:64:13:VA, new3:64:13:VA");
});

test("allows attachment-only downloads without waiting for media availability", async () => {
  const app = await open("./tests/fixtures/new-download.tsx", { platform: "macos", locale: "zh-CN", width: 1100, height: 900, colorScheme: "dark", reducedMotion: true });
  await app.press("延迟媒体选项");
  await app.type("id:content-address", "one"); await app.press("解析内容");
  await app.press("视频"); await app.press("音频");
  expect(app.texts()).toContain("至少选择一种下载内容");
  expect(app.enabled("加入 3 个下载任务")).toBe(false);
  await app.press("封面"); await app.press("加入 3 个下载任务");
  await app.waitFor("已加入 3 个任务");
  expect(app.texts()).toContain("媒体请求 3 · 提交 p1:0:0:C, p2:0:0:C, p3:0:0:C");
});

test("recovers a failed episode inline and keeps its existing selections", async () => {
  const app = await open("./tests/fixtures/new-download.tsx", { platform: "macos", locale: "zh-CN", width: 1100, height: 900 });
  await app.press("分集2加载失败");
  await app.type("id:content-address", "one"); await app.press("解析内容");
  await app.waitFor("模拟媒体接口失败");
  expect(app.enabled("加入 3 个下载任务")).toBe(false);
  await app.press("label:重试媒体选项：2. 第 2 集");
  await app.waitUntil(() => app.enabled("加入 3 个下载任务"));
  expect(app.texts()).toContain("媒体请求 4 · 提交 无");
  await app.press("加入 3 个下载任务"); await app.waitFor("已加入 3 个任务");
});

test("prevents duplicate submissions and retains only failed episodes for another attempt", async () => {
  const app = await open("./tests/fixtures/new-download.tsx", { platform: "macos", locale: "zh-CN", width: 1100, height: 900 });
  await app.press("分集2提交失败"); await app.press("延迟加入任务");
  await app.type("id:content-address", "one"); await app.press("解析内容");
  await app.waitUntil(() => app.enabled("加入 3 个下载任务"));
  await app.press("加入 3 个下载任务");
  expect(app.enabled("正在加入…")).toBe(false);
  expect(app.enabled("id:content-address")).toBe(true);
  await app.press("完成加入任务");
  await app.waitFor("已加入 2 个任务");
  expect(app.texts()).toContain("已选 1 项");
  await app.press("加入 1 个下载任务"); await app.waitFor("已加入 1 个任务");
  expect(app.texts()).toContain("媒体请求 3 · 提交 p1:80:7:VA, p3:80:7:VA, p2:80:7:VA");
});

test("a new address can be submitted while an earlier batch is pending", async () => {
  const app = await open("./tests/fixtures/new-download.tsx", { platform: "macos", locale: "zh-CN", width: 1100, height: 760 });
  await app.press("延迟加入任务");
  await app.type("id:content-address", "one"); await app.press("解析内容");
  await app.waitUntil(() => app.enabled("加入 3 个下载任务"));
  await app.press("加入 3 个下载任务");
  await app.clear("id:content-address"); await app.type("id:content-address", "new"); await app.press("解析内容");
  await app.waitUntil(() => app.enabled("加入 3 个下载任务"));
  await app.press("加入 3 个下载任务"); await app.press("完成加入任务");
  await app.waitFor("已加入 3 个任务");
  expect(app.texts()).toContain("新内容");
  expect(app.texts().join(" ")).toContain("p3:80:7:VA, new1:64:13:VA");
});

test("an explicit episode initially selects only the linked page", async () => {
  const app = await open("./tests/fixtures/new-download.tsx", { platform: "macos", locale: "zh-CN", width: 1100, height: 760 });
  await app.type("id:content-address", "part"); await app.press("解析内容");
  await app.waitUntil(() => app.enabled("加入 1 个下载任务"));
  await app.press("加入 1 个下载任务"); await app.waitFor("已加入 1 个任务");
  expect(app.texts().join(" ")).toContain("提交 p2:80:7:VA");
});

test("groups changed quality decisions without resubmitting the successful item", async () => {
  const app = await open("./tests/fixtures/new-download.tsx", { platform: "macos", locale: "zh-CN", width: 1100, height: 760 });
  await app.press("模拟画质过期");
  await app.type("id:content-address", "one"); await app.press("解析内容");
  await app.waitUntil(() => app.enabled("加入 3 个下载任务"));
  await app.press("加入 3 个下载任务");
  await app.waitFor("全部使用最高画质 (2)");
  await app.press("全部使用最高画质 (2)");
  await app.waitFor("已加入 2 个任务");
  expect(app.texts().join(" ")).toContain("提交 p3:80:7:VA, p1:80:7:VA, p2:80:7:VA");
  expect(app.enabled("加入 0 个下载任务")).toBe(false);
});

test("refreshing preserves selections by cid even when page handles change", async () => {
  const app = await open("./tests/fixtures/new-download.tsx", { platform: "macos", locale: "zh-CN", width: 1100, height: 900 });
  await app.type("id:content-address", "refresh"); await app.press("解析内容");
  await app.waitUntil(() => app.enabled("加入 3 个下载任务"));
  await app.press("2. 第 2 集");
  await app.press("id:series-quality"); await app.press("720P 高清");
  await app.press("id:series-format"); await app.press("AV1");
  await app.press("解析内容");
  await app.waitUntil(() => app.enabled("加入 2 个下载任务") && app.shows("id:episode-quality-r2-1"));
  await app.press("加入 2 个下载任务");
  await app.waitFor("已加入 2 个任务");
  expect(app.texts()).toContain("媒体请求 5 · 提交 r2-1:64:13:VA, r2-3:64:13:VA");
});

test("interactive stories always include the video and explain offline playback", async () => {
  const app = await open("./tests/fixtures/new-download.tsx", { platform: "macos", locale: "zh-CN", width: 900, height: 740, colorScheme: "dark" });
  await app.type("id:content-address", "story"); await app.press("解析内容");
  await app.waitUntil(() => app.enabled("加入 1 个下载任务"));
  expect(app.texts().join(" ")).toContain("index.html");
  expect(app.enabled("视频")).toBe(false);
  await app.press("加入 1 个下载任务");
  await app.waitFor("已加入 1 个任务");
  expect(app.texts().join(" ")).toContain("提交 p1:80:7:VA");
});

test("handles a quality change in English without translating the source title", async () => {
  const app = await open("./tests/fixtures/new-download.tsx", { platform: "macos", locale: "en-US", width: 1100, height: 900 });
  await app.press("模拟画质过期");
  await app.type("id:content-address", "one");
  await app.press("Get details");
  await app.waitUntil(() => app.enabled("Add to downloads (3)"));
  expect(app.texts()).toContain("All episodes");
  expect(app.texts()).toContain("1. 第 1 集");
  await app.press("Add to downloads (3)");
  await app.waitFor("Use best quality for all (2)");
  expect(app.texts().join(" ")).toContain("The selected quality or codec is no longer available.");
  await app.press("Use best quality for all (2)");
  await app.waitFor("Added to downloads: 2");
});

test("uses saved preferences and captures batch overrides in the submitted plan", async () => {
  const app = await open("./tests/fixtures/new-download.tsx", { platform: "macos", locale: "zh-CN", width: 1100, height: 900 });
  await app.press("应用下载偏好");
  await app.type("id:content-address", "part");
  await app.press("解析内容");
  await app.waitUntil(() => app.enabled("加入 1 个下载任务"));
  expect(app.texts()).toContain("日本語");
  expect(app.texts()).toContain("ASS");
  await app.press("id:audio-preference"); await app.press("普通 AAC");
  await app.press("id:subtitle-type"); await app.press("优先普通字幕");
  await app.press("加入 1 个下载任务");
  await app.waitFor("已加入 1 个任务");
  expect(app.texts().join(" ")).toContain("p2:64:13:VA, aac/ja/standard/ass");
});

test("respects an explicit 4K preference when HDR and Dolby Vision are also offered", async () => {
  const app = await open("./tests/fixtures/new-download.tsx", { platform: "macos", locale: "zh-CN", width: 1100, height: 900 });
  await app.press("应用下载偏好");
  await app.type("id:content-address", "4k");
  await app.press("解析内容");
  await app.waitUntil(() => app.enabled("加入 3 个下载任务"));
  await app.press("加入 3 个下载任务");
  await app.waitFor("已加入 3 个任务");
  expect(app.texts().join(" ")).toContain("p1:120:13:VA");
});
