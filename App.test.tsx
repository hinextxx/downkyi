import { expect, open, test } from "nsh/test";

test("opens the persisted task workspace and handles invalid content", async () => {
  const app = await open("./App.tsx", { platform: "macos", locale: "zh-CN", width: 1100, height: 760 });
  await app.waitFor("暂无下载任务");
  await app.press("新建下载");
  await app.type("id:content-address", "not-a-bilibili-link");
  await app.press("解析内容");
  await app.waitFor("支持 BV / av 号、视频、番剧和课程链接");
  expect(app.texts()).toContain("新建下载");
  await app.press("设置");
  await app.waitFor("下载设置");
  expect(app.texts()).toContain("默认保存目录");
  expect(app.texts()).toContain("按视频标题创建文件夹，同一内容的分集存入同一文件夹");
  expect(app.shows("label:自定义 FFmpeg（可选）")).toBe(false);
  await app.press("保存设置");
  await app.waitFor("已保存");
});

test("remembers a fixed appearance and resumes following system changes", async () => {
  const entry = "./App.tsx";
  const app = await open(entry, { platform: "macos", locale: "zh-CN", colorScheme: "light" });
  await app.waitFor("暂无下载任务");
  await app.press("设置");
  const foreground = () => app.spanStyle("id:sidebar >> text:DownKyi").color;
  const light = foreground();
  await app.press("role:radio[深色]");
  await app.waitUntil(() => foreground() !== light);
  const dark = foreground();
  await app.setColorScheme("dark");
  await app.press("role:radio[浅色]");
  await app.waitUntil(() => foreground() === light);
  await app.press("role:radio[跟随系统]");
  await app.waitUntil(() => foreground() === dark);
  await app.setColorScheme("light");
  await app.waitUntil(() => foreground() === light);
  await app.press("role:radio[深色]");
  await app.press("下载任务");
  await app.waitFor("暂无下载任务");
  expect(foreground()).toBe(dark);
  app.dispose();

  const reopened = await open(entry, { platform: "macos", locale: "zh-CN", colorScheme: "light" });
  await reopened.waitFor("暂无下载任务");
  expect(reopened.spanStyle("id:sidebar >> text:DownKyi").color).toBe(dark);
  await reopened.press("设置");
  await reopened.press("role:radio[跟随系统]");
  await reopened.waitUntil(() => reopened.spanStyle("id:sidebar >> text:DownKyi").color === light);
}, 20000);

test("navigates the sidebar as one keyboard group with arrows, Home and End", async () => {
  const app = await open("./App.tsx", { platform: "macos", locale: "zh-CN", width: 840, height: 600, colorScheme: "dark", reducedMotion: true });
  await app.waitFor("暂无下载任务");
  expect(app.count("role:tablist")).toBe(1);
  await app.keyboard.press("tab");
  await app.keyboard.press("down");
  await app.waitFor("id:content-address");
  await app.keyboard.press("tab");
  // Tab leaves the entire sidebar; Shift-Tab returns to its selected item.
  await app.keyboard.press("shift+tab");
  await app.keyboard.press("end");
  await app.waitFor("下载设置");
  await app.keyboard.press("up");
  await app.waitFor("尚未登录");
  await app.keyboard.press("down");
  await app.waitFor("下载设置");
  await app.keyboard.press("down");
  await app.waitFor("暂无下载任务");
  await app.keyboard.press("end");
  await app.waitFor("下载设置");
  await app.keyboard.press("home");
  await app.waitFor("暂无下载任务");
});

test("shows a manual update entry and explains why the development host cannot update", async () => {
  const app = await open("./App.tsx", { platform: "macos", locale: "zh-CN", width: 1100, height: 760 });
  await app.waitFor("暂无下载任务");
  await app.press("设置");
  await app.waitFor("关于 DownKyi");
  app.onDialog(() => "知道了");
  await app.press("role:button[检查更新]");
  await app.waitUntil(() => app.dialogs().length > 0);
  expect(app.dialogs()[0].message).toContain("打包后的 DownKyi");
});

