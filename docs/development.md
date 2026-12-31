# DownKyi Native 开发指南

[返回项目首页](../README.md)

## 从源码运行

macOS 开发需要 Xcode Command Line Tools、支持 Rust 2024 edition 的稳定工具链和 [NSH 0.12.0](https://github.com/longbridge/nsh/releases/tag/v0.12.0)。请确保 `nsh` 在 `PATH` 中，版本与 [Cargo.toml](../Cargo.toml) 的 `nsh-core` 一致。

```sh
git clone https://github.com/hinextxx/downkyi.git
cd downkyi
./scripts/dev root
./scripts/dev check
./scripts/build-ffmpeg
./scripts/dev run
```

本机升级到新的 NSH 稳定版后，`./scripts/dev` 的 `check`、`build`、`test`、`run` 和 `package` 会同步 Cargo 依赖、构建及发布工作流的四平台校验值和当前开发文档。首次同步需要连接 GitHub 和 crates.io。脚本不会自动降级，CI 始终使用仓库锁定的版本。

`./scripts/build-ffmpeg` 下载并校验 FFmpeg 9.1 源码，在本地构建启用系统 zlib 的 Release 版 FFmpeg 和 ffprobe。仅做界面检查或运行界面测试时可以跳过此步。

## 平台主题

首次构建需要 Git 并能访问 GitHub。NSH 根据 [nsh.json](../nsh.json) 和 [nsh.lock](../nsh.lock) 安装 shadcn-nsh，开发脚本将模块缓存放在工作目录的 `cache/nsh/nshms`。不需要 npm。升级模块时同步更新锁文件和 [许可声明](../licenses)，并运行界面测试。

[ui/theme.ts](../ui/theme.ts) 在应用和测试界面挂载前调用 `selectTheme(nativeTheme())`。平台决定控件样式，`setColorScheme` 独立控制明暗。分集行使用 NSH 的 `Select` 管理弹出菜单和键盘操作，shadcn-nsh 的 `Picker` 显示当前选项。显示文字由当前列表和语言直接计算，虚拟列表回收行时会同步更新。

## 界面语言

桌面界面使用 NSH 的 `nsh/i18n` 和 [locales](../locales) 下的四语词条。新增文案时请同时提供 `zh`、`zh-Hant`、`en` 和 `ja`，保持每种语言的占位符一致。默认跟随系统语言偏好，也可在设置里固定语言。偏好单独存入本地 Turso。离线互动播放器使用生成时选定的语言，跟随系统时采用浏览器的语言偏好。

## 工作目录

`./scripts/dev root` 输出实际使用的工作目录。脚本依次采用以下配置。

1. 环境变量 `DOWNKYI_WORK_ROOT`。
2. 仓库根目录的 `.downkyi-work-root` 文件，内容为一行绝对路径。此文件由 Git 忽略。
3. 默认位置 `$XDG_DATA_HOME/downkyi-dev`。未设置 XDG 数据目录时使用 `$HOME/.local/share/downkyi-dev`。

建议在第一次构建前选定工作目录，为不同检出目录使用各自的工作目录。脚本将 Cargo、NSH、媒体工具、测试和开发数据放在这里。macOS 和 Linux 使用符号链接将 `.nsh` 与 `tests/fixtures/.nsh` 指向生成目录。如果链接指向其他工作目录，脚本会停止并提示检查。Windows 由 NSH 在源码目录创建这两个 Git 忽略的目录。

正式应用的数据目录在 macOS 为 `~/Library/Application Support/DownKyiNative`，Windows 为 `%APPDATA%\DownKyiNative`，Linux 为 `$XDG_CONFIG_HOME/DownKyiNative`（默认 `~/.config/DownKyiNative`）。

| 目录 | 内容 |
| --- | --- |
| `build/cargo`、`build/nsh`、`build/nsh-fixtures` | 编译产物、生成的类型和测试宿主 |
| `build/bundle`、`build/package` | 界面包、应用目录和各平台的 DMG、ZIP 或 tar.gz |
| `cache`、`tools`、`tmp` | 依赖缓存、媒体工具和临时文件 |
| `debug` | 独立的开发数据库、下载输出和日志 |

## 检查与打包

```sh
./scripts/dev check                 # Rust 与 TSX 类型检查
./scripts/dev build                 # 编译 NSH 界面包
./scripts/dev test                  # 运行全部 NSH 界面测试
./scripts/dev test Tasks.test.tsx   # 只运行下载队列测试
./scripts/dev package               # 构建当前平台的应用并校验压缩包
./scripts/dev app                   # 使用隔离数据目录运行打包的应用
```

macOS 打包需要 Python 3.11 或更高版本。脚本在工作目录的独立环境中安装固定版本的 [dmgbuild 依赖](../scripts/dmg-requirements.txt)，可用 `DOWNKYI_PYTHON` 指定解释器。Apple Silicon 和 Intel 分别构建单架构 DMG。脚本只读挂载映像，检查 Finder 布局、`/Applications` 快捷方式、应用签名、主程序和媒体工具的架构。应用使用 ad hoc 签名，未经 Apple 公证。

## 下载诊断

诊断程序使用匿名会话，下载样本限五分钟以内。请将 `<视频地址>` 替换成可访问的公开视频链接。每次运行需要指定尚不存在的输出目录。

```sh
work_dir="$(./scripts/dev root)"
./scripts/dev cargo run -p downkyi-core --example inspect -- '<视频地址>'
./scripts/dev cargo run -p downkyi-core --example download -- '<视频地址>' "$work_dir/debug/media-demo" --exercise-controls
./scripts/dev cargo run -p downkyi-core --example download -- '<视频地址>' "$work_dir/debug/extras-demo" --extras-only
```

### 传输与断点检查

「通用」里的并行任务数控制调度器，重启后生效。「传输」里的单任务连接上限在任务开始或继续时读取。DASH 的音频和视频共享连接与限速额度，DURL 按片段顺序处理。总限速和单任务限速同时生效，保存后会更新正在传输的媒体流。

[网络设置](../crates/downkyi-core/src/network.rs) 统一配置 API、扫码登录、媒体和附件请求。默认由 reqwest 读取代理设置，Linux 使用进程的代理环境变量。直连模式禁用自动代理。自定义模式需要 HTTP、HTTPS、SOCKS5 或 SOCKS5H 协议、主机和端口，不接受账号、密码、路径、查询参数或片段。测试连接使用独立的匿名客户端，向 Bilibili 的 nav 接口发送 HTTPS 请求，超时为 10 秒。保存设置会替换客户端，已发出的请求和已生成的二维码保留原连接。更新服务由 NSH 单独管理。

[任务进度](../ui/state.ts) 在队列活动时每 500 毫秒向 Rust 传入列表版本和下载中的任务 ID。进度、速度和临时状态单独更新。持久化任务状态后，核心在同一把写锁下更新版本。版本变化时重新获取未完成任务和当前页，过期结果不能覆盖新快照。队列空闲时取消进度计时器。

从 v0.8.0 首次启动新版时，[本地 Turso](../crates/downkyi-core/src/storage.rs) 会在事务中按每批 64 条重建查询字段和索引，将数据库升级到版本 2。开发时先备份已关闭应用的数据目录，回退旧程序需恢复旧库。之后常规启动只读取未完成任务，另行处理上次异常退出时未清理的暂存目录。下载记录每页 100 条，按整库匹配搜索和状态，组计数和整组命令不受当前页与筛选限制。

[重复检测](../crates/downkyi-core/src/engine/matching.rs) 依据 CID、输出内容、适用的音轨与附件选项、画质和编码。在流尚未解析时，未指定的画质或编码可匹配任意值。仅在实际输出文件均存在且非空时视作已下载。入队前按最终选中的流再次核对。强制重新下载只允许另存已完成的内容，不能绕过正在排队、传输、暂停或失败的任务。移除历史记录会保留成品，也会移除该条记录提供的查重依据。

[调度器](../crates/downkyi-core/src/engine/queue.rs) 由固定数量的工作协程按等待顺序领取任务。优先下载只修改等待项的持久化顺序。NSH 通知默认关闭，用户主动开启时申请授权。同一进程内每次成功写入完成状态才递增计数，1.5 秒内的完成事件合并为一条无文件名的通知。

检查续传时可先对大文件限速，暂停后重新启动应用，继续任务并核对最终文件。测试源应覆盖支持 Range 的服务器、没有强 ETag 的响应、忽略 Range 的响应和备用地址。没有强 ETag 时要重新比对已保存的内容，服务器忽略 Range 时会从头开始。合并前检查字节数，暂停后速度和预计剩余时间应消失。

## 个人内容库和账号

- [library.rs](../crates/downkyi-core/src/library.rs) 识别空间和收藏夹链接，读取各类列表并规范化视频、分 P 和剧集地址。观看历史使用接口返回的游标，过滤非视频项后仍可继续翻页。
- [ui/library.tsx](../ui/library.tsx) 只在内存中保留当前页和跨页选中的条目。全选仅修改当前页的可见结果。切换来源或账号时清空选择并丢弃过期请求。批量选集和多链接粘贴复用下载表单，按 CID 去重。
- [credentials.rs](../crates/downkyi-core/src/credentials.rs) 调用 macOS 钥匙串、Windows 凭据管理器或 Linux Secret Service。Turso 中的登录设置只保存随机凭据标识和保存状态。Linux 需要可用的桌面密钥环和会话 D-Bus 才能跨启动保留登录。
- `./scripts/dev test Library.test.tsx` 使用隔离数据目录和模拟列表，覆盖分页、账号切换、过期、受限重试、批量选集和键盘导航。验证真实账号时，可用 `./scripts/dev app` 打开打包应用，使用工作目录下独立的 `debug/package-data`。登录后重启，确认能访问私人收藏夹，再退出账号并重启确认登录已清除。不要把 Cookie 写入用例或日志。

## 文件管理与本地媒体

- [命名与 NFO](../crates/downkyi-core/src/naming.rs) 在分配输出路径前展开模板，预览使用相同规则。相对目录最多五层，用 `/` 分隔。支持 `{author}`、`{date}`、`{title}`、`{episode}`、`{index}`、`{quality}`、`{codec}`、`{bv}` 和 `{av}`。发布日期采用 UTC+8，缺少的值显示为 `-`。模板为空时保留标题文件夹偏好和原有命名。目录名和文件名逐段清理，不能通过字段值添加路径层级。
- 下载计划确定实际画质后固定输出路径。普通视频的同名 NFO 使用 `movie`，多分 P 和剧集使用 `episodedetails`，互动视频在离线目录保存 `movie.nfo`。NFO 参与 Turso 路径占用、校验和中断恢复。仅选择 NFO 时无需请求媒体流。
- [媒体工具](../crates/downkyi-core/src/media/toolbox.rs) 使用内置 FFmpeg 和 ffprobe，仅接受本地媒体。分离取首条非封面视频轨和首条音轨。合并取两个输入各自的首条对应轨道。换封装复制首条视频轨和所有音轨。容器必须支持原始编码。文件校验通过后以硬链接发布，需选择支持硬链接的目标文件系统。分离的一对文件共用重名编号。
- [诊断事件](../crates/downkyi-core/src/diagnostics.rs) 在内存中保留最近 200 条。仅记录时间、固定操作名、结果类别和可选数字错误码。导出时附加版本、系统、架构、传输数值及各状态任务数。禁止把原始错误、HTTP 请求、账号、路径和任务对象传入 JSON。应用不会自动上传报告。
- `./scripts/dev test Files.test.tsx` 验证模板、元数据单独下载、编号转换及工具箱状态。验证媒体操作时用本地样本，确认取消清理临时输出、重复导出保留旧文件、缺失轨道时能重试。

## 代码结构

- [crates/downkyi-core](../crates/downkyi-core) 负责内容解析、下载调度、分段校验、媒体处理和持久化。
- [src/lib.rs](../src/lib.rs) 将 Rust 服务和平台能力提供给 NSH。
- [App.tsx](../App.tsx) 与 [ui](../ui) 负责界面、交互和主题。控件约定见 [DESIGN.md](../DESIGN.md)。

## 持续集成与发布

[Build desktop](../.github/workflows/build.yml) 在 Apple Silicon、Intel Mac、Windows x64 和 Linux x64 上分别检查 Rust 与 TypeScript 并构建界面。NSH 无界面测试在 Apple Silicon 上模拟 macOS、Windows 和 Linux 的交互。推送到 `main` 和手动运行还会在四个平台上分别从源码构建媒体工具、打包并启动包内的应用，验证本地数据库初始化和视频读写。各平台独立缓存 Cargo 和媒体工具。Artifacts 保留 14 天。

- Intel Mac 构建 FFmpeg 需要新版 NASM。
- Linux 使用 Ubuntu 24.04，依赖 GTK 4、Clang、NASM、zlib 和 `libdbus-1-dev`，启动检查使用 Xvfb。
- Windows 使用 MSVC 编译应用，Git Bash 执行项目脚本，MSYS2 UCRT64 编译静态链接的媒体工具。打包需要 Python 3。
- 设置 `DOWNKYI_SMOKE_TEST=1` 后运行 `./scripts/dev package` 可重复解压启动检查。具体依赖和命令见工作流。

发布步骤如下。

1. 让 `nsh.json` 和 Cargo 清单中的应用版本保持一致，在 `docs/releases/v版本号.md` 中写好发布说明。界面有变化时，更新 README 的截图。
2. 推送到 `main`，等待本次提交的 **Build desktop** 全部成功。
3. 在 [Publish desktop](https://github.com/hinextxx/downkyi/actions/workflows/release.yml) 选择 `main`，点击 **Run workflow**，输入带 `v` 的新版本号。工作流只接受当前提交的成功推送构建，核对四个包的 SHA-256、应用版本和 FFmpeg 源码校验值后创建标签和 Release。

## 应用更新与签名

[客户端](../ui/updates.ts) 使用 [NSH 更新服务](https://github.com/longbridge/nsh/blob/v0.12.0/website/modules/nsh-updater.md)。正式包从 `nsh.json` 的 `updater.github` 获取最新正式版的 `latest.json` 和 `latest.json.sig`，用内置公钥验证清单，再按平台和架构下载。开发模式不执行更新。v0.3.0 是首个支持应用内更新的版本。

[更新适配层](../src/updates.rs) 通过 NSH 的 `set_update_presenter` 接收需要用户确认的更新。[更新对话框](../ui/update-dialog.tsx) 在主窗口居中显示，复用 NSH 的跳过版本与自动安装偏好。升级 NSH 时需要复核这个 Rust 接口和真实安装包的交互。

### 发布密钥

原仓库使用 GitHub Actions 仓库 Secret `NSH_UPDATE_SECRET`。它只在发布工作流的签名步骤中传入。应用内只保存公钥。常规发版沿用原密钥，无需重新生成。请单独保管私钥备份，避免在日志、构建产物或仓库中留下私钥。密钥缺失或与应用公钥不匹配时，发布会停止。

自行分发的分支应改用自己的仓库和密钥。在仓库以外运行 `nsh keygen update`，把 `update.pub` 的内容填入 `updater.publicKey`，把 `update.secret` 的内容存入分支仓库的 Actions Secret。更换已发布的密钥前，需要用旧密钥签发带新公钥的过渡版本。如果维护者遗失旧私钥，用户需手动安装可信版本。更新清单签名与 macOS Developer ID 签名、公证以及 Windows 代码签名相互独立。

### 发布产物

- [验证脚本](../scripts/verify-release.py) 从只读挂载的正式 DMG 归档最终签名的 `.app`。Windows ZIP 和 Linux tar.gz 复用通过启动检查的包，另存带版本号的副本供 NSH 使用。四个原下载地址保留，所有更新包均包含 FFmpeg 和 ffprobe。
- [更新脚本](../scripts/desktop-updates.py) 校验上一正式版的四个归档，再运行 `nsh update-manifest --previous`。v0.3.0 首次提供完整更新包，此后从上一正式版生成四份差分补丁。清单中的链接固定到具体版本，生成后再检查平台、文件大小和 SHA-256。更新 NSH 时同步修改构建与发布两个工作流的版本和 CLI 校验值。
- 保留上一版带版本号的完整归档。缺少基准归档时停止发布，避免悄悄漏发差分包。客户端跨版本更新、安装文件有变化或补丁校验失败时，由 NSH 自动回退到完整更新包。
- 应用内更新说明默认使用中文，取自「下载与安装」前的变更内容。可在同一目录提供 `vX.Y.Z.zh-Hant.md`、`vX.Y.Z.en.md` 和 `vX.Y.Z.ja.md`，仅写本次变更。每条变更之间空一行，发布脚本在签名前从 1 开始编号。客户端按界面语言获取说明。
