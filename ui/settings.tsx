import { t } from "nsh/i18n";
import { Scroll, Text, View, appInfo, computed, createMotion, signal } from "nsh";
import { Desktop } from "downkyi/native";
import { Action, Check, Choice, ErrorMessage, Field, OptionGroup, RadioOption, Section, NavItem, SectionTabs } from "./controls";
import { OutputOptions, VideoOptions, defaultOutput, hasOutput, type VideoDefaults, LabeledChoice } from "./download-options";
import { appearance, language, selectAppearance, selectLanguage } from "./preferences";
import { panelEnter } from "./motion";
import { backend, perform, snapshot } from "./state";
import { checking, deferred, installedVersion, requestUpdate } from "./updates";

export function SettingsPage() {
  const initial = snapshot()?.settings;
  const directory = signal(initial?.outputDir ?? "");
  const groupByTitle = signal(initial?.groupByTitle ?? true);
  const template = signal(initial?.namingTemplate ?? "");
  const exporting = signal(false), report = signal("");
  const preview = computed(() => {
    try { return { name: Desktop.previewName(template(), groupByTitle()), error: "" }; }
    catch (cause) { return { name: "", error: String(cause) }; }
  });
  async function exportReport() {
    if (exporting()) return;
    exporting.set(true);
    try {
      const folder = await Desktop.chooseDirectory();
      if (folder) {
        report.set("");
        report.set(await backend.exportDiagnostics(folder));
      }
    } finally { exporting.set(false); }
  }
  const embedCover = signal(initial?.embedCover ?? true);
  const autoQuality = signal(initial?.autoQuality ?? false);
  const checkUpdates = signal(initial?.checkUpdatesOnLaunch ?? true);
  const version = installedVersion ?? appInfo().version;
  const concurrency = signal(String(initial?.maxDownloads ?? 3));
  const section = signal("general");
  const defaults = signal(initial?.defaults ?? defaultOutput());
  const video = signal<VideoDefaults>({ preferredQuality: initial?.preferredQuality ?? 0,
    preferredCodec: initial?.preferredCodec ?? 0, dynamicRange: initial?.dynamicRange ?? "auto" });
  const connections = signal(initial?.connections ?? 8);
  const globalLimit = signal(String(initial?.globalLimit ?? 0)), taskLimit = signal(String(initial?.taskLimit ?? 0));
  const validLimit = (value: string) => /^\d+$/.test(value.trim()) && Number(value) <= 1048576;
  const saved = signal(false);
  function changeTemplate(value: string) {
    template.set(value);
    saved.set(false);
  }
  const enter = createMotion({ enter: panelEnter });
  const save = () => perform(async () => {
    if (!/^(?:[1-9]|1[0-6])$/.test(concurrency().trim())) { section.set("general"); throw new Error(t("settings.invalidParallel")); }
    if (!directory().trim()) { section.set("general"); throw new Error(t("settings.invalidPath")); }
    if (preview().error) { section.set("files"); return; }
    if (!hasOutput(defaults())) { section.set("defaults"); throw new Error(t("new.chooseOutput")); }
    if (![globalLimit(), taskLimit()].every(validLimit)) { section.set("network"); throw new Error(t("prefs.invalidLimit")); }
    await backend.saveSettings({ ...video(), defaults: defaults(), connections: connections(),
      globalLimit: Number(globalLimit()), taskLimit: Number(taskLimit()), outputDir: directory(), maxDownloads: Number(concurrency()), groupByTitle: groupByTitle(), namingTemplate: template().trim(),
      embedCover: embedCover(), autoQuality: autoQuality(), checkUpdatesOnLaunch: checkUpdates() });
    saved.set(true);
  });
  return <View class="flex-1 min-h-0 max-w-3xl gap-3" style={enter.style}>
    <SectionTabs>
      <NavItem label={t("prefs.general")} selected={section() === "general"} onPress={() => section.set("general")} />
      <NavItem label={t("prefs.defaults")} selected={section() === "defaults"} onPress={() => section.set("defaults")} />
      <NavItem label={t("files.tab")} selected={section() === "files"} onPress={() => section.set("files")} />
      <NavItem label={t("prefs.network")} selected={section() === "network"} onPress={() => section.set("network")} />
    </SectionTabs>
    <If when={section() === "general"}>
      <Scroll class="flex-1"><View class="gap-4">
        <View class="flex-row flex-wrap gap-6">
          <Section title={t("settings.appearance")} compact>
            <OptionGroup label={t("settings.appearance")} value={appearance()} onChange={(value) => {
              if (value === "system" || value === "light" || value === "dark") selectAppearance(value);
            }}>
              <RadioOption label={t("common.system")} value="system" />
              <RadioOption label={t("settings.light")} value="light" />
              <RadioOption label={t("settings.dark")} value="dark" />
            </OptionGroup>
          </Section>
          <Section title={t("settings.language")} compact>
            <View class="w-44">
              <Choice testID="language" label={t("settings.language")} value={language()} onChange={selectLanguage}
                items={[{ value: "system", title: t("common.system") }, { value: "zh", title: "简体中文" },
                  { value: "en", title: "English" }, { value: "ja", title: "日本語" }]} />
            </View>
          </Section>
        </View>
        <Section title={t("settings.downloads")} compact>
          <View class="flex-row items-end gap-2">
            <View class="flex-1 min-w-0">
              <Field label={t("settings.directory")} value={directory()} onChange={(value) => { directory.set(value); saved.set(false); }} />
            </View>
            <Action label={t("settings.choose")} onPress={() => { void perform(async () => { const path = await Desktop.chooseDirectory(); if (path) { directory.set(path); saved.set(false); } }); }} />
            <Action label={t("common.open")} onPress={() => { void perform(() => Desktop.openDirectory(directory())); }} /></View>
          <Check label={t("settings.group")} disabled={!!template().trim()} checked={groupByTitle()} onChange={(value) => { groupByTitle.set(value); saved.set(false); }} />
          <Text class="text-muted-foreground text-sm">{template().trim() ? t("files.override") : t("settings.naming")}</Text>
          <Check label={t("settings.embed")} checked={embedCover()} onChange={(value) => { embedCover.set(value); saved.set(false); }} />
          <Check label={t("settings.autoQuality")} checked={autoQuality()} onChange={(value) => { autoQuality.set(value); saved.set(false); }} />
          <Field label={t("settings.parallel")} value={concurrency()} onChange={(value) => { concurrency.set(value); saved.set(false); }} />
        </Section>
        <Section title={t("about.title")} compact>
          <View class="flex-row flex-wrap items-center gap-3">
            <Text class="text-muted-foreground text-sm">{version ? t("about.version", { version }) : t("about.dev")}</Text>
            <Action label={checking() ? t("update.checking") : deferred() ? t("update.waiting") : t("update.check")} accessibilityLabel={t("update.title")}
              disabled={checking() || deferred()} onPress={() => { void requestUpdate(); }} />
            <Check label={t("update.auto")} checked={checkUpdates()} onChange={(value) => { checkUpdates.set(value); saved.set(false); }} />
          </View>
          <View class="flex-row"><Action label={t("files.log")} disabled={exporting()} onPress={() => { void perform(exportReport); }} /></View>
          <Text class="text-muted-foreground text-sm">{t("files.privacy")}</Text>
          <If when={report()}><View selectable><Text class="text-foreground text-sm">{t("files.exported", { path: report() })}</Text></View></If>
        </Section>
      </View></Scroll>
    </If>
    <If when={section() === "files"}>
      <Scroll class="flex-1"><View class="gap-6">
        <Section title={t("files.tab")} compact>
          <Field label={t("files.template")} testID="naming-template" value={template()}
            placeholder="{author}/{title}/{index} {episode}" onChange={changeTemplate} />
          <Text class="text-muted-foreground text-sm">{t("files.help")}</Text>
          <View class="flex-row flex-wrap gap-2">
            <Action label={t("files.series")} onPress={() => changeTemplate("{author}/{title}/{index} {episode}")} />
            <Action label={t("files.video")} onPress={() => changeTemplate("{date} {title} {index} [{quality}][{codec}]")} />
            <Action label={t("files.reset")} disabled={!template()} onPress={() => changeTemplate("")} />
          </View>
        </Section>
        <Section title={t("files.preview")} compact>
          <ErrorMessage text={preview().error} />
          <If when={preview().name}><View selectable><Text testID="filename-preview" class="text-foreground text-sm">{preview().name}</Text></View></If>
        </Section>
        <Section title={t("files.fields")} compact>
          <View selectable><Text class="text-muted-foreground text-sm">{t("files.keys")}</Text></View>
          <Text class="text-muted-foreground text-sm">{t("settings.naming")}</Text>
        </Section>
      </View></Scroll>
    </If>
    <If when={section() === "defaults"}>
      <Scroll class="flex-1"><View class="gap-6">
        <Section title={t("prefs.output")} compact>
          <OutputOptions value={defaults()} defaults change={(patch) => { defaults.set({ ...defaults(), ...patch }); saved.set(false); }} />
          <If when={!hasOutput(defaults())}><Text class="text-destructive text-sm">{t("new.chooseOutput")}</Text></If>
          <Text class="text-muted-foreground text-sm">{t("files.nfoHint")}</Text>
          <Text class="text-muted-foreground text-sm">{t("prefs.subtitleHint")}</Text>
        </Section>
        <Section title={t("prefs.media")} compact>
          <VideoOptions value={video()} change={(patch) => { video.set({ ...video(), ...patch }); saved.set(false); }} />
          <Text class="text-muted-foreground text-sm">{t("prefs.mediaHint")}</Text>
        </Section>
      </View></Scroll>
    </If>
    <If when={section() === "network"}>
      <Scroll class="flex-1"><View class="gap-6">
        <Section title={t("prefs.connections")} compact>
          <View class="flex-row"><LabeledChoice label={t("prefs.links")} value={String(connections())} testID="connections"
            items={["1", "2", "4", "6", "8", "12", "16"].map((n): [string, string] => [n, n])}
            onChange={(n) => { connections.set(Number(n)); saved.set(false); }} /></View>
          <Text class="text-muted-foreground text-sm">{t("prefs.linkHint")}</Text>
        </Section>
        <Section title={t("prefs.limits")} compact>
          <View class="flex-row gap-3">
            <View class="flex-1"><Field testID="global-limit" label={t("prefs.global")} value={globalLimit()}
              onChange={(v) => { globalLimit.set(v); saved.set(false); }} /></View>
            <View class="flex-1"><Field testID="task-limit" label={t("prefs.task")} value={taskLimit()}
              onChange={(v) => { taskLimit.set(v); saved.set(false); }} /></View>
          </View>
          <If when={!validLimit(globalLimit()) || !validLimit(taskLimit())}><Text class="text-destructive text-sm">{t("prefs.invalidLimit")}</Text></If>
          <Text class="text-muted-foreground text-sm">{t("prefs.limitHint")}</Text>
        </Section>
      </View></Scroll>
    </If>
    <View class="flex-row gap-3 items-center"><Action label={t("settings.save")} primary onPress={() => { void save(); }} /><If when={saved()}><Text class="text-muted-foreground text-sm">{t("settings.saved")}</Text></If></View>
  </View>;
}
