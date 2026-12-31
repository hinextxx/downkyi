import { expect, open, test } from "nsh/test";

test("validates custom proxies and stores only the selected route", async () => {
  async function transfers() {
    const app = await open("./App.tsx", { platform: "macos", locale: "zh-CN", width: 840, height: 600, reducedMotion: true });
    await app.waitFor("暂无下载任务");
    await app.press("设置");
    await app.press("传输");
    return app;
  }
  const app = await transfers();
  await app.press("id:proxy-mode");
  await app.press("自定义代理");
  for (const bad of ["localhost:1080", "http://localhost", "socks5://example.org:0", "http://u:p@localhost:80", "https://localhost:8888/path"]) {
    await app.clear("id:proxy-address");
    await app.type("id:proxy-address", bad);
    expect(app.enabled("id:proxy-test")).toBe(false);
    expect(app.enabled("保存设置")).toBe(false);
  }
  for (const good of ["http://localhost:80", "https://[::1]:443", "socks5://127.0.0.1:1080"]) {
    await app.clear("id:proxy-address");
    await app.type("id:proxy-address", good);
    expect(app.enabled("id:proxy-test")).toBe(true);
  }
  const address = "socks5h://127.0.0.1:1080";
  await app.clear("id:proxy-address");
  await app.type("id:proxy-address", address);
  expect(app.enabled("id:proxy-test")).toBe(true);
  await app.press("保存设置");
  await app.waitFor("已保存");
  app.dispose();
  const restored = await transfers();
  expect(restored.value("id:proxy-address")).toBe(address);
  await restored.press("id:proxy-mode");
  await restored.press("直连");
  await restored.press("保存设置");
  await restored.waitFor("已保存");
  restored.dispose();
  const direct = await transfers();
  expect(direct.texts()).toContain("直连");
  await direct.press("id:proxy-mode");
  await direct.press("自定义代理");
  expect(direct.value("id:proxy-address")).toBe("");
}, 30000);

test("pastes on request and resolves using the existing validation", async () => {
  const app = await open("./App.tsx", { platform: "macos", locale: "zh-CN", clipboard: "  invalid-input  " });
  await app.waitFor("暂无下载任务");
  await app.press("新建下载");
  expect(app.value("id:content-address")).toBe("");
  await app.press("粘贴并解析");
  await app.waitFor("支持 BV / av 号、视频、番剧和课程链接");
  expect(app.value("id:content-address")).toBe("invalid-input");
});

test("keeps an edited address when the clipboard has no text", async () => {
  const app = await open("./App.tsx", { platform: "macos", locale: "zh-CN", clipboard: "" });
  await app.waitFor("暂无下载任务");
  await app.press("新建下载");
  await app.type("id:content-address", "my draft");
  await app.press("粘贴并解析");
  await app.waitFor("剪贴板中没有文本，请先复制链接或视频编号。");
  expect(app.value("id:content-address")).toBe("my draft");
});

test("follows Traditional Chinese regions, respects an explicit choice and restores it", async () => {
  const app = await open("./App.tsx", { platform: "macos", locale: "zh-TW", width: 840, height: 600 });
  await app.waitFor("暫無下載任務");
  await app.setLocaleSettings({ languages: ["ja-JP", "zh-Hant-TW"] });
  await app.waitFor("ダウンロードはまだありません");
  await app.setLocaleSettings({ languages: ["zh-HK", "en-US"] });
  await app.waitFor("暫無下載任務");
  await app.press("設定");
  await app.press("id:language");
  await app.press("繁體中文");
  await app.setLocaleSettings({ languages: ["en-US"] });
  await app.waitFor("下載設定");
  await app.press("傳輸");
  await app.waitFor("網路代理伺服器");
  app.dispose();
  const restored = await open("./App.tsx", { platform: "macos", locale: "zh-CN" });
  await restored.waitFor("暫無下載任務");
  await restored.press("設定");
  await restored.press("id:language");
  await restored.keyboard.press("home");
  await restored.keyboard.press("enter");
  await restored.waitFor("下载设置");
}, 30000);
