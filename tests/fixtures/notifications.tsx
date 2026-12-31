import "../../ui/theme";
import { mount, signal, Text, View, type NotificationPermission, type NotificationPress } from "nsh";
import { Action } from "../../ui/controls";
import { allowNotifications, notificationIssue, watchCompletions } from "../../ui/notifications";

function Fixture() {
  const enabled = signal(false), completed = signal(0), requested = signal(0);
  const last = signal("none"), opened = signal(false);
  let press: ((event: NotificationPress) => void) | undefined;
  let permission: NotificationPermission = "granted";
  const request = async () => { requested.update((n) => n + 1); return permission; };
  const service: Parameters<typeof allowNotifications>[0] = {
    requestPermission: request,
    permission: async () => permission,
    show: async (notice) => {
      last.set([notice.title, notice.body, notice.silent].join("/"));
      return true;
    },
    on: (_, listener) => { press = listener; return () => { press = undefined; }; },
  };
  watchCompletions(() => ({ completed: completed(), settings: { notifyCompleted: enabled() } }),
    () => opened.set(true), service);
  return <View class="flex-1 p-4 gap-2">
    <Text>{last()}</Text>
    <Text>{"requests=" + requested()}</Text>
    <Text>{notificationIssue() ?? "ok"}</Text>
    <Text>{opened() ? "downloads" : "settings"}</Text>
    <Action label="Enable" onPress={() => { void allowNotifications(service).then((value) => enabled.set(value)); }} />
    <Action label="Disable" onPress={() => enabled.set(false)} />
    <Action label="Finish" onPress={() => completed.update((n) => n + 1)} />
    <Action label="Revoke" onPress={() => { permission = "denied"; }} />
    <Action label="Open" onPress={() => press?.({ id: "downkyi-completed", action: null })} />
  </View>;
}
mount(Fixture);
