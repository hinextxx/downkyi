# DownKyi Native 开发指南

[返回项目首页](../README.md)

## 从源码运行

macOS 开发需要 Xcode Command Line Tools、支持 Rust 2024 edition 的稳定工具链和 [NSH 0.9.0](https://github.com/longbridge/nsh/releases/tag/v0.9.0)。请确保 `nsh` 在 `PATH` 中，版本与 [Cargo.toml](../Cargo.toml) 的 `nsh-core` 一致。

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

建议在第一次构建前选定工作目录，为不同检出目录使用各自的工作目录。脚本将 Cargo、NSH、媒体工具、测试和开发数据放在这里。源码中的 `.nsh` 与 `tests/fixtures/.nsh` 是指向生成目录的本地符号链接。如果链接指向其他工作目录，脚本会停止并提示检查。

| 目录 | 内容 |
| --- | --- |
| `build/cargo`、`build/nsh`、`build/nsh-fixtures` | 编译产物、生成的类型和测试宿主 |
| `build/bundle`、`build/package` | 界面包、macOS 应用和 ZIP |
| `cache`、`tools`、`tmp` | 依赖缓存、媒体工具和临时文件 |
| `debug` | 独立的开发数据库、下载输出和日志 |

## 检查与打包

```sh
./scripts/dev check                 # Rust 与 TSX 类型检查
./scripts/dev build                 # 编译 NSH 界面包
./scripts/dev test                  # 运行全部 NSH 界面测试
./scripts/dev test Tasks.test.tsx   # 只运行下载队列测试
./scripts/dev package               # 构建 macOS 应用并校验 ZIP
./scripts/dev app                   # 使用隔离数据目录运行打包的应用
```

macOS 包内含 FFmpeg、ffprobe 和许可文件。打包脚本使用本地 ad hoc 签名，并在解包后验证签名和工具可执行性。打包时会检查主程序、FFmpeg 和 ffprobe 的 macOS 部署目标是否与应用清单一致。生成的 ZIP 未经 Apple 公证。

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

[Build macOS](../.github/workflows/macos.yml) 在面向 `main` 的 PR 上检查 Rust 与 TypeScript、构建界面并运行 NSH 界面测试。推送到 `main` 和手动运行还会构建 Apple Silicon 应用，验证 ZIP 并上传到 Artifacts，保留 14 天。CI 缓存 Cargo 依赖和编译产物，媒体工具缓存随 [FFmpeg 构建脚本](../scripts/build-ffmpeg) 变化。

发布步骤如下。

1. 让 `nsh.json` 和 Cargo 清单中的应用版本保持一致，在 `docs/releases/v版本号.md` 中写好发布说明。更新 README 的截图和 Star 快照。
2. 推送到 `main`，等待本次提交的 **Build macOS** 成功。
3. 在 [Publish macOS](https://github.com/hinextxx/downkyi/actions/workflows/release.yml) 选择 `main`，点击 **Run workflow**，输入带 `v` 的版本号。工作流只接受当前提交通过检查的推送构建，核对 ZIP、应用版本和 FFmpeg 源码校验值后创建标签和 Release。

### 更新 Star 走势图

在仓库根目录，使用已登录且能访问仓库的 GitHub CLI 和 Python 3 运行 `python3 scripts/star-history.py`。脚本读取当前仍标星的用户的标星时间，按 UTC 日期累计，只把日期和数量写入 [SVG](images/star-history.svg)。取消标星的历史不会计入。更新后随文档一并提交即可。
