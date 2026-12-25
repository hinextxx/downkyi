# DownKyi Native 开发指南

[返回项目首页](../README.md)

## 从源码运行

macOS 开发需要 Xcode Command Line Tools、支持 Rust 2024 edition 的稳定工具链和 [NSH 0.11.0](https://github.com/longbridge/nsh/releases/tag/v0.11.0)。请确保 `nsh` 在 `PATH` 中，版本与 [Cargo.toml](../Cargo.toml) 的 `nsh-core` 一致。

```sh
git clone https://github.com/hinextxx/downkyi.git
cd downkyi
./scripts/dev root
./scripts/dev check
./scripts/build-ffmpeg
./scripts/dev run
```

`./scripts/build-ffmpeg` 下载并校验 FFmpeg 9.1 源码，在本地构建启用系统 zlib 的 Release 版 FFmpeg 和 ffprobe。仅做界面检查或运行界面测试时可以跳过此步。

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

## 代码结构

- [crates/downkyi-core](../crates/downkyi-core) 负责内容解析、下载调度、分段校验、媒体处理和持久化。
- [src/lib.rs](../src/lib.rs) 将 Rust 服务和平台能力提供给 NSH。
- [App.tsx](../App.tsx) 与 [ui](../ui) 负责界面、交互和主题。控件约定见 [DESIGN.md](../DESIGN.md)。

## 持续集成与发布

[Build desktop](../.github/workflows/build.yml) 在 Apple Silicon、Intel Mac、Windows x64 和 Linux x64 上分别检查 Rust 与 TypeScript 并构建界面。现有 NSH 无界面测试均模拟 macOS，在 Apple Silicon 上运行一次。推送到 `main` 和手动运行还会在四个平台上分别从源码构建媒体工具、打包并启动包内的应用，验证本地数据库初始化和视频读写。各平台独立缓存 Cargo 和媒体工具。Artifacts 保留 14 天。

- Intel Mac 构建 FFmpeg 需要新版 NASM。
- Linux 使用 Ubuntu 24.04，依赖 GTK 4、Clang、NASM 和 zlib，启动检查使用 Xvfb。
- Windows 使用 MSVC 编译应用，Git Bash 执行项目脚本，MSYS2 UCRT64 编译静态链接的媒体工具。打包需要 Python 3。
- 设置 `DOWNKYI_SMOKE_TEST=1` 后运行 `./scripts/dev package` 可重复解压启动检查。具体依赖和命令见工作流。

发布步骤如下。

1. 让 `nsh.json` 和 Cargo 清单中的应用版本保持一致，在 `docs/releases/v版本号.md` 中写好发布说明。界面有变化时，更新 README 的截图。
2. 推送到 `main`，等待本次提交的 **Build desktop** 全部成功。
3. 在 [Publish desktop](https://github.com/hinextxx/downkyi/actions/workflows/release.yml) 选择 `main`，点击 **Run workflow**，输入带 `v` 的新版本号。工作流只接受当前提交的成功推送构建，核对四个包的 SHA-256、应用版本和 FFmpeg 源码校验值后创建标签和 Release。
