<p align="center"><strong>简体中文</strong> &nbsp;·&nbsp; <a href="README.en.md">English</a> &nbsp;·&nbsp; <a href="README.ja.md">日本語</a></p>
<p align="center"><img src="docs/images/mark.svg" width="80" alt=""></p>
<h1 align="center">DownKyi Native</h1>
<p align="center"><strong>轻量、高性能的跨平台哔哩哔哩下载工具</strong><br>基于 Rust 与 NSH 构建。粘贴链接或从内容库批量选集，按需保存视频、音频、字幕和弹幕。</p>

<p align="center">
  <a href="https://github.com/hinextxx/downkyi/releases/latest"><img alt="最新正式版" src="https://img.shields.io/github/v/release/hinextxx/downkyi?color=1674ce"></a>
  <a href="https://github.com/hinextxx/downkyi/releases"><img alt="发布附件累计下载次数" src="https://img.shields.io/github/downloads/hinextxx/downkyi/total?color=087e8b"></a>
  <a href="https://github.com/hinextxx/downkyi/actions/workflows/build.yml"><img alt="桌面构建状态" src="https://github.com/hinextxx/downkyi/actions/workflows/build.yml/badge.svg?branch=main"></a>
  <a href="#installation"><img alt="macOS · Windows · Linux" src="https://img.shields.io/badge/macOS-Windows%20%7C%20Linux-445774"></a>
  <a href="https://github.com/longbridge/nsh"><img alt="Rust + NSH" src="https://img.shields.io/badge/Rust-NSH-087e8b?logo=rust"></a>
  <a href="LICENSE"><img alt="GPL-3.0-only" src="https://img.shields.io/badge/license-GPL--3.0--only-525b70"></a>
</p>

<p align="center">
  <strong><a href="https://github.com/hinextxx/downkyi/releases/latest">下载正式版 ↓</a></strong>
  &nbsp;·&nbsp; <a href="#gallery">界面预览</a>
  &nbsp;·&nbsp; <a href="#installation">安装指南</a>
  &nbsp;·&nbsp; <a href="https://github.com/hinextxx/downkyi/releases">版本记录</a>
  &nbsp;·&nbsp; <a href="docs/development.md">开发指南</a>
  &nbsp;·&nbsp; <a href="https://github.com/hinextxx/downkyi/issues">反馈问题</a>
</p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/zh/tasks-dark.png">
  <img src="docs/images/zh/tasks-light.png" width="100%" alt="下载任务按作品分组，显示六个分集的进度、速度、剩余时间和单集操作">
</picture>

## 功能亮点

