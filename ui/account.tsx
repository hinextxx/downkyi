import { Image, Scroll, Text, View, cleanup, signal } from "nsh";
import { Action, Field, Section } from "./controls";
import { backend, error, perform, snapshot } from "./state";

export function AccountPage() {
  const cookie = signal(""); const image = signal(""); const status = signal("");
  let generation = 0;
  let timer: ReturnType<typeof setInterval> | undefined; let disposed = false; let polling = false;
  const stop = () => { generation++; image.set(""); if (timer !== undefined) clearInterval(timer); timer = undefined; };
  cleanup(() => { disposed = true; stop(); });
  const begin = () => perform(async () => {
    stop(); const current = generation; const qr = await backend.beginQr(); if (disposed || current !== generation) return;
    image.set(qr.image); status.set("使用哔哩哔哩客户端扫码");
    timer = setInterval(() => {
      if (polling || disposed) return; polling = true;
      void backend.pollQr(qr.key).then(async (code) => {
        if (disposed || current !== generation) return;
        if (code === 0) { status.set("登录已验证"); stop(); await perform(async () => {}); }
        else if (code === 86038) { status.set("二维码已过期，请重新生成"); stop(); }
        else if (code === 86090) status.set("已扫码，请在手机上确认");
      }).catch((cause) => { if (!disposed && current === generation) { error.set(String(cause)); stop(); } }).finally(() => { polling = false; });
    }, 2000);
  });
  return <Scroll class="flex-1"><View class="gap-6 max-w-3xl">
    <Section title="Bilibili 账号">
      <Text class="text-foreground">{snapshot()?.session.loggedIn ? `已登录：${snapshot()?.session.name}` : "尚未登录"}</Text>
      <View class="flex-row gap-3"><Action label="验证已保存登录" onPress={() => { void perform(() => backend.refreshSession()); }} />
        <If when={snapshot()?.session.loggedIn}><Action label="退出登录" onPress={() => { stop(); status.set(""); void perform(() => backend.logout()); }} /></If></View>
    </Section>
    <Section title="扫码登录">
      <View class="flex-row"><Action label="生成二维码" onPress={() => { void begin(); }} /></View>
      <If when={image()}><Image src={image()} class="size-60" accessibilityLabel="Bilibili 登录二维码" /></If>
      <Text class="text-muted-foreground text-sm">{status()}</Text>
    </Section>
    <Section title="使用 Cookie 登录">
      <Field label="Cookie" value={cookie()} onChange={(value) => cookie.set(value)} masked placeholder="粘贴已登录请求的 Cookie header 值" />
      <Text class="text-muted-foreground text-sm">macOS 使用系统钥匙串保存登录信息。其他平台仅在本次运行中有效。验证失败会保留原有登录信息。</Text>
      <View class="flex-row"><Action label="验证并登录" disabled={!cookie().trim()} primary onPress={() => { void perform(async () => { await backend.login(cookie()); cookie.set(""); stop(); status.set(""); }); }} /></View>
    </Section>
  </View></Scroll>;
}
