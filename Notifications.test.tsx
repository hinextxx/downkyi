import { expect, open, test } from "nsh/test";

test("only new completions after opt-in are grouped and notification presses open Downloads", async () => {
  const app = await open("./tests/fixtures/notifications.tsx", { platform: "macos", locale: "zh-CN", clock: {} });
  await app.press("Finish");
  await app.wait(1600);
  expect(app.texts()).toContain("requests=0");
  await app.press("Enable");
  await app.wait(1600);
  expect(app.texts()).toContain("none");
  await app.press("Finish");
  await app.wait(400);
  await app.press("Finish");
  expect(app.texts()).toContain("none");
  await app.wait(1600);
  expect(app.texts()).toContain("DownKyi/2 个下载任务已完成/true");
  await app.press("Open");
  expect(app.texts()).toContain("downloads");
  await app.press("Finish");
  await app.press("Disable");
  await app.wait(1600);
  expect(app.texts()).toContain("DownKyi/2 个下载任务已完成/true");
});

test("revoked permission suppresses alerts without repeated prompts", async () => {
  const app = await open("./tests/fixtures/notifications.tsx", { platform: "windows", locale: "en-US", clock: {} });
  await app.press("Enable");
  await app.press("Revoke");
  await app.press("Finish");
  await app.wait(1600);
  expect(app.texts()).toContain("denied");
  expect(app.texts()).toContain("requests=1");
  expect(app.texts()).toContain("none");
});
