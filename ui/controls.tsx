import { coreText } from "./messages";
import { t } from "nsh/i18n";
import { createMotion, signal, Text, View, type InputRef, type JSX } from "nsh";
import { Progress, Select, Tab, Tabs } from "nsh/base";
import { Button } from "shadcn-nsh/button";
import { Checkbox } from "shadcn-nsh/checkbox";
import { Input } from "shadcn-nsh/input";
import { RadioGroup, RadioGroupItem } from "shadcn-nsh/radio-group";
import { Picker } from "shadcn-nsh/select";
import { controlFeedback, menuEnter } from "./motion";

export function Action(props: { label: string; onPress: () => void; disabled?: boolean; primary?: boolean; danger?: boolean; testID?: string; size?: "default" | "small"; accessibilityLabel?: string }) {
  // Keep destructive queue actions quiet until the native confirmation dialog.
  return <Button testID={props.testID} accessibilityLabel={props.accessibilityLabel}
    disabled={props.disabled} onPress={() => props.onPress()} size={props.size === "small" ? "sm" : "md"}
    variant={props.primary ? "default" : props.danger ? "ghost" : "outline"}>
    {props.danger ? <Text class="text-xs text-destructive">{props.label}</Text> : props.label}
  </Button>;
}

export function Field(props: { inputRef?: (ref: InputRef) => void; label: string; value: string; onChange: (value: string) => void; placeholder?: string; masked?: boolean; multiline?: boolean; grow?: number; submitBehavior?: "submit" | "blurAndSubmit" | "newline"; onSubmit?: () => void; testID?: string; disabled?: boolean }) {
  return <View class="gap-2">
    <Text class="text-foreground text-sm">{props.label}</Text>
    <Input ref={props.inputRef} value={props.value} accessibilityLabel={props.label} testID={props.testID} disabled={props.disabled}
      placeholder={props.placeholder} masked={props.masked} multiline={props.multiline} grow={props.grow} submitBehavior={props.submitBehavior}
      onValueChange={(value) => props.onChange(value)} onSubmit={props.onSubmit} />
  </View>;
}

export function Check(props: { label: string; checked: boolean; onChange: (checked: boolean) => void; disabled?: boolean; lines?: number }) {
  // Bind the mark directly so a recycled row never fades out the previous task's check.
  return <Checkbox accessibilityLabel={props.label} checked={props.checked} disabled={props.disabled}
    onCheckedChange={(value) => props.onChange(value)} class="py-1"
    indicator={<Text class="text-primary-foreground text-xs font-semibold">{props.checked ? "✓" : ""}</Text>}>
    <Text class={`text-foreground text-sm ${props.lines ? "flex-1 min-w-0" : "shrink"}`} style={{ numberOfLines: props.lines }}>{props.label}</Text>
  </Checkbox>;
}

export function Choice(props: { label: string; value: string; items: { value: string; title: string }[]; onChange: (value: string) => void; disabled?: boolean; placeholder?: string; testID?: string }) {
  const open = signal(false), popup = createMotion();
  // Resolve against live data. Recycled episode cells can change both item set and locale.
  const selected = () => props.items.find((item) => item.value === props.value);
  return <Select accessibilityLabel={props.label} placeholder={props.placeholder} value={props.value} items={props.items} disabled={props.disabled}
    onChange={({ value }) => { if (value !== null) props.onChange(value); }}
    onOpenChange={({ open: next }) => {
      open.set(next);
      if (next) void popup.play(menuEnter);
    }}
    popupStyle={popup.style}
    popupClass="rounded-(--radius) bg-popover border border-border p-1 shadow-lg"
    itemClass="rounded-sm px-3 py-2 text-sm text-popover-foreground focus:bg-accent selected:bg-muted"
    trigger={<Picker style={{ minWidth: 0 }} testID={props.testID} accessibilityLabel={props.label}
      title={selected()?.title ?? props.placeholder ?? t("common.choose")} muted={!selected()}
      open={open()} disabled={props.disabled} />} />;
}

export function Navigation(props: { children?: JSX.Element }) {
  return <Tabs class="flex-1 min-h-0 gap-2" indicatorClass="inset-x-0 rounded-(--radius) bg-muted">{props.children}</Tabs>;
}

export function SectionTabs(props: { children?: JSX.Element }) {
  return <Tabs orientation="horizontal" class="flex-row gap-1" indicatorClass="inset-y-0 rounded-(--radius) bg-muted">{props.children}</Tabs>;
}

export function OptionGroup(props: { label: string; value: string; onChange: (value: string) => void; children?: JSX.Element }) {
  return <RadioGroup accessibilityLabel={props.label} class="flex-row flex-wrap gap-4 py-1"
    value={props.value} onValueChange={(value) => props.onChange(value)}>{props.children}</RadioGroup>;
}

export function RadioOption(props: { label: string; value: string }) {
  return <RadioGroupItem value={props.value} accessibilityLabel={props.label}>{props.label}</RadioGroupItem>;
}

export function NavItem(props: { label: string; selected: boolean; onPress: () => void }) {
  return <Tab selected={props.selected} onPress={props.onPress}
    class={`rounded-(--radius) px-3 py-2 active:bg-accent focus-visible:ring-2 focus-visible:ring-ring ${controlFeedback} ${props.selected ? "" : "hover:bg-accent/50"}`}>
    <Text class={props.selected ? "text-foreground text-sm font-semibold" : "text-muted-foreground text-sm"}>{props.label}</Text>
  </Tab>;
}

export function DownloadProgress(props: { label: string; received: number; total: number }) {
  return <Progress value={props.total > 0 ? props.received / props.total * 100 : 0}
    accessibilityLabel={props.label}
    trackClass="h-1 rounded-sm overflow-hidden bg-muted" indicatorClass="h-full bg-primary" />;
}

export function Section(props: { title: string; compact?: boolean; children?: JSX.Element }) {
  return <View class={props.compact ? "gap-2" : "gap-4"}><Text class="text-foreground text-lg font-semibold" role="header">{props.title}</Text>{props.children}</View>;
}
export function ErrorMessage(props: { text: string }) {
  return <If when={props.text}><View selectable><Text class="text-destructive text-sm">{coreText(props.text)}</Text></View></If>;
}
