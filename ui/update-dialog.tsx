import { cleanup, signal, Text, View } from "nsh";
import { TextView } from "nsh/base";
import { t } from "nsh/i18n";
import { downloadUpdate, installAndRestart, installOnQuit, type UpdateProgress } from "nsh/updater";
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from "shadcn-nsh/dialog";
import { UpdatePromptUi, type UpdateOffer } from "downkyi/native";
import { Action, Check, DownloadProgress } from "./controls";
import { bytes } from "./format";

// The signed feed uses Markdown. Older feeds used one plain paragraph per change.
function numberedNotes(value?: string | null) {
  const notes = value?.trim();
  if (!notes || /^\d+\.\s/.test(notes)) return notes;
  return notes.split(/\r?\n\s*\r?\n/).map((text, i) => `${i + 1}. ${text}`).join("\n\n");
}

type Stage = "offer" | "downloading" | "ready" | "installing" | "failed";

export function UpdateDialog(props: { offer: UpdateOffer; current: string; onClose: () => void }) {
  const automatic = signal(props.offer.automatic);
  const stage = signal<Stage>("offer"), failure = signal("");
  const progress = signal<UpdateProgress>({ received: 0 });
  const transfer = new AbortController();
  let closed = false;
  cleanup(() => { closed = true; transfer.abort(); });

  function close(skip = false) {
    if (closed) return;
    closed = true;
    if (stage() === "downloading") transfer.abort();
    UpdatePromptUi.dismiss(skip);
    props.onClose();
  }

  function failed(cause: unknown) {
    if (closed) return;
    failure.set(t("update.failed", { reason: String(cause).replace(/^Error: /, "") }));
    stage.set("failed");
  }

  async function download() {
    if (stage() !== "offer") return;
    try {
      if (!props.offer.canInstall) {
        if (await UpdatePromptUi.openPage()) close();
        else failed(t("update.openFailed"));
        return;
      }
      stage.set("downloading");
      await downloadUpdate(progress.set, { signal: transfer.signal });
      if (!closed) stage.set("ready");
    } catch (cause) { failed(cause); }
  }

  async function install(restart: boolean) {
    if (stage() !== "ready") return;
    stage.set("installing");
    try {
      if (restart) await installAndRestart();
      else await installOnQuit();
      close();
    } catch (cause) { failed(cause); }
  }

  return <Dialog open onOpenChange={(next) => { if (!next) close(); }}>
    <DialogContent testID="update-dialog" width={560} closeOnBackdropPress={false} closeOnEscape={stage() !== "installing"}>
      <DialogHeader testID="update-header">
        <DialogTitle>{t("update.available", { version: props.offer.version })}</DialogTitle>
        <DialogDescription>{t("update.current", { version: props.current })}</DialogDescription>
      </DialogHeader>
      <If when={numberedNotes(props.offer.notes)}>{(notes) =>
        <TextView markdown={notes()} selectable class="text-sm text-foreground"
          classes={{ list: "gap-3", listMarker: "font-semibold tabular-nums" }} />
      }</If>
      <DialogFooter testID="update-footer">
        <View class="flex-1 gap-3">
          <If when={stage() === "offer"}>
            <If when={props.offer.canInstall}>
              <Check label={t("update.automatic")} checked={automatic()}
                onChange={(enabled) => { automatic.set(enabled); UpdatePromptUi.setAutomatic(enabled); }} />
            </If>
            <View class="flex-row items-center gap-2">
              <Action label={t("update.skip")} onPress={() => close(true)} />
              <View class="flex-1" />
              <Action label={t("update.later")} onPress={() => close()} />
              <Action primary label={props.offer.canInstall ? t("update.download") : t("update.page")} onPress={() => { void download(); }} />
            </View>
          </If>
          <If when={stage() === "downloading"}>
            <View class="flex-row items-center gap-3">
              <View class="flex-1 gap-2">
                <Text class="text-foreground text-sm tabular-nums">{t("update.downloading")} {bytes(progress().received)}{progress().total ? ` / ${bytes(progress().total!)}` : ""}</Text>
                <If when={progress().total}>{(total) =>
                  <DownloadProgress label={t("update.downloading")} received={progress().received} total={total()} />
                }</If>
              </View>
              <Action label={t("common.cancel")} onPress={() => close()} />
            </View>
          </If>
          <If when={stage() === "ready"}>
            <View class="flex-row justify-end gap-2">
              <Action label={t("update.onQuit")} onPress={() => { void install(false); }} />
              <Action primary label={t("update.restart")} onPress={() => { void install(true); }} />
            </View>
          </If>
          <If when={stage() === "installing"}><Text class="text-foreground text-sm">{t("update.installing")}</Text></If>
          <If when={stage() === "failed"}>
            <Text class="text-destructive text-sm" style={{ numberOfLines: 4 }}>{failure()}</Text>
            <View class="flex-row justify-end"><Action label={t("common.close")} onPress={() => close()} /></View>
          </If>
        </View>
      </DialogFooter>
    </DialogContent>
  </Dialog>;
}
