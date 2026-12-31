import { t, type TranslationKey } from "nsh/i18n";
import coreMessages from "../locales/core.json";

// The headless core also stores these original messages in Turso. Translate only
// known text at display time, so existing tasks follow the language of the UI.
function message(value: string) {
  const key = `core.${value}` as Extract<TranslationKey, `core.${string}`>;
  // Unknown strings can include remote messages or video titles. Never pass them to t().
  return Object.hasOwn(coreMessages, key) ? t(key) : value;
}

export function qualityChanged(reason: string) {
  return reason === "所选画质已不可用，请重新选择" || reason === "所选画质或编码已不可用，请重新选择";
}

export function qualityLabel(label: string) {
  if (t("app.locale") === "zh-CN" || !/[\u4e00-\u9fff]/.test(label)) return label;
  const known = message(label);
  if (known !== label) return known;
  // Bilibili also supplies descriptions such as "高清 1080P60" and "4K 超清".
  const resolution = label.match(/(?:8K|4K|\d{3,4}P)(?:\s*(?:60|120)(?:帧|FPS)?)?/i);
  if (!resolution) return label;
  const name = resolution[0].replace(/(\dP)\s*(60|120)(?:帧|FPS)?/i, "$1 $2 fps");
  return label.includes("高码率") ? t("feedback.highBitrate", { name }) : name;
}

const prefixes = {
  "媒体处理失败": "feedback.media", "文件操作失败": "feedback.file",
  "数据库操作失败": "feedback.db", "数据格式错误": "feedback.json", "网络请求失败": "feedback.network",
} as const;

export function coreText(source: string): string {
  const value = source.replace(/^Error: /, "");
  // Drafts survive navigation. Resolve their own validation keys only when displayed.
  switch (value) {
    case "new.noVideo": case "new.noAudio": case "new.emptyClipboard": case "new.clipboardError": case "new.missing": case "new.noEpisodes": return t(value);
  }
  if (!value || t("app.locale") === "zh-CN" || !/[\u4e00-\u9fff]/.test(value)) return value;
  if (value.includes("\n")) return value.split("\n").map(coreText).join("\n");

  const segment = value.match(/^正在准备剧情片段 (\d+) \/ (\d+)$/);
  if (segment) return t("feedback.segment", { index: segment[1], total: segment[2] });
  const missing = value.match(/^已输出可用内容；无(.+)$/);
  if (missing) return t("feedback.missing", { items: missing[1].split("、").map(message).join(t("app.locale") !== "en" ? "、" : ", ") });
  const advice = value.match(/^(.+)。(请[^。]+。)$/);
  if (advice && message(advice[2]) !== advice[2]) return t("feedback.advice", { message: coreText(advice[1]), advice: message(advice[2]) });
  const api = value.match(/^Bilibili 返回错误 (-?\d+)：(.+)$/);
  if (api) return t("feedback.api", { code: api[1], message: message(api[2]) });
  const exit = value.match(/^FFmpeg 退出码 (-?\d+)$/);
  if (exit) return t("feedback.exit", { code: exit[1] });
  const tool = value.match(/^无法启动内置 (.+?)，(.+?)（(.+)）$/);
  if (tool) return t("feedback.tool", { tool: tool[1], advice: message(tool[2]), reason: tool[3] });
  const split = value.indexOf("：");
  if (split > 0) {
    const prefix = value.slice(0, split);
    const reason = coreText(value.slice(split + 1));
    if (Object.hasOwn(prefixes, prefix)) return t(prefixes[prefix as keyof typeof prefixes], { reason });
    // Native batch failures are prefixed with the source title.
    if (reason !== value.slice(split + 1)) return t("common.titleDetail", { title: prefix, detail: reason });
  }
  return message(value);
}
