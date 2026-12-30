import { expect, open, test } from "nsh/test";

const desktop = { platform: "macos", locale: "zh-CN", width: 840, height: 600, reducedMotion: true } as const;

test("previews and saves relative names, rejects traversal and restores the default", async () => {
  const settings = async () => {
    const app = await open("./App.tsx", desktop);
    await app.waitFor("暂无下载任务");
    await app.press("设置");
    await app.press("文件命名");
    return app;
  };
  const app = await settings();
  await app.waitFor("Planet Earth/01 Islands.mp4");
  await app.press("按 UP 主和剧集");
  await app.waitFor("Nature/Planet Earth/01 Islands.mp4");
  await app.clear("id:naming-template");
  await app.type("id:naming-template", "../{title}");
  await app.press("保存设置");
  await app.waitFor("命名模板无效，请检查字段和目录层级");
  expect(app.shows("已保存")).toBe(false);
  await app.clear("id:naming-template");
  await app.type("id:naming-template", "{序号} {分集标题} [{画质}][{编码}]");
  await app.waitFor("01 Islands [4K][HEVC].mp4");
  await app.press("保存设置");
  await app.waitFor("已保存");
  app.dispose();
  const restored = await settings();
  await restored.waitFor("01 Islands [4K][HEVC].mp4");
  await restored.press("恢复默认");
  await restored.waitFor("Planet Earth/01 Islands.mp4");
  await restored.press("下载偏好");
  await restored.press("NFO 元数据");
  await restored.press("保存设置");
  await restored.waitFor("已保存");
  await restored.press("下载任务");
  await restored.press("设置");
  await restored.press("下载偏好");
  expect(restored.accessibility("role:checkbox[NFO 元数据]")?.checked).toBe("true");
}, 20000);

test("enqueues NFO alone without waiting for media options", async () => {
  const app = await open("./tests/fixtures/new-download.tsx", { ...desktop, height: 900 });
  await app.press("延迟媒体选项");
  await app.type("id:content-address", "one");
  await app.press("解析内容");
  await app.press("视频");
  await app.press("音频");
  await app.press("NFO 元数据");
  await app.press("加入 3 个下载任务");
  await app.waitFor("已加入 3 个任务");
  expect(app.texts()).toContain("媒体请求 3 · 提交 p1:0:0:N, p2:0:0:N, p3:0:0:N");
});

test("converts video IDs offline, supports copy and clears stale results", async () => {
  const app = await open("./App.tsx", { ...desktop, colorScheme: "dark" });
  await app.waitFor("暂无下载任务");
  await app.press("工具箱");
  await app.press("BV / AV 互转");
  await app.type("id:video-id", "av170001");
  await app.waitFor("BV17x411w7KC");
  await app.press("复制结果");
  expect(app.clipboard()).toBe("BV17x411w7KC");
  await app.clear("id:video-id");
  await app.type("id:video-id", "BV17x411w7KC");
  await app.waitFor("av170001");
  await app.type("id:video-id", "!");
  expect(app.shows("复制结果")).toBe(false);
  await app.waitFor("请输入有效的 BV 号或正整数 AV 号。");
});

test("requires both sources to merge and keeps media options across navigation", async () => {
  const app = await open("./App.tsx", { ...desktop, locale: "en" });
  await app.waitFor("Toolbox");
  await app.press("Toolbox");
  await app.waitFor("id:tool-action");
  expect(app.enabled("id:tool-run")).toBe(false);
  await app.press("id:tool-action");
  await app.press("Merge video and audio");
  await app.type("id:tool-source", "/video.mp4");
  await app.type("id:tool-folder", "/output");
  expect(app.enabled("id:tool-run")).toBe(false);
  await app.type("id:tool-audio", "/audio.m4a");
  expect(app.enabled("id:tool-run")).toBe(true);
  await app.press("id:tool-format");
  await app.press("MKV");
  await app.press("Settings");
  await app.waitFor("File naming");
  await app.press("Toolbox");
  await app.waitFor("MKV");
  expect(app.enabled("id:tool-run")).toBe(true);
});

for (const platform of ["windows", "linux"] as const) {
  test(`rejects remote inputs, clears errors and supports keyboard dismissal on ${platform}`, async () => {
    const app = await open("./App.tsx", { ...desktop, platform, locale: "ja" });
    await app.waitFor("ダウンロードはまだありません");
    await app.press("ツール");
    await app.press("id:tool-action");
    await app.keyboard.press("down");
    await app.keyboard.press("escape");
    expect(app.shows("id:tool-folder")).toBe(false);
    await app.type("id:tool-source", "https://example.invalid/test.mp4");
    await app.press("id:tool-run");
    await app.waitFor("ローカルのメディアファイルを選択してください。");
    await app.clear("id:tool-source");
    expect(app.shows("ローカルのメディアファイルを選択してください。")).toBe(false);
    expect(app.enabled("id:tool-run")).toBe(false);
  });
}
