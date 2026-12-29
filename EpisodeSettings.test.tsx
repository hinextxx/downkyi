import { expect, open, test } from "nsh/test";

test("applies common whole-series choices and preserves an individual override", async () => {
  const app = await open("./tests/fixtures/episode-settings.tsx", { platform: "macos", locale: "zh-CN", width: 1100, height: 760 });
  expect(app.texts()).toContain("整剧全集");
  await app.press("id:series-quality");
  // Only 720P is shared by every episode; 1080P stays a per-episode option.
  expect(app.count("720P 高清")).toBe(1);
  await app.press("720P 高清");
  await app.press("id:series-format");
  await app.press("AV1");
  expect(app.texts()).toContain("64:13 / 64:13 / 64:13 · 最后一集 64:13");
  await app.press("id:episode-quality-1");
  await app.press("1080P 高清");
  expect(app.texts()).toContain("80:7 / 64:13 / 64:13 · 最后一集 64:13");
  await app.press("id:episode-format-1");
  await app.press("HEVC");
  expect(app.texts()).toContain("80:12 / 64:13 / 64:13 · 最后一集 64:13");
  expect(app.texts()).toContain("分别设置");
});

test("handles incompatible availability, busy state, partial selection and audio-only", async () => {
  const app = await open("./tests/fixtures/episode-settings.tsx", { platform: "macos", locale: "zh-CN", width: 840, height: 600, colorScheme: "dark", reducedMotion: true });
  await app.press("仅选部分分集");
  expect(app.texts()).toContain("已选分集");
  await app.press("切换忙碌状态");
  expect(app.enabled("id:series-quality")).toBe(false);
  expect(app.enabled("id:episode-quality-1")).toBe(false);
  await app.press("切换忙碌状态");
  await app.press("无共同格式样本");
  expect(app.enabled("id:series-quality")).toBe(false);
  expect(app.enabled("id:series-format")).toBe(false);
  expect(app.texts()).toContain("各分集没有共同支持的画质与格式，请逐集设置");
  expect(app.enabled("id:episode-quality-1")).toBe(true);
  await app.press("纯音频样本");
  expect(app.shows("id:series-quality")).toBe(false);
  expect(app.shows("id:episode-format-1")).toBe(false);
});

test("supports keyboard selection and retains choices when list cells are reused", async () => {
  const app = await open("./tests/fixtures/episode-settings.tsx", { platform: "macos", locale: "zh-CN", width: 1100, height: 760 });
  await app.keyboard.press("tab");
  await app.keyboard.press("space");
  await app.keyboard.press("down");
  await app.keyboard.press("enter");
  await app.keyboard.press("tab");
  await app.keyboard.press("space");
  await app.keyboard.press("down");
  await app.keyboard.press("space");
  expect(app.texts()).toContain("64:13 / 64:13 / 64:13 · 最后一集 64:13");
  await app.keyboard.press("enter");
  await app.waitFor("role:listbox");
  await app.keyboard.press("up");
  await app.keyboard.press("escape");
  expect(app.shows("role:listbox")).toBe(false);
  expect(app.texts()).toContain("64:13 / 64:13 / 64:13 · 最后一集 64:13");
  await app.scroll("id:episode-plans", 10000);
  await app.press("id:episode-quality-120");
  await app.press("1080P 高清");
  expect(app.texts()).toContain("64:13 / 64:13 / 64:13 · 最后一集 80:7");
  await app.scroll("id:episode-plans", -10000);
  expect(app.shows("id:episode-quality-1")).toBe(true);
  expect(app.texts()).toContain("64:13 / 64:13 / 64:13 · 最后一集 80:7");
}, 120_000); // Headless scrolling through 120 episodes in both directions can exceed 30s on CI.

for (const [platform, theme] of [["macos", "apple"], ["windows", "winui"], ["linux", "nsh-gallery"]] as const) {
  test(`uses the ${theme} theme on ${platform} and preserves choices in dark mode`, async () => {
    const app = await open("./tests/fixtures/episode-settings.tsx", { platform, locale: "zh-CN", width: 840, height: 600, colorScheme: "light" });
    expect(app.shows(`id:theme-${theme}`)).toBe(true);
    const color = () => app.spanStyle("text:确认下载设置").color;
    const light = color();
    await app.press("id:series-quality");
    await app.press("720P 高清");
    await app.setColorScheme("dark");
    await app.waitUntil(() => color() !== light);
    expect(app.shows(`id:theme-${theme}`)).toBe(true);
    expect(app.texts()).toContain("64:7 / 64:7 / 64:7 · 最后一集 64:7");
    await app.press("id:series-format");
    await app.press("AV1");
    expect(app.texts()).toContain("64:13 / 64:13 / 64:13 · 最后一集 64:13");
  });
}
