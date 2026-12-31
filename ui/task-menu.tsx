import { signal } from "nsh";
import { t } from "nsh/i18n";
import { Menu, MenuContent, MenuItem, MenuSeparator, MenuTrigger } from "shadcn-nsh/menu";
import type { TaskView } from "downkyi/native";

export type TaskCommand = "pause" | "start" | "retry";
export type QueueCommand = TaskCommand | "first" | "remove";
export function accepts(command: Exclude<QueueCommand, "remove">, task: TaskView) {
  switch (command) {
    case "start": return task.phase === "paused";
    case "pause": return task.phase === "queued" || task.phase === "downloading";
    case "retry": return task.phase === "failed";
    case "first": return task.phase === "queued";
  }
}

/** The trigger is reused by virtualized cells. Never apply a menu to a replacement group. */
export function TaskMenu(props: {
  group?: TaskView;
  tasks: TaskView[];
  disabled: boolean;
  onChoose: (command: QueueCommand) => void;
}) {
  const identity = () => props.group?.group ?? props.tasks.map((task) => task.id).join(",");
  const opened = signal<string | null>(null);
  const label = () => props.group ? t("queue.group") : t("queue.selected", { count: props.tasks.length });
  const eligible = (command: Exclude<QueueCommand, "remove">) => props.tasks.some((task) =>
    (!props.group || task.group === props.group.group) && accepts(command, task));
  return <Menu open={opened() === identity()} onOpenChange={(open) => opened.set(open ? identity() : null)}>
    <MenuTrigger size="sm" variant="outline" disabled={props.disabled}
      accessibilityLabel={props.group ? t("common.titleDetail", { title: label(), detail: props.group.groupTitle }) : label()}>
      {label()}
    </MenuTrigger>
    <MenuContent align="end">
      <MenuItem disabled={!eligible("start")} onSelect={() => props.onChoose("start")}>{props.group ? t("queue.startGroup") : t("queue.startSelected")}</MenuItem>
      <MenuItem disabled={!eligible("pause")} onSelect={() => props.onChoose("pause")}>{props.group ? t("queue.pauseGroup") : t("queue.pauseSelected")}</MenuItem>
      <MenuItem disabled={!eligible("retry")} onSelect={() => props.onChoose("retry")}>{props.group ? t("queue.retryGroup") : t("queue.retrySelected")}</MenuItem>
      <MenuItem disabled={!eligible("first")} onSelect={() => props.onChoose("first")}>{props.group ? t("queue.firstGroup") : t("queue.firstSelected")}</MenuItem>
      <If when={!!props.group}>
        <MenuSeparator />
        <MenuItem destructive onSelect={() => props.onChoose("remove")}>{t("queue.removeGroup")}</MenuItem>
      </If>
    </MenuContent>
  </Menu>;
}
