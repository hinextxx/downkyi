<p align="center">
  <img src="docs/images/mark.svg" width="84" alt="">
</p>
<h1 align="center">DownKyi Native</h1>
<p align="center">哔哩哔哩桌面下载工具。一次选好整剧画质和编码，也能逐集调整。</p>

<p align="center">
  <a href="https://github.com/hinextxx/downkyi/actions/workflows/build.yml"><img alt="桌面构建状态" src="https://github.com/hinextxx/downkyi/actions/workflows/build.yml/badge.svg?branch=main"></a>
  <a href="https://github.com/hinextxx/downkyi/actions/workflows/build.yml"><img alt="macOS · Windows · Linux" src="https://img.shields.io/badge/macOS-Windows%20%7C%20Linux-2563ae"></a>
  <a href="https://github.com/longbridge/nsh"><img alt="Rust + NSH" src="https://img.shields.io/badge/Rust-NSH-087e8b?logo=rust"></a>
  <a href="LICENSE"><img alt="GPL-3.0-only" src="https://img.shields.io/badge/license-GPL--3.0--only-525b70"></a>
</p>

<p align="center">
  <strong><a href="https://github.com/hinextxx/downkyi/releases/latest">下载正式版 ↓</a></strong>
  &nbsp;·&nbsp; <a href="https://github.com/hinextxx/downkyi/actions/workflows/build.yml">多平台构建</a>
  &nbsp;·&nbsp; <a href="https://github.com/hinextxx/downkyi/releases">版本记录</a>
  &nbsp;·&nbsp; <a href="docs/development.md">开发指南</a>
  &nbsp;·&nbsp; <a href="https://github.com/hinextxx/downkyi/issues">反馈问题</a>
</p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/episodes-dark.png">
  <img src="docs/images/episodes-light.png" width="100%" alt="新建下载页面，六集示例视频统一选择 1080P 和 HEVC，并勾选封面与字幕">
</picture>

## 功能亮点

