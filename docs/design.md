# 界面基础

[App.tsx](../App.tsx) 负责页面切换和应用生命周期。[ui/controls.tsx](../ui/controls.tsx) 通过 [shadcn-nsh](https://github.com/aningdev/shadcn-nsh/tree/v0.33.2) 的 native 主题统一 NSH 控件的尺寸和交互反馈，保留业务无障碍名称。页面组合公共控件，具体行为见 [界面约定](../DESIGN.md)。

## 控件选择

| 用途 | 组件 |
| --- | --- |
| 侧栏导航 | `Tabs`、`Tab` |
| 输入、勾选与选择 | shadcn-nsh 的 `Input`、`Checkbox`、`RadioGroup`、`RadioGroupItem`、`Picker`，NSH 的 `Select` |
| 下载进度与长列表 | `Progress`、`List` |
| 操作与确认 | shadcn-nsh 的 `Button` 和 NSH 的 `AlertDialog` |

窗口、菜单、目录选择和打开目录优先使用 NSH 平台能力。需要补充平台行为时，先核对当前版本生成的 `.nsh/types` 与对应源码，将平台差异隔离在 Rust 适配层。

## 视觉和交互

- 使用系统字体、NSH 默认间距尺度及语义主题色。颜色之外还需要文字或控件状态表达选择、进度与错误。
- 保持悬停、按下、键盘焦点、禁用、选中、加载与失败反馈可辨。无障碍名称保持稳定，单独报告勾选状态。
- 区分空列表、无匹配项、资源不可用、请求失败和用户取消。仅在可测量时展示数值进度。
- 业务状态按任务或分集 ID 保存，避免随虚拟列表单元回收而丢失。
- 键盘操作与焦点管理交给 NSH 标准控件，复用 [公共动效](../ui/motion.ts)。