| 功能 | 你可以做什么 |
| --- | --- |
| **原生桌面体验** | 基于 [NSH](https://github.com/longbridge/nsh) 原生控件构建，按需刷新进度，减少批量下载时的界面开销。 |
| **个人内容库** | 登录后从收藏夹、稍后再看、历史记录和追番追剧中选择视频。也可直接粘贴 UP 主空间或收藏夹链接。 |
| **批量选集** | 分行粘贴多个链接或编号，或在同一内容库列表中跨页勾选。整剧统一设置画质和 AVC、HEVC 或 AV1 编码，也可逐集调整。 |
| **一键补集** | 对照下载记录和本地文件，跳过已有任务，选出新集和文件丢失的分集。重新下载已完成的内容会保留原文件。 |
| **传输与队列** | 自适应多连接下载，支持断点续传、总限速和单任务限速。对整组或所选任务执行暂停、开始、重试、移除，也可将等待中的任务移到队首。 |
| **下载记录** | 历史记录按页加载，可搜索全部任务。在「设置 → 通用」中开启下载完成通知，短时间内完成的任务会合并提醒。 |
| **音视频与附件** | 支持 DASH 和 DURL，可单独保存音频、将封面嵌入 MP4，或保存 SRT 字幕与 XML、ASS 弹幕。互动视频可离线选择剧情分支。 |
| **自动整理** | 按标题分文件夹，或自定义目录和文件名。集数按总集数补零，重名自动编号。可将 NFO 元数据与视频一起保存或单独下载。 |
| **本地工具箱** | 查看媒体信息、提取音轨、分离或合并音视频、转换 MP4 和 MKV 封装，也可以离线互转 BV、AV 号。 |
| **网络代理** | 在「设置 → 传输」中选择跟随系统、直连或自定义代理。支持 HTTP、HTTPS、SOCKS5 和 SOCKS5H，可先测试连接再保存。 |
| **主题与语言** | 控件适配 macOS、Windows 和 Linux。选择浅色、深色或跟随系统，随时切换简体中文、繁體中文、英语和日语。 |
| **工具与更新** | 安装包自带 FFmpeg 和 ffprobe。应用会验证更新签名，优先下载增量补丁，可在退出时安装。 |

<a name="gallery"></a>

## 界面预览

以下是 macOS 实际运行界面，片名、账号和下载进度均使用示例数据。点击图片查看原图。

<table>
  <tr>
    <td width="50%" align="center"><strong>新建下载 · 整剧画质与编码</strong><br>
      <a href="docs/images/zh/episodes-light.png"><img src="docs/images/zh/episodes-light.png" width="100%" alt="新建下载 · 整剧画质与编码"></a>
    </td>
    <td width="50%" align="center"><strong>批量选集 · 一次设置多个视频</strong><br>
      <a href="docs/images/zh/selection-dark.png"><img src="docs/images/zh/selection-dark.png" width="100%" alt="批量选集 · 一次设置多个视频"></a>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center"><strong>收藏夹 · 浏览自己创建和收藏的列表</strong><br>
      <a href="docs/images/zh/favorites-light.png"><img src="docs/images/zh/favorites-light.png" width="100%" alt="收藏夹 · 浏览自己创建和收藏的列表"></a>
    </td>
    <td width="50%" align="center"><strong>历史记录 · 按观看进度选片</strong><br>
      <a href="docs/images/zh/history-dark.png"><img src="docs/images/zh/history-dark.png" width="100%" alt="历史记录 · 按观看进度选片"></a>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center"><strong>稍后再看 · 勾选本页视频</strong><br>
      <a href="docs/images/zh/later-light.png"><img src="docs/images/zh/later-light.png" width="100%" alt="稍后再看 · 勾选本页视频"></a>
    </td>
    <td width="50%" align="center"><strong>追番追剧 · 查看更新集数</strong><br>
      <a href="docs/images/zh/anime-dark.png"><img src="docs/images/zh/anime-dark.png" width="100%" alt="追番追剧 · 查看更新集数"></a>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center"><strong>文件命名 · 按 UP 主和剧集整理</strong><br>
      <a href="docs/images/zh/naming-light.png"><img src="docs/images/zh/naming-light.png" width="100%" alt="文件命名 · 按 UP 主和剧集整理"></a>
    </td>
    <td width="50%" align="center"><strong>工具箱 · 合并本地音视频</strong><br>
      <a href="docs/images/zh/toolbox-dark.png"><img src="docs/images/zh/toolbox-dark.png" width="100%" alt="工具箱 · 合并本地音视频"></a>
    </td>
  </tr>
</table>

<details>
<summary><strong>查看更多截图 · UP 主空间、登录、设置、工具箱、自动更新与互动视频</strong></summary>

<table>
  <tr>
    <td width="50%" align="center"><strong>UP 主空间 · 浏览投稿</strong><br>
      <a href="docs/images/zh/space-light.png"><img src="docs/images/zh/space-light.png" width="100%" alt="UP 主空间 · 浏览投稿"></a>
    </td>
    <td width="50%" align="center"><strong>Bilibili 账号 · 扫码或 Cookie 登录</strong><br>
      <a href="docs/images/zh/account-light.png"><img src="docs/images/zh/account-light.png" width="100%" alt="Bilibili 账号 · 扫码或 Cookie 登录"></a>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center"><strong>下载偏好 · 画质、编码与附件</strong><br>
      <a href="docs/images/zh/defaults-dark.png"><img src="docs/images/zh/defaults-dark.png" width="100%" alt="下载偏好 · 画质、编码与附件"></a>
    </td>
    <td width="50%" align="center"><strong>传输 · 代理、连接数与限速</strong><br>
      <a href="docs/images/zh/network-light.png"><img src="docs/images/zh/network-light.png" width="100%" alt="传输 · 代理、连接数与限速"></a>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center"><strong>通用 · 外观、语言与保存目录</strong><br>
      <a href="docs/images/zh/general-light.png"><img src="docs/images/zh/general-light.png" width="100%" alt="通用 · 外观、语言与保存目录"></a>
    </td>
    <td width="50%" align="center"><strong>应用内更新 · 查看新版说明</strong><br>
      <a href="docs/images/zh/update-dark.png"><img src="docs/images/zh/update-dark.png" width="100%" alt="应用内更新 · 查看新版说明"></a>
    </td>
  </tr>
</table>

<p align="center"><strong>互动视频 · 在浏览器里离线选择剧情</strong><br>
  <a href="docs/images/zh/player-dark.png"><img src="docs/images/zh/player-dark.png" width="84%" alt="互动视频 · 在浏览器里离线选择剧情"></a>
</p>

<sub>更新弹窗为 v0.7.1 的界面预览。安装新版后，下次发现更新时即可看到居中布局。离线播放页使用原创示例短片。</sub>

</details>

<a name="installation"></a>

## 下载与安装

按系统和处理器选择[最新正式版](https://github.com/hinextxx/downkyi/releases/latest)。首次安装只需下载下表中的一个文件，无需另装 FFmpeg。

| 平台 | 安装包 | 安装方式 |
| --- | --- | --- |
| macOS 14+ · Apple Silicon | [DMG · ARM64](https://github.com/hinextxx/downkyi/releases/latest/download/DownKyi-macos-arm64.dmg) | 打开 DMG，将 DownKyi 拖到右侧的「应用程序」文件夹，再推出磁盘映像。 |
| macOS 14+ · Intel | [DMG · x86_64](https://github.com/hinextxx/downkyi/releases/latest/download/DownKyi-macos-x86_64.dmg) | 打开 DMG，将 DownKyi 拖到「应用程序」文件夹。 |
| Windows · x64 | [ZIP](https://github.com/hinextxx/downkyi/releases/latest/download/DownKyi-windows-x86_64.zip) | 完整解压，保留同目录资源，运行 `DownKyi.exe`。 |
| Linux · x64 | [TAR.GZ](https://github.com/hinextxx/downkyi/releases/latest/download/DownKyi-linux-x86_64.tar.gz) | 在 Ubuntu 24.04 桌面环境解压，运行 `./DownKyi/DownKyi`。需要 GTK 4。 |

> [!IMPORTANT]
> macOS 版使用 ad hoc 签名，未经 Apple 公证。Windows 版未签名。系统可能阻止首次打开。可在同一版本的发布页下载 `SHA256SUMS` 核对文件。

## 快速上手

1. 打开「新建下载」，粘贴视频、番剧或课程链接，也可输入 BV 号或 av 号，每行一条，点击「解析内容」。已经复制链接时，直接点击「粘贴并解析」。
2. 勾选分集和要保存的内容，或点「一键补集」选中未下载和本地文件丢失的分集。在「整剧全集」中统一选择画质和格式，或单独调整某一集。这里的「格式」指视频编码。
3. 点击底部的加入按钮，例如「加入 6 个下载任务」。在「下载任务」中按 `⌘F`（Windows 和 Linux 用 `Ctrl+F`）搜索任务。下载完成后，点击「定位文件」在系统文件管理器中选中文件。

**从「我的」批量下载**　先在「Bilibili 账号」登录，打开列表，勾选视频后点击「选择分集和画质」。筛选和全选只作用于当前页，翻页保留勾选，切换来源或账号时清空。只选一条历史记录时，会优先勾选上次看过的分 P 或剧集。

### 整理文件与处理媒体

在「设置 → 文件命名」输入 `{author}/{title}/{index} {episode}`，预览会显示 `Nature/Planet Earth/01 Islands.mp4`。保存后对新任务生效。留空沿用原有规则，8 集从 `1` 开始，15 集从 `01` 开始。需要媒体库资料时，勾选「NFO 元数据」。

在「工具箱」选择操作和本地文件。分离、合并和换封装保留原始编码和源文件。若 MP4 不支持当前音视频编码，可尝试 MKV。

代理设置在保存后用于 Bilibili 登录、解析和新下载。自定义地址需包含端口，例如 `http://127.0.0.1:7890`，不支持用户名和密码。要让正在下载的任务使用新配置，请暂停后继续。应用更新由 NSH 单独管理。

排查问题时，在「设置 → 通用」导出诊断日志。本地 JSON 只包含版本、系统类型、传输参数、任务计数和本次运行最近 200 条事件。请在分享前自行检查内容。

### 自动更新

在「设置 → 通用 → 关于 DownKyi」点击「检查更新…」。启动时默认自动检查，遇到下载或合并任务会等到任务结束或暂停。希望自动下载安装时，可在更新窗口勾选对应选项。

从 v0.3.0 起支持应用内更新。相邻版本优先使用增量补丁，补丁不可用时改用完整更新包。选择退出时安装后，下次启动即可使用新版。请将完整应用放在当前用户可写的目录中。更早版本请先手动安装最新正式版。

## 常见问题

<details>
<summary>为什么某些分集没有想要的画质？</summary>

可用画质、音轨和字幕取决于视频来源和账号权限。「整剧全集」只列出所选分集共同支持的选项。可以逐集调整，也可在「设置 → 通用」开启画质失效时自动切换。

</details>

<details>
<summary>如何保存下载偏好或限制带宽？</summary>

在「设置 → 下载偏好」保存画质、编码、音质和附件选项，下次解析新链接时生效。「设置 → 传输」支持总限速和单任务限速，单位为 KiB/s，`0` 表示不限速。保存限速后会立即应用到正在下载的音视频。

</details>

<details>
<summary>手机已确认扫码，为什么仍提示登录回调地址不可信？</summary>

如果你使用的是 v0.6.0 或更早版本，请先更新到 v0.6.1 或更高版本，再生成新的二维码。新版已修复部分游戏分站回调导致的登录失败。如果仍然报错，请在反馈时只提供版本号和错误文字，隐去二维码、回调地址和 Cookie。

</details>

<details>
<summary>为什么重启后需要重新登录？</summary>

系统凭据库不可用时，本次登录只在当前运行期间有效。请先解锁凭据库，Linux 还需要运行 Secret Service。然后回到「Bilibili 账号」验证已保存的登录，必要时重新扫码。

</details>

<details>
<summary>如何离线播放互动视频？</summary>

用浏览器打开作品目录中的 `index.html`，保留旁边的 `videos` 文件夹。剧情分支共用的片段只保存一次。如果浏览器不支持所选编码，下载时优先选 AVC。

</details>

请仅下载你有权获取的内容。

## 技术栈与本地存储

下载逻辑由 Rust 实现，界面采用 [NSH](https://github.com/longbridge/nsh) 与 [shadcn-nsh](https://github.com/aningdev/shadcn-nsh)。任务和设置保存在本地嵌入式 [Turso](https://github.com/tursodatabase/turso) 数据库。登录凭据由 macOS 钥匙串、Windows 凭据管理器或 Linux Secret Service 保存。

## 从源码运行

以 macOS 为例，先安装 Xcode Command Line Tools、支持 Rust 2024 edition 的稳定工具链和 [NSH 0.12.0](https://github.com/longbridge/nsh/releases/tag/v0.12.0)。

```sh
git clone \
  https://github.com/hinextxx/downkyi.git
cd downkyi
./scripts/dev check
./scripts/build-ffmpeg
./scripts/dev run
```

[开发指南](docs/development.md) 介绍工作目录、界面测试、构建和发布流程。[反馈问题](https://github.com/hinextxx/downkyi/issues)时请提供系统版本和复现步骤，隐去个人路径、Cookie 和其他登录信息。

## Star History

[![Star History](https://api.star-history.com/chart?repos=hinextxx/downkyi&type=date)](https://star-history.com/#hinextxx/downkyi&type=date)

## 致谢与许可

感谢哔哩下载姬、[DownKyiCore](https://github.com/crazysmile-PhD/downkyicore) 及其贡献者。DownKyi Native 使用 Rust 和 NSH 重写，参考了[上游的协议处理和下载行为](https://github.com/crazysmile-PhD/downkyicore/commit/b89d4a21fac7c489c902253c9d46a81829190683)，离线互动播放器改编自该项目。

项目按 [GPL-3.0-only](LICENSE) 发布。依赖、媒体工具和上游归属见[第三方声明](THIRD-PARTY-NOTICES.md)。
