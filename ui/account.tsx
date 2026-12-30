import { t } from "nsh/i18n";
import { Image, Scroll, Text, View, cleanup, signal } from "nsh";
import { Action, Field, Section } from "./controls";
import { backend, error, perform, snapshot } from "./state";

export function AccountPage() {
  const cookie = signal(""); const image = signal(""); const status = signal("");
  const persistence = () => snapshot()?.session.persistence;
  const notice = () => {
    switch (persistence()) {
      case "memory": return t("account.memory");
      case "locked": return t("account.locked");
      case "expired": return t("account.expired");
      case "offline": return t("account.offline");
      case "restoring": return t("library.restoring");
      default: return "";
    }
  };
  let generation = 0;
  let timer: ReturnType<typeof setInterval> | undefined; let disposed = false; let polling = false;
  const stop = () => { generation++; image.set(""); if (timer !== undefined) clearInterval(timer); timer = undefined; };
  cleanup(() => { disposed = true; stop(); });
  const begin = () => perform(async () => {
    stop(); const current = generation; const qr = await backend.beginQr(); if (disposed || current !== generation) return;
    image.set(qr.image); status.set(t("account.scan"));
    timer = setInterval(() => {
      if (polling || disposed) return; polling = true;
      void backend.pollQr(qr.key).then(async (code) => {
        if (disposed || current !== generation) return;
        if (code === 0) { status.set(t("account.success")); stop(); await perform(async () => {}); }
        else if (code === 86038) { status.set(t("account.qrExpired")); stop(); }
        else if (code === 86090) status.set(t("account.confirm"));
      }).catch((cause) => { if (!disposed && current === generation) { error.set(String(cause)); stop(); } }).finally(() => { polling = false; });
    }, 2000);
  });
  return <Scroll class="flex-1"><View class="gap-6 max-w-3xl">
    <Section title={t("nav.account")}>
      <Text class="text-foreground">{snapshot()?.session.loggedIn ? t("account.signedIn", { name: snapshot()?.session.name ?? "" }) : t("account.signedOut")}</Text>
      <If when={notice()}><Text class="text-muted-foreground text-sm">{notice()}</Text></If>
      <View class="flex-row gap-3"><Action label={t("account.verify")} disabled={persistence() === "restoring"} onPress={() => { void perform(() => backend.refreshSession()); }} />
        <If when={persistence() && persistence() !== "restoring"}><Action label={t("account.logout")} onPress={() => { stop(); status.set(""); cookie.set(""); void perform(() => backend.logout()); }} /></If></View>
    </Section>
    <Section title={t("account.qr")}>
      <View class="flex-row"><Action label={t("account.generate")} onPress={() => { void begin(); }} /></View>
      <If when={image()}><Image src={image()} class="size-60" accessibilityLabel={t("account.qrLabel")} /></If>
      <Text class="text-muted-foreground text-sm">{status()}</Text>
    </Section>
    <Section title={t("account.cookie")}>
      <Field label="Cookie" value={cookie()} onChange={(value) => cookie.set(value)} masked placeholder={t("account.paste")} />
      <Text class="text-muted-foreground text-sm">{t("account.storage")}</Text>
      <View class="flex-row"><Action label={t("account.login")} disabled={!cookie().trim()} primary onPress={() => { void perform(async () => { await backend.login(cookie()); cookie.set(""); stop(); status.set(""); }); }} /></View>
    </Section>
  </View></Scroll>;
}