test("validates concurrency and persists download and startup update settings", async () => {
  const openSettings = async () => {
    const app = await open("./App.tsx", { platform: "macos", locale: "zh-CN", width: 840, height: 600 });
    await app.waitFor("暂无下载任务");
    await app.press("设置");
    await app.waitFor("下载设置");
    return app;
  };
  const cover = "role:checkbox[下载封面时也将 JPEG 嵌入 MP4 视频]";
  const quality = "role:checkbox[所选画质或编码不可用时自动使用最高可用画质]";
  const updates = "role:checkbox[启动时自动检查更新]";
  const notifications = "role:checkbox[下载完成后发送系统通知]";
  const count = "label:同时下载任务数（1–16，重启后生效）";
  const app = await openSettings();
  expect(app.accessibility(cover)?.checked).toBe("true");
  expect(app.accessibility(quality)?.checked).toBe("false");
  expect(app.accessibility(updates)?.checked).toBe("true");
  expect(app.accessibility(notifications)?.checked).toBe("false");
  await app.press(updates);
  expect(app.accessibility(updates)?.checked).toBe("false");
  await app.press(cover);
  await app.press(quality);
  await app.clear(count);
  await app.type(count, "1.5");
  await app.press("保存设置");
  await app.waitFor("同时下载任务数必须是 1 至 16 的整数");
  await app.clear(count);
  await app.type(count, "3");
  await app.press("保存设置");
  await app.waitFor("已保存");
  app.dispose();
  const reopened = await openSettings();
  expect(reopened.accessibility(cover)?.checked).toBe("false");
  expect(reopened.accessibility(quality)?.checked).toBe("true");
  expect(reopened.accessibility(updates)?.checked).toBe("false");
  await reopened.press(updates);
  await reopened.press(cover);
  await reopened.press(quality);
  await reopened.press("保存设置");
  await reopened.waitFor("已保存");
}, 20000);

test("switches languages without losing edits, persists the preference, and returns to system", async () => {
  const app = await open("./App.tsx", { platform: "macos", locale: "en-US", width: 840, height: 600 });
  await app.waitFor("No downloads yet");
  await app.press("New download");
  await app.type("id:content-address", "not-a-bilibili-link");
  await app.press("Get details");
  await app.waitFor("Enter a BV or av ID, or a video, series or course link.");
  await app.press("Settings");
  const field = "label:Concurrent downloads (1–16, restart to apply)";
  await app.clear(field);
  await app.type(field, "7");
  await app.press("id:language");
  await app.press("日本語");
  await app.waitFor("ダウンロード設定");
  expect(app.value("label:同時ダウンロード数（1〜16、再起動後に反映）")).toBe("7");
  await app.press("新規ダウンロード");
  expect(app.value("id:content-address")).toBe("not-a-bilibili-link");
  await app.waitFor("BV・av 番号、動画、アニメ・ドラマ、または講座のリンクを入力してください。");
  await app.press("Bilibili アカウント");
  await app.waitFor("未ログイン");
  app.dispose();

  const reopened = await open("./App.tsx", { platform: "macos", locale: "zh-CN", colorScheme: "dark" });
  await reopened.waitFor("ダウンロードはまだありません");
  await reopened.press("設定");
  await reopened.press("id:language");
  await reopened.press("English");
  await reopened.waitFor("Download settings");
  expect(reopened.value(field)).toBe("3");
  await reopened.press("id:language");
  // The appearance radio is also named System. Choose the first language using the menu.
  await reopened.keyboard.press("home");
  await reopened.keyboard.press("enter");
  await reopened.waitFor("下载设置");
  await reopened.setLocaleSettings({ languages: ["ja-JP", "zh-CN"] });
  await reopened.waitFor("ダウンロード設定");
}, 30000);

test("stores valid transfer and output preferences, including keyboard selection", async () => {
  const settings = async () => {
    const app = await open("./App.tsx", { platform: "macos", locale: "zh-CN", width: 840, height: 600, reducedMotion: true });
    await app.waitFor("暂无下载任务");
    await app.press("设置");
    await app.waitFor("下载设置");
    return app;
  };
  const app = await settings();
  await app.press("下载偏好");
  await app.press("id:preferred-codec");
  await app.press("HEVC");
  await app.press("字幕");
  await app.press("id:subtitle-language"); await app.press("日本語");
  await app.press("传输");
  await app.press("id:connections");
  await app.keyboard.press("home"); await app.keyboard.press("enter");
  await app.clear("id:task-limit"); await app.type("id:task-limit", "-2");
  await app.press("保存设置");
  await app.waitFor("限速必须是 0 至 1048576 的整数");
  await app.clear("id:task-limit"); await app.type("id:task-limit", "512");
  await app.press("保存设置"); await app.waitFor("已保存");
  app.dispose();
  const restored = await settings();
  await restored.press("传输");
  expect(restored.value("id:task-limit")).toBe("512");
  expect(restored.texts()).toContain("1");
  await restored.press("下载偏好");
  expect(restored.texts()).toContain("HEVC");
  expect(restored.texts()).toContain("日本語");
  expect(restored.accessibility("role:checkbox[字幕]")?.checked).toBe("true");
}, 30000);
