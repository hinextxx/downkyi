import { expect, open, test } from "nsh/test";

const fixture = "./tests/fixtures/library.tsx";

test("offers sign-in for each personal feed and validates pasted public links", async () => {
  const app = await open("./App.tsx", { platform: "macos", locale: "zh-CN", width: 840, height: 600 });
  await app.waitFor("暂无下载任务");
  for (const name of ["收藏夹", "稍后再看", "历史记录", "追番追剧"]) {
    await app.press("role:tab[" + name + "]");
    await app.waitFor("登录 Bilibili 后可查看" + name + "。");
  }
  await app.press("前往登录");
  await app.waitFor("尚未登录");
  await app.press("新建下载");
  await app.type("id:content-address", "https://space.bilibili.com/42/favlist?fid=1&fid=2");
  await app.press("解析内容");
  await app.waitFor("无效的空间或收藏夹编号");
});

test("keeps filtered selections and limits select-all to matching videos", async () => {
  const app = await open(fixture, { platform: "macos", locale: "zh-CN", width: 840, height: 600 });
  await app.press("稍后再看");
  await app.waitFor("初春的海岸线");
  await app.press("全选本页");
  await app.type("id:library-filter", "山间");
  await app.waitFor("选择分集和画质（2）");
  await app.press("全选可见");
  await app.waitFor("选择分集和画质（1）");
  expect(app.accessibility("role:checkbox[山间的小路]")?.checked).toBe("false");
  await app.press("清空已选");
  await app.press("全选可见");
  await app.press("选择分集和画质（1）");
  await app.waitFor("2. 第 2 部");
  expect(app.accessibility("role:checkbox[1. 第 1 部]")?.checked).toBe("false");
  await app.press("返回列表");
  await app.waitFor("山间的小路");
  await app.press("清除筛选");
  await app.press("全选本页");
  await app.press("选择分集和画质（2）");
  await app.waitFor("全部已选内容");
  await app.waitUntil(() => app.enabled("加入 2 个下载任务"));
  await app.press("加入 2 个下载任务");
  await app.waitFor("已加入 2 个任务");
});

test("accumulates selections across pages, preserves them on return and clears them on logout", async () => {
  const app = await open(fixture, { platform: "macos", locale: "zh-CN", width: 840, height: 600, colorScheme: "dark", reducedMotion: true });
  await app.waitFor("初春的海岸线");
  await app.press("初春的海岸线");
  await app.press("下一页");
  await app.waitFor("新的一页");
  expect(app.enabled("下一页")).toBe(false);
  expect(app.enabled("选择分集和画质（1）")).toBe(true);
  await app.press("新的一页");
  await app.press("选择分集和画质（2）");
  await app.waitFor("1. 初春的海岸线 · 正片");
  await app.waitFor("2. 新的一页 · 正片");
  await app.press("返回列表");
  await app.press("上一页");
  await app.waitFor("第 1 页");
  await app.waitFor("初春的海岸线");
  expect(app.accessibility("role:checkbox[初春的海岸线]")?.checked).toBe("true");
  await app.press("初春的海岸线");
  expect(app.enabled("选择分集和画质（1）")).toBe(true);
  await app.press("Bilibili 账号");
  await app.press("退出登录");
  await app.press("role:tab[历史记录]");
  await app.waitFor("前往登录");
  expect(app.shows("初春的海岸线")).toBe(false);
  expect(app.shows("选择分集和画质（1）")).toBe(false);
});

test("navigates favorites, deduplicates parts and keeps available videos after partial failure", async () => {
  const app = await open(fixture, { platform: "macos", locale: "zh-CN", width: 1100, height: 760 });
  await app.press("收藏夹");
  await app.waitFor("自然与旅行");
  await app.press("我收藏的");
  await app.waitFor("本页没有可用内容");
  await app.press("我创建的");
  await app.press("label:打开收藏夹「待整理」");
  await app.waitFor("重复片段");
  await app.press("全选本页");
  await app.press("选择分集和画质（3）");
  await app.waitFor("1. 初春的海岸线 · 正片");
  await app.waitUntil(() => app.enabled("加入 1 个下载任务"));
  expect(app.texts().some((s) => s.includes("1 项解析失败"))).toBe(true);
  await app.press("加入 1 个下载任务");
  await app.waitFor("已加入 1 个任务");
  await app.press("重新解析");
  await app.waitFor("2. 失效视频 · 正片");
  await app.waitUntil(() => app.enabled("加入 1 个下载任务"));
  expect(app.accessibility("role:checkbox[1. 初春的海岸线 · 正片]")?.checked).toBe("false");
  await app.press("返回列表");
  await app.press("返回列表");
  await app.waitFor("自然与旅行");
});

test("changes follow type and retries a failed page", async () => {
  const app = await open(fixture, { platform: "windows", locale: "zh-CN", colorScheme: "light", width: 840, height: 600 });
  await app.press("追番追剧");
  await app.waitFor("海岛生活");
  await app.press("追剧");
  await app.waitFor("网络请求失败");
  await app.press("重试");
  await app.waitFor("大山深处");
});

test("keeps the selected upload through row reuse and returns to the original address", async () => {
  const app = await open(fixture, { platform: "linux", locale: "zh-CN", width: 840, height: 600, colorScheme: "dark" });
  await app.press("新建下载");
  await app.type("id:content-address", "https://space.bilibili.com/42");
  await app.press("解析内容");
  await app.waitFor("旅行日记 1");
  await app.press("role:checkbox[旅行日记 1]");
  await app.scroll("id:library-list", 1700);
  await app.waitFor("旅行日记 20");
  expect(app.accessibility("role:checkbox[旅行日记 20]")?.checked).toBe("false");
  await app.press("选择分集和画质（1）");
  await app.waitFor("av1000");
  await app.press("返回列表");
  await app.press("返回新建下载");
  expect(app.value("id:content-address")).toBe("https://space.bilibili.com/42");
});

test("resumes a restricted creator page after signing in with another account", async () => {
  const app = await open(fixture, { platform: "macos", locale: "zh-CN", width: 840, height: 600 });
  await app.waitFor("初春的海岸线");
  await app.press("Bilibili 账号");
  await app.press("退出登录");
  await app.press("新建下载");
  await app.type("id:content-address", "https://space.bilibili.com/42");
  await app.press("解析内容");
  await app.waitFor("Bilibili 暂时限制了访问，请稍后重试");
  await app.press("重试");
  await app.waitFor("前往登录");
  await app.press("前往登录");
  await app.press("登录其他账号");
  await app.waitFor("旅行日记 1");
  expect(app.enabled("选择分集和画质（0）")).toBe(false);
});

test("navigates from history to follows by keyboard", async () => {
  const app = await open(fixture, { platform: "macos", locale: "zh-CN", width: 840, height: 600 });
  await app.waitFor("初春的海岸线");
  await app.keyboard.press("tab");
  await app.keyboard.press("down");
  await app.waitFor("海岛生活");
});

test("ignores a late history response and returns to sign-in when a saved login expires", async () => {
  const app = await open(fixture, { platform: "macos", locale: "zh-CN", width: 840, height: 600 });
  await app.waitFor("初春的海岸线");
  await app.press("Bilibili 账号");
  await app.press("登录其他账号");
  await app.press("历史记录");
  await app.waitFor("正在加载…");
  await app.press("追番追剧");
  await app.waitFor("海岛生活");
  expect(app.shows("旧请求的结果")).toBe(false);
  await app.press("稍后再看");
  await app.waitFor("登录 Bilibili 后可查看稍后再看。");
  expect(app.shows("初春的海岸线")).toBe(false);
});
