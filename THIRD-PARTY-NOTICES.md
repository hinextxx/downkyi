# 第三方项目与许可

## DownKyiCore

DownKyi Native 在 Rust 与 NSH 上重写了 [DownKyiCore](https://github.com/crazysmile-PhD/downkyicore) 的部分功能，参考其内容解析、分段传输、任务恢复和媒体处理行为。感谢 DownKyiCore 和原版哔哩下载姬的开发者与贡献者。

[视频编号转换](crates/downkyi-core/src/video_id.rs) 参考 DownKyiCore 的 [BvId.cs](https://github.com/crazysmile-PhD/downkyicore/blob/bb7cc2a2953b4c557d2b16babf0da31d00e0086d/src/DownKyi.Core/BiliApi/BiliUtils/BvId.cs)，以 Rust 实现 BV 与 AV 编号的双向转换。

离线互动播放器 [player.html](crates/downkyi-core/src/interactive/player.html) 改编自 [DownKyiCore 的视频模块](https://github.com/crazysmile-PhD/downkyicore/tree/b89d4a21fac7c489c902253c9d46a81829190683/src/DownKyi.Core/BiliApi/Video) 中的 InteractiveVideoPlayer、InteractivePanoramaPlayer 和 InteractiveVideoExtrasPlayer。原作者为 DownKyiCore 贡献者，沿用 GPL v3 许可。本项目合并了模板和脚本，加入本地内容策略，并在 Rust 中生成剧情与字幕、弹幕数据。

本项目的 [GPL v3 许可文本](LICENSE) 与 [DownKyiCore 参考版本的许可证](https://github.com/crazysmile-PhD/downkyicore/blob/b89d4a21fac7c489c902253c9d46a81829190683/LICENSE) 一致。

## 框架与媒体工具

| 项目 | 用途 | 许可声明 |
| --- | --- | --- |
| [NSH](https://github.com/longbridge/nsh/tree/v0.11.1) | Rust 和 TSX 运行时、桌面宿主与基础控件 | Apache-2.0 |
| [shadcn-nsh 0.33.2](https://github.com/aningdev/shadcn-nsh/tree/v0.33.2) | 平台主题、表单和按钮 | [MIT](licenses/shadcn-nsh-LICENSE.txt)、[上游归属和图标许可](licenses/shadcn-nsh-NOTICE.txt)、[Apache-2.0](licenses/Apache-2.0.txt) |
| [Turso](https://github.com/tursodatabase/turso) | 本地嵌入式数据库 | MIT |
| [keyring 3.6.3](https://docs.rs/keyring/3.6.3/keyring/) | Windows 和 Linux 的系统凭据存储 | MIT OR Apache-2.0 |
| [FFmpeg 9.1](https://github.com/FFmpeg/FFmpeg/tree/n9.1) | 独立的 `ffmpeg` 与 `ffprobe` 可执行文件 | [FFmpeg 许可说明](https://github.com/FFmpeg/FFmpeg/blob/n9.1/LICENSE.md) |

[Cargo.lock](Cargo.lock) 记录 Rust 工作区的依赖版本，[nsh.lock](nsh.lock) 锁定 NSH 模块的来源和提交。各依赖的许可声明可在对应软件包的清单或许可文件中查询。

[媒体构建脚本](scripts/build-ffmpeg) 从 [FFmpeg 源码归档](https://github.com/FFmpeg/FFmpeg/archive/refs/tags/n9.1.tar.gz) 构建工具。LGPL v2.1 文本、源码地址、SHA-512 校验值和构建说明位于 macOS 应用包的 `Contents/Resources/ffmpeg/`，或 Windows、Linux 可执行文件旁的 `ffmpeg/`。

## BBDown

[DownKyiCore 的第三方声明](https://github.com/crazysmile-PhD/downkyicore/blob/b89d4a21fac7c489c902253c9d46a81829190683/THIRD-PARTY-NOTICES.md) 说明其 HTTP 分段下载流程参考了 [BBDown](https://github.com/aliveranme/BBDown/tree/10e1049aaa11abab81a01c4b18a2996ab2ad815b)。这里保留该部分的原始许可声明。

MIT License

Copyright (c) 2020 nilaoda

Copyright (c) 2025 AliverAnme

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
