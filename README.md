# DownKyi Native

用 Rust 和 [NSH](https://github.com/longbridge/nsh) 重写的哔哩哔哩桌面下载工具。支持按集选择画质和编码、批量下载、断点续传，以及保存封面、字幕和弹幕。

项目仍在开发中，目前以 macOS 为主要验证平台。Windows 和 Linux 的打包与平台验收尚未完成。开发版的数据格式可能调整。

## 使用

1. 在“新建下载”中粘贴视频、番剧、课程链接，或输入 BV／av 号，点击“解析内容”。
2. 勾选分集和要保存的内容。可以统一设置整剧画质与格式，再为单集指定不同的选项。格式列提供 AVC、HEVC 和 AV1 等视频编码。
3. 点击“加入下载任务”。后台准备期间可以继续添加新链接。若所选画质失效，可在“下载任务”中集中确认，也可在设置里开启自动选择最高可用画质。

只用下载自己有权获取的内容。实际可用的画质、音轨和字幕取决于来源与当前账号权限。

| 功能 | 行为 |
| --- | --- |
| 选集 | 带分 P 或剧集编号的链接默认选中对应分集。统一设置只列出已选分集共同支持的组合。 |
| 下载管理 | 按来源分组、按标题或 BV／AV 号搜索、按状态筛选。全部开始、全部暂停和重试失败作用于整个队列，移除所选只处理选中的可见任务。 |
| 文件命名 | 默认以视频标题建文件夹，编号按总集数补零。8 集从 `1` 开始，15 集从 `01` 开始。重名时追加编号，已有文件保留。 |
| 音视频 | 支持 DASH 和 DURL。纯音频保留 AAC、FLAC 或 E-AC-3 编码，分别保存为 M4A、FLAC 或 MP4。 |
| 附加内容 | 支持独立 JPEG 封面、SRT 字幕、XML 和 ASS 弹幕。选择视频和封面时可同时将封面嵌入 MP4。 |
| 外观 | 可选浅色、深色或跟随系统。 |

应用使用本地嵌入式 [Turso](https://github.com/tursodatabase/turso) 保存任务和设置。macOS 默认数据目录为 `~/Library/Application Support/DownKyiNative`，登录凭据保存在系统钥匙串中。其他平台的登录仅在当前会话中有效。

## 下载 macOS 测试构建

打开 [Actions → Build macOS](https://github.com/hinextxx/downkyi/actions/workflows/macos.yml)，选择最近一次成功的 `main` 推送或手动构建，在 **Artifacts** 中下载 `DownKyi-macos-arm64.zip`。构建产物保留 14 天，适用于 Apple Silicon，内含 FFmpeg 和 ffprobe。应用使用 ad hoc 签名，未经 Apple 公证。

推送到 `main` 或点击 **Run workflow** 会执行检查、界面构建、NSH 界面测试和打包校验。面向 `main` 的 PR 只运行检查、界面构建和测试。工作流不会创建 GitHub Release。

## 从源码运行

macOS 开发需要 Xcode Command Line Tools、支持 Rust 2024 edition 的稳定工具链和 [NSH 0.9.0](https://github.com/longbridge/nsh/releases/tag/v0.9.0)。请确保 `nsh` 在 `PATH` 中，版本与 [Cargo.toml](Cargo.toml) 的 `nsh-core` 一致。

```sh
git clone https://github.com/hinextxx/downkyi.git
cd downkyi
./scripts/dev root
./scripts/dev check
./scripts/build-ffmpeg
./scripts/dev run
```

`./scripts/build-ffmpeg` 下载并校验 FFmpeg 9.1 源码，在本地构建启用系统 zlib 的 Release 版 FFmpeg 和 ffprobe。仅做界面检查或运行界面测试时可以跳过此步。

### 工作目录

`./scripts/dev root` 输出实际使用的工作目录。脚本依次采用以下配置。

1. 环境变量 `DOWNKYI_WORK_ROOT`。
2. 仓库根目录的 `.downkyi-work-root` 文件，内容为一行绝对路径。此文件由 Git 忽略。
3. 默认位置 `$XDG_DATA_HOME/downkyi-dev`。未设置 XDG 数据目录时使用 `$HOME/.local/share/downkyi-dev`。

建议在第一次构建前选定工作目录，为不同检出目录使用各自的工作目录。脚本将 Cargo、NSH、媒体工具、测试和开发数据放在这里。源码中的 `.nsh` 与 `tests/fixtures/.nsh` 是指向生成目录的本地符号链接。如果链接指向其他工作目录，脚本会停止并提示检查。

| 目录 | 内容 |
| --- | --- |
| `build/cargo`、`build/nsh`、`build/nsh-fixtures` | 编译产物、生成的类型和测试宿主 |
| `build/bundle`、`build/package` | 界面包、macOS 应用和 ZIP |
| `cache`、`tools`、`tmp` | 依赖缓存、媒体工具和临时文件 |
| `debug` | 独立的开发数据库、下载输出和日志 |

### 检查与打包

```sh
./scripts/dev check                 # Rust 与 TSX 类型检查
./scripts/dev build                 # 编译 NSH 界面包
./scripts/dev test                  # 运行全部 NSH 界面测试
./scripts/dev test Tasks.test.tsx   # 只运行下载队列测试
./scripts/dev package               # 构建 macOS 应用并校验 ZIP
./scripts/dev app                   # 使用隔离数据目录运行打包的应用
```

macOS 包内含 FFmpeg、ffprobe 和许可文件。打包脚本使用本地 ad hoc 签名，并在解包后验证签名和工具可执行性。生成的 ZIP 用于本地验证，未经 Apple 公证。

### 下载诊断

诊断程序使用匿名会话，下载样本限五分钟以内。请将 `<视频地址>` 替换成可访问的公开视频链接。每次运行需要指定尚不存在的输出目录。

```sh
work_dir="$(./scripts/dev root)"
./scripts/dev cargo run -p downkyi-core --example inspect -- '<视频地址>'
./scripts/dev cargo run -p downkyi-core --example download -- '<视频地址>' "$work_dir/debug/media-demo" --exercise-controls
./scripts/dev cargo run -p downkyi-core --example download -- '<视频地址>' "$work_dir/debug/extras-demo" --extras-only
```

## 代码结构

- [crates/downkyi-core](crates/downkyi-core) 负责内容解析、下载调度、分段校验、媒体处理和持久化。
- [src/lib.rs](src/lib.rs) 将 Rust 服务和平台能力提供给 NSH。
- [App.tsx](App.tsx) 与 [ui](ui) 负责界面、交互和主题。控件约定见 [DESIGN.md](DESIGN.md)。

## 上游与许可

本项目参考 [DownKyiCore](https://github.com/crazysmile-PhD/downkyicore) 的协议处理和下载行为，采用 Rust 与 NSH 独立实现。当前对照基线为 [`bb7cc2a`](https://github.com/crazysmile-PhD/downkyicore/commit/bb7cc2a2953b4c557d2b16babf0da31d00e0086d)。工具箱、个人收藏与历史记录等功能尚未移植。

项目采用 [GPL-3.0-only](LICENSE)。上游归属、依赖与媒体工具说明见 [第三方声明](THIRD-PARTY-NOTICES.md)。
