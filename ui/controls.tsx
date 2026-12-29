import { coreText } from "./messages";
import { t } from "nsh/i18n";
import { createMotion, signal, Text, View, type JSX } from "nsh";
import { Button, Checkbox, Input, Progress, Radio, RadioGroup, Select, Tab, Tabs } from "nsh/base";
import { controlFeedback, menuEnter } from "./motion";

const control = "rounded-(--radius) px-3 py-2 focus-visible:ring-2 focus-visible:ring-ring disabled:opacity-50";

export function Action(props: { label: string; onPress: () => void; disabled?: boolean; primary?: boolean; danger?: boolean; testID?: string; size?: "default" | "small"; accessibilityLabel?: string }) {
  return <Button testID={props.testID} accessibilityLabel={props.accessibilityLabel} disabled={props.disabled} onPress={props.onPress}
    class={`rounded-(--radius) focus-visible:ring-2 focus-visible:ring-ring disabled:opacity-50 ${controlFeedback} ${props.size === "small" ? "px-2 py-1 items-center justify-center" : "px-3 py-2"} ${props.primary ? "bg-primary active:bg-primary/90" : "border border-border hover:bg-accent active:bg-muted"}`}>
    <Text class={`${props.size === "small" ? "text-xs" : "text-sm"} ${props.primary ? "text-primary-foreground" : props.danger ? "text-destructive" : "text-foreground"}`}>{props.label}</Text>
  </Button>;
}

export function Field(props: { label: string; value: string; onChange: (value: string) => void; placeholder?: string; masked?: boolean; multiline?: boolean; onSubmit?: () => void; testID?: string; disabled?: boolean }) {
  return <View class="gap-2">
    <Text class="text-foreground text-sm">{props.label}</Text>
    <Input value={props.value} accessibilityLabel={props.label} testID={props.testID} disabled={props.disabled}
      placeholder={props.placeholder} masked={props.masked} multiline={props.multiline}
      onChange={({ value }) => props.onChange(value)} onSubmit={props.onSubmit}
      class={`${control} border border-input bg-background text-foreground text-sm`} />
  </View>;
}

export function Check(props: { label: string; checked: boolean; onChange: (checked: boolean) => void; disabled?: boolean; lines?: number }) {
  return <Checkbox accessibilityLabel={props.label} checked={props.checked} disabled={props.disabled} onChange={({ checked }) => props.onChange(checked)}
    class="flex-row items-center gap-2 py-1 focus-visible:ring-2 focus-visible:ring-ring disabled:opacity-50"
    indicatorClass="size-4 rounded-sm border border-input items-center justify-center checked:bg-primary checked:border-primary"
    indicator={<Text class="text-primary-foreground text-xs">{props.checked ? "✓" : ""}</Text>}>
    <Text class={`text-foreground text-sm ${props.lines ? "flex-1 min-w-0" : "shrink"}`} style={{ numberOfLines: props.lines }}>{props.label}</Text>
  </Checkbox>;
}

export function Choice(props: { label: string; value: string; items: { value: string; title: string }[]; onChange: (value: string) => void; disabled?: boolean; placeholder?: string; testID?: string }) {
  const open = signal(false), popup = createMotion();
  const title = () => props.items.find((item) => item.value === props.value)?.title ?? props.placeholder ?? t("common.choose");
  return <Select accessibilityLabel={props.label} placeholder={props.placeholder} value={props.value} items={props.items} disabled={props.disabled}
    onChange={({ value }) => { if (value !== null) props.onChange(value); }}
    onOpenChange={({ open: next }) => {
      open.set(next);
      if (next) void popup.play(menuEnter);
    }}
    popupStyle={popup.style}
    popupClass="rounded-(--radius) bg-popover border border-border p-1 shadow-lg"
    itemClass="rounded-sm px-3 py-2 text-sm text-popover-foreground focus:bg-accent selected:bg-muted"
    trigger={<View testID={props.testID} class={`${control} ${controlFeedback} flex-row border border-input items-center gap-3 ${props.disabled ? "opacity-50" : open() ? "bg-accent" : "hover:bg-accent active:bg-muted"}`}>
      <Text class="text-foreground text-sm flex-1">{title()}</Text><Text class="text-muted-foreground text-xs">⌄</Text>
    </View>} />;
}

export function Navigation(props: { children?: JSX.Element }) {
  return <Tabs class="flex-1 min-h-0 gap-2" indicatorClass="inset-x-0 rounded-(--radius) bg-muted">{props.children}</Tabs>;
}

export function OptionGroup(props: { children?: JSX.Element }) {
  return <RadioGroup class="flex-row flex-wrap gap-2">{props.children}</RadioGroup>;
}

export function RadioOption(props: { label: string; checked: boolean; onSelect: () => void }) {
  return <Radio checked={props.checked} onChange={props.onSelect}
    class={`group flex-row items-center gap-2 rounded-(--radius) px-3 py-2 hover:bg-accent active:bg-muted focus-visible:ring-2 focus-visible:ring-ring ${controlFeedback}`}>
    <View class="size-4 rounded-full border border-input items-center justify-center group-checked:border-primary">
      <View class="size-2 rounded-full group-checked:bg-primary" />
    </View>
    <Text class="text-sm text-foreground">{props.label}</Text>
  </Radio>;
}

export function NavItem(props: { label: string; selected: boolean; onPress: () => void }) {
  return <Tab selected={props.selected} onPress={props.onPress}
    class={`rounded-(--radius) px-3 py-2 active:bg-accent focus-visible:ring-2 focus-visible:ring-ring ${controlFeedback} ${props.selected ? "" : "hover:bg-accent"}`}>
    <Text class={props.selected ? "text-foreground text-sm font-semibold" : "text-muted-foreground text-sm"}>{props.label}</Text>
  </Tab>;
}

export function DownloadProgress(props: { title: string; received: number; total: number }) {
  return <Progress value={props.total > 0 ? props.received / props.total * 100 : 0}
    accessibilityLabel={t("task.progress", { title: props.title })}
    trackClass="h-1 rounded-sm overflow-hidden bg-muted" indicatorClass="h-full bg-primary" />;
}

export function Section(props: { title: string; compact?: boolean; children?: JSX.Element }) {
  return <View class={props.compact ? "gap-2" : "gap-4"}><Text class="text-foreground text-lg font-semibold" role="header">{props.title}</Text>{props.children}</View>;
}
export function ErrorMessage(props: { text: string }) {
  return <If when={props.text}><View selectable><Text class="text-destructive text-sm">{coreText(props.text)}</Text></View></If>;
}
