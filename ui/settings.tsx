import { t } from "nsh/i18n";
import { Scroll, Text, View, appInfo, createMotion, signal } from "nsh";
import { Desktop } from "downkyi/native";
import { Action, Check, Choice, Field, OptionGroup, RadioOption, Section } from "./controls";
import { appearance, language, selectAppearance, selectLanguage } from "./preferences";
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
    if (!/^(?:[1-9]|1[0-6])$/.test(concurrency().trim())) throw new Error(t("settings.invalidParallel"));
    if (!directory().trim()) throw new Error(t("settings.invalidPath"));
    await backend.saveSettings({ outputDir: directory(), maxDownloads: Number(concurrency()), groupByTitle: groupByTitle(),
      embedCover: embedCover(), autoQuality: autoQuality(), checkUpdatesOnLaunch: checkUpdates() });
    saved.set(true);
  });
  return <Scroll class="flex-1"><View class="gap-4 max-w-3xl" style={enter.style}>
    <View class="flex-row flex-wrap gap-6">
      <Section title={t("settings.appearance")} compact>
        <OptionGroup>
          <RadioOption label={t("common.system")} checked={appearance() === "system"} onSelect={() => selectAppearance("system")} />
          <RadioOption label={t("settings.light")} checked={appearance() === "light"} onSelect={() => selectAppearance("light")} />
          <RadioOption label={t("settings.dark")} checked={appearance() === "dark"} onSelect={() => selectAppearance("dark")} />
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
      <Check label={t("settings.group")} checked={groupByTitle()} onChange={(value) => { groupByTitle.set(value); saved.set(false); }} />
      <Text class="text-muted-foreground text-sm">{t("settings.naming")}</Text>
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
    </Section>
    <View class="flex-row gap-3 items-center"><Action label={t("settings.save")} primary onPress={() => { void save(); }} /><If when={saved()}><Text class="text-muted-foreground text-sm">{t("settings.saved")}</Text></If></View>
  </View></Scroll>;
}