- **轻量高性能的原生界面**　基于 [NSH](https://github.com/longbridge/nsh) 的系统原生控件按需刷新下载进度，减少 CPU 和内存占用，让批量下载时的操作依然流畅。
- **从内容库批量下载**　登录后可浏览收藏夹、稍后再看、历史记录和追番追剧。也可以在「新建下载」粘贴 UP 主空间或收藏夹链接，筛选本页内容并批量选集。
- **整剧统一，单集可调**　粘贴视频、番剧或课程链接，也可输入 BV 号或 av 号。选集时直接选择画质和 AVC、HEVC、AV1 编码。「整剧全集」只显示所选分集共同支持的选项。刷新同一链接会保留已勾选的分集和仍可用的画质、编码。
- **记住下载偏好**　预设画质、编码、动态范围和音质，选择字幕语言、常规或 AI 字幕优先，以及 XML、ASS 或两种弹幕格式。解析后可单独调整本批任务。
- **自适应下载与限速**　DASH 音视频可同时下载，共用单任务连接上限。根据传输速度调整连接数和分片大小，在列表中查看合计速度和预计剩余时间。支持总限速和单任务限速。
- **批量管理与断点续传**　按来源分组，按标题、BV／av 号或任务状态查找。可以单独暂停、继续和重试，也可以一次重试所有失败项。
- **离线播放互动视频**　一次下载各条剧情分支，相同片段只保存一份。用浏览器打开视频文件夹中的 `index.html` 即可选择剧情，播放时请保留同目录的 `videos` 文件夹。
- **按标题整理文件**　同一部作品的分集默认存入同一个文件夹。共 8 集时从 `1` 开始，15 集时从 `01` 开始。遇到重名文件会追加编号，保留原文件。
- **按需保存音视频和附件**　支持 DASH 和 DURL。单独保存音频时保留原编码，还可选 JPEG 封面、SRT 字幕、XML 和 ASS 弹幕。封面可嵌入 MP4。
- **自适应桌面主题**　[shadcn-nsh](https://github.com/aningdev/shadcn-nsh) 根据平台调整按钮、输入框和选择控件。macOS 使用 Apple，Windows 使用 WinUI，Linux 使用 NSH Gallery。可选浅色、深色或跟随系统。
- **本地存储**　任务和设置保存在本地嵌入式 [Turso](https://github.com/tursodatabase/turso) 数据库。登录凭据由 macOS 钥匙串、Windows 凭据管理器或 Linux Secret Service 保存。
- **多语言界面**　默认跟随系统，也可在设置里选择简体中文、英语或日语，切换后立即生效。
- **应用内更新**　从 v0.3.0 起，支持检查新版和退出时安装。优先下载相邻版本的增量补丁，校验失败时自动改用完整更新包。

| 下载任务 · 深色 | 下载设置 · 浅色 |
| :---: | :---: |
| [![按来源分组的下载进度和单集操作](docs/images/tasks-dark.png)](docs/images/tasks-dark.png) | [![设置下载目录、并发数、封面和画质策略](docs/images/settings-light.png)](docs/images/settings-light.png) |
| 历史记录 · 浅色 | 批量选集 · 深色 |
| [![从观看历史中筛选视频](docs/images/library-light.png)](docs/images/library-light.png) | [![为所选视频设置画质与编码](docs/images/selection-dark.png)](docs/images/selection-dark.png) |

<sub>截图来自 macOS 实际运行界面，片名、地址和下载进度使用示例数据。点击图片查看原图。</sub>

## 安装与使用

按系统和处理器选择下方的[最新正式版](https://github.com/hinextxx/downkyi/releases/latest)。所有安装包均内置 FFmpeg 和 ffprobe。

| 平台 | 下载 | 使用方法 |
| --- | --- | --- |
| macOS 14+ · Apple Silicon（M 系列） | [DownKyi-macos-arm64.dmg](https://github.com/hinextxx/downkyi/releases/latest/download/DownKyi-macos-arm64.dmg) | 打开 DMG，把左侧的 DownKyi 拖到右侧的「应用程序」，再推出磁盘映像 |
| macOS 14+ · Intel（x86_64） | [DownKyi-macos-x86_64.dmg](https://github.com/hinextxx/downkyi/releases/latest/download/DownKyi-macos-x86_64.dmg) | 同上 |
| Windows · x64 | [DownKyi-windows-x86_64.zip](https://github.com/hinextxx/downkyi/releases/latest/download/DownKyi-windows-x86_64.zip) | 完整解压，保留同目录资源，运行 `DownKyi.exe` |
| Linux · x64 | [DownKyi-linux-x86_64.tar.gz](https://github.com/hinextxx/downkyi/releases/latest/download/DownKyi-linux-x86_64.tar.gz) | 在 Ubuntu 24.04 桌面环境解压，运行 `./DownKyi/DownKyi`，需 GTK 4 |

打开「新建下载」，粘贴链接并点击「解析内容」。选择分集、画质、格式和要保存的内容，点击「加入下载任务」。在「下载任务」中查看进度或打开文件夹。

从「我的」下载时，先登录 Bilibili，打开列表，勾选视频后点击「选择分集和画质」。筛选和全选只作用于当前页，翻页会清空勾选。选择历史记录中的单条视频时，会优先勾选看过的分 P 或剧集。

在「设置 → 下载偏好」中保存后，下次解析新链接会使用这些选项。在「设置 → 传输」中可调整每个任务的连接上限，默认 8，选 1 时音视频依次下载。带宽限制以 KiB/s 为单位，填 0 表示不限速。保存后，新的限速立即应用到正在下载的音视频。

### 检查更新

v0.2.0 及更早版本的用户需要手动安装一次 v0.3.0 或更高版本。首次安装请选上表中的文件。保留解压后的完整应用目录，将它放在当前用户可写的位置。

在应用菜单或「设置 → 通用 → 关于 DownKyi」中选择「检查更新…」。启动时默认自动检查，可取消勾选「启动时自动检查更新」并保存设置。遇到下载或合并任务时，启动检查会等到任务结束或暂停。可在更新窗口选择退出时安装，下次打开即为新版。

> [!IMPORTANT]
> macOS 版本使用 ad hoc 签名，未经 Apple 公证。Windows 版本未签名。系统可能阻止首次打开。正式版可对照同一版本的 `SHA256SUMS` 校验文件。

如果首次登录时系统凭据库不可用，应用会提示本次登录仅在当前运行期间有效。若凭据库已锁定，请解锁后在「Bilibili 账号」中重新验证。部分公开链接也可能需要登录或稍后重试。

仅下载你有权获取的内容。画质、音轨和字幕取决于来源与账号权限。互动视频的播放还取决于浏览器支持的编码，建议优先选 AVC。如果某集的画质失效，可以在「下载任务」中确认改用最高可用画质，也可以在设置中开启自动切换。

## 从源码运行

以下以 macOS 为例，需要 Xcode Command Line Tools、支持 Rust 2024 edition 的稳定工具链和 [NSH 0.11.1](https://github.com/longbridge/nsh/releases/tag/v0.11.1)。

```sh
git clone https://github.com/hinextxx/downkyi.git
cd downkyi
./scripts/dev check
./scripts/build-ffmpeg
./scripts/dev run
```

[开发指南](docs/development.md) 介绍工作目录、界面测试、构建、打包和发布流程。反馈问题时请附上系统版本和复现步骤，隐去个人目录、Cookie 和登录信息。

## Star History

[![Star History Chart](https://api.star-history.com/chart?repos=hinextxx/downkyi&type=date)](https://star-history.com/#hinextxx/downkyi&type=date)

<sub><a href="https://github.com/hinextxx/downkyi/stargazers">在 GitHub 查看 Star 列表</a></sub>

## 致谢与许可

DownKyi Native 使用 Rust 和 [NSH](https://github.com/longbridge/nsh) 重写，参考了 [DownKyiCore](https://github.com/crazysmile-PhD/downkyicore) 的协议处理和下载行为，互动视频离线播放页改编自该项目。感谢哔哩下载姬、DownKyiCore 及其贡献者。当前[参考版本](https://github.com/crazysmile-PhD/downkyicore/commit/b89d4a21fac7c489c902253c9d46a81829190683)中的工具箱、个人收藏与历史记录尚未移植。

项目按 [GPL-3.0-only](LICENSE) 许可发布。依赖、媒体工具及上游归属见[第三方声明](THIRD-PARTY-NOTICES.md)。
