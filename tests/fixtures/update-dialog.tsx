import "../../ui/theme";
import { mount, signal, Text, View } from "nsh";
import { Action } from "../../ui/controls";
import { UpdateDialog } from "../../ui/update-dialog";
import type { UpdateOffer } from "downkyi/native";

function Fixture() {
  const offer = signal<UpdateOffer | null>(null);
  function show(notes: string, canInstall = true) {
    offer.set({ version: "0.7.0", automatic: false, notes, canInstall });
  }
  return <View class="flex-1 flex-row bg-background">
    <View class="w-48 bg-sidebar p-6"><Text class="text-sidebar-foreground">DownKyi</Text></View>
    <View class="flex-1 p-6 gap-3">
      <Action label="Preview" onPress={() => show("第一项更新。\n\n第二项更新。")} />
      <Action label="Long" onPress={() => show(Array.from({ length: 20 }, (_, i) =>
        `${i + 1}. Update item ${i + 1}`).join("\n\n"))} />
      <Action label="External" onPress={() => show("", false)} />
    </View>
    <If when={offer()}>{(value) => <UpdateDialog offer={value()} current="0.6.1" onClose={() => offer.set(null)} />}</If>
  </View>;
}
mount(Fixture);
