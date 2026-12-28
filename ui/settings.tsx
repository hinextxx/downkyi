import { Scroll, Text, View, appInfo, createMotion, signal } from "nsh";
import { Desktop } from "downkyi/native";
import { Action, Check, Field, OptionGroup, RadioOption, Section } from "./controls";
import { appearance, selectAppearance } from "./appearance";
import { panelEnter } from "./motion";
import { backend, perform, snapshot } from "./state";
import { checking, deferred, installedVersion, requestUpdate } from "./updates";

export function SettingsPage() {
  const initial = snapshot()?.settings;
  const directory = signal(initial?.outputDir ?? "");
  const groupByTitle = signal(initial?.groupByTitle ?? true);
  const embedCover = signal(initial?.embedCover ?? true);
  const autoQuality = signal(initial?.autoQuality ?? false);
  const checkUpdates = signal(initial?.checkUpdatesOnLaunch ?? true);
  const version = installedVersion ?? appInfo().version;
  const concurrency = signal(String(initial?.maxDownloads ?? 3));
  const saved = signal(false);
  const enter = createMotion({ enter: panelEnter });
  const save = () => perform(async () => {
    if (!/^(?:[1-9]|1[0-6])$/.test(concurrency().trim())) throw new Error("同时下载任务数必须是 1 至 16 的整数");
    if (!directory().trim()) throw new Error("请填写默认保存目录");
    await backend.saveSettings({ outputDir: directory(), maxDownloads: Number(concurrency()), groupByTitle: groupByTitle(),
      embedCover: embedCover(), autoQuality: autoQuality(), checkUpdatesOnLaunch: checkUpdates() });
    saved.set(true);
  });
  return <Scroll class="flex-1"><View class="gap-4 max-w-3xl" style={enter.style}>
    <Section title="外观" compact>
      <OptionGroup>
        <RadioOption label="跟随系统" checked={appearance() === "system"} onSelect={() => selectAppearance("system")} />
        <RadioOption label="浅色" checked={appearance() === "light"} onSelect={() => selectAppearance("light")} />
        <RadioOption label="深色" checked={appearance() === "dark"} onSelect={() => selectAppearance("dark")} />
      </OptionGroup>
    </Section>
    <Section title="下载设置" compact>
      <View class="flex-row items-end gap-2">
        <View class="flex-1 min-w-0">
          <Field label="默认保存目录" value={directory()} onChange={(value) => { directory.set(value); saved.set(false); }} />
        </View>
        <Action label="选择目录…" onPress={() => { void perform(async () => { const path = await Desktop.chooseDirectory(); if (path) { directory.set(path); saved.set(false); } }); }} />
        <Action label="打开目录" onPress={() => { void perform(() => Desktop.openDirectory(directory())); }} /></View>
      <Check label="按视频标题创建文件夹，同一内容的分集存入同一文件夹" checked={groupByTitle()} onChange={(value) => { groupByTitle.set(value); saved.set(false); }} />
      <Text class="text-muted-foreground text-sm">分集编号按总集数补零，例如 8 集为 1–8，15 集为 01–15。保存规则用于新任务。</Text>
      <Check label="下载封面时也将 JPEG 嵌入 MP4 视频" checked={embedCover()} onChange={(value) => { embedCover.set(value); saved.set(false); }} />
      <Check label="所选画质或编码不可用时自动使用最高可用画质" checked={autoQuality()} onChange={(value) => { autoQuality.set(value); saved.set(false); }} />
      <Field label="同时下载任务数（1–16，重启后生效）" value={concurrency()} onChange={(value) => { concurrency.set(value); saved.set(false); }} />
    </Section>
    <Section title="关于 DownKyi" compact>
      <View class="flex-row flex-wrap items-center gap-3">
        <Text class="text-muted-foreground text-sm">{version ? "当前版本 " + version : "开发版"}</Text>
        <Action label={checking() ? "正在检查…" : deferred() ? "等待下载结束" : "检查更新…"} accessibilityLabel="检查更新"
          disabled={checking() || deferred()} onPress={() => { void requestUpdate(); }} />
        <Check label="启动时自动检查更新" checked={checkUpdates()} onChange={(value) => { checkUpdates.set(value); saved.set(false); }} />
      </View>
    </Section>
    <View class="flex-row gap-3 items-center"><Action label="保存设置" primary onPress={() => { void save(); }} /><If when={saved()}><Text class="text-muted-foreground text-sm">已保存</Text></If></View>
  </View></Scroll>;
}
