import { expect, open, test, type App } from "nsh/test";

const entry = "./tests/fixtures/update-dialog.tsx";

function centered(app: App, width: number, height: number) {
  // The dialog host spans the viewport. Measure the card's actual content edges.
  const top = app.layout("id:update-header")!, bottom = app.layout("id:update-footer")!;
  expect(top.clipped || bottom.clipped).toBe(false);
  expect(Math.abs(top.x + top.width / 2 - width / 2) <= 1).toBe(true);
  expect(Math.abs((top.y + bottom.y + bottom.height) / 2 - height / 2) <= 1).toBe(true);
}

test("centers the update over the whole window, numbers paragraphs and restores focus on Escape", async () => {
  const app = await open(entry, { platform: "macos", locale: "zh-CN", width: 1100, height: 760 });
  await app.keyboard.press("tab");
  await app.keyboard.press("enter");
  await app.waitFor("role:button[下载更新]");
  centered(app, 1100, 760);
  expect(app.texts()).toContain("1.");
  expect(app.texts()).toContain("2.");
  await app.setViewport(840, 600);
  centered(app, 840, 600);
  await app.keyboard.press("escape");
  await app.waitUntil(() => !app.shows("id:update-dialog"));
  await app.keyboard.press("enter");
  await app.waitFor("role:button[稍后提醒]");
  await app.press("稍后提醒");
  await app.waitUntil(() => !app.shows("id:update-dialog"));
});

test("keeps the actions visible for long numbered notes and handles missing notes", async () => {
  const app = await open(entry, { platform: "windows", locale: "en", width: 840, height: 600,
    colorScheme: "dark", reducedMotion: true });
  await app.press("Long");
  await app.waitFor("role:button[Remind me later]");
  centered(app, 840, 600);
  expect(app.texts()).toContain("Update item 1");
  await app.scroll("id:update-dialog", 1000);
  expect(app.layout("text:Update item 20")?.clipped).toBe(false);
  centered(app, 840, 600);
  await app.press("Skip this version");
  await app.waitUntil(() => !app.shows("id:update-dialog"));
  await app.press("External");
  await app.waitFor("role:button[Open download page]");
  centered(app, 840, 600);
  expect(app.shows("role:checkbox")).toBe(false);
});

test("passes update decisions back to NSH and offers installation after download", async () => {
  const actions: string[] = [];
  const app = await open("./App.tsx", { platform: "linux", locale: "ja", width: 840, height: 600,
    modules: {
      "nsh/updater": {
        shellInfo: { version: "0.6.1" },
        promptForUpdate: async () => { actions.push("check"); },
        downloadUpdate: async () => { actions.push("download"); },
        installOnQuit: async () => { actions.push("install"); },
      },
      "downkyi/native": {
        "UpdatePromptUi.pending": async () => ({ version: "0.7.0", notes: "1. 更新内容", canInstall: true, automatic: false }),
        "UpdatePromptUi.setAutomatic": async (value: boolean) => { actions.push("auto " + value); },
        "UpdatePromptUi.dismiss": async (skip: boolean) => { actions.push("skip " + skip); },
      },
    } });
  await app.waitFor("role:button[更新をダウンロード]");
  centered(app, 840, 600);
  await app.press("role:checkbox[今後の更新を自動でダウンロードし、終了時にインストールする]");
  await app.press("更新をダウンロード");
  await app.waitFor("role:button[インストールして再起動]");
  await app.press("終了時にインストール");
  await app.waitUntil(() => !app.shows("id:update-dialog"));
  expect(actions).toEqual(["check", "auto true", "download", "install", "skip false"]);
});

test("keeps download errors visible and allows another check after dismissing", async () => {
  const app = await open(entry, { platform: "macos", locale: "en", width: 840, height: 600,
    modules: { "nsh/updater": { downloadUpdate: async () => { throw new Error("Network unavailable"); } } } });
  await app.press("Long");
  await app.press("Download update");
  await app.waitFor("role:button[Close]");
  centered(app, 840, 600);
  expect(app.texts().some((text) => text.includes("Network unavailable"))).toBe(true);
  await app.press("Close");
  await app.press("Preview");
  await app.waitFor("role:button[Download update]");
});
