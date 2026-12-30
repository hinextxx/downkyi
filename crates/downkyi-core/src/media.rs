use crate::{Error, Result, model::ContentSelection};
use serde_json::Value;
use std::{
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::{fs, io::AsyncReadExt, process::Command};
use tokio_util::sync::CancellationToken;

pub mod toolbox;

fn media_tools_dir() -> Result<PathBuf> {
    #[cfg(debug_assertions)]
    if let Some(dir) = option_env!("DOWNKYI_DEV_MEDIA_DIR") {
        return Ok(PathBuf::from(dir));
    }
    let executable = std::env::current_exe()?;
    let parent = executable
        .parent()
        .ok_or_else(|| Error::Media("无法定位程序目录".into()))?;
    if cfg!(target_os = "macos") && parent.ends_with("Contents/MacOS") {
        return Ok(parent.join("../Resources/ffmpeg"));
    }
    Ok(parent.join("ffmpeg"))
}

fn startup_error(tool: &str, e: std::io::Error) -> Error {
    let advice = match e.kind() {
        std::io::ErrorKind::NotFound => "请重新下载完整的应用包，保留内置媒体工具",
        std::io::ErrorKind::PermissionDenied => "请检查可执行权限和系统安全设置",
        _ => "请确认安装包与系统版本及处理器架构匹配",
    };
    Error::Media(format!("无法启动内置 {tool}，{advice}（{e}）"))
}

/// FFmpeg is one bounded child process; cancellation always waits for it to stop.
async fn run(ffmpeg: &Path, args: &[String], cancel: &CancellationToken) -> Result<()> {
    let mut child = Command::new(ffmpeg)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| startup_error("FFmpeg", e))?;
    let mut stderr = child
        .stderr
        .take()
        .ok_or_else(|| Error::Media("无法读取 FFmpeg 输出".into()))?;
    let reader = tokio::spawn(async move {
        let mut first = Vec::with_capacity(8192);
        let mut buffer = [0; 1024];
        loop {
            let n = stderr.read(&mut buffer).await?;
            if n == 0 {
                break;
            }
            // Drain the whole pipe, but preserve the original diagnostic instead of
            // letting cleanup messages push it out of a rolling tail buffer.
            first.extend_from_slice(&buffer[..n.min(8192 - first.len())]);
        }
        Ok::<_, std::io::Error>(String::from_utf8_lossy(&first).into_owned())
    });
    let result = tokio::select! {
        _=cancel.cancelled()=> {child.kill().await?; child.wait().await?; Err(Error::Cancelled)},
        _=tokio::time::sleep(Duration::from_secs(7200))=> {child.kill().await?; child.wait().await?; Err(Error::Media("FFmpeg 处理超时".into()))},
        status=child.wait()=> {let status=status?; if status.success() {Ok(())} else {Err(Error::Media(format!("FFmpeg 退出码 {}",status.code().unwrap_or(-1))))}}
    };
    let diagnostic = reader
        .await
        .map_err(|_| Error::Media("读取 FFmpeg 输出失败".into()))??;
    if result.is_err()
        && !matches!(result, Err(Error::Cancelled))
        && [
            "dyld:",
            "library not loaded",
            "bad cpu type",
            "symbol not found",
            "version 'glibc",
            "error while loading shared libraries",
        ]
        .iter()
        .any(|marker| diagnostic.to_ascii_lowercase().contains(marker))
    {
        return Err(Error::Media(
            "内置 FFmpeg 与当前系统不兼容，请检查系统版本和安装包架构".into(),
        ));
    }
    match result {
        Err(Error::Media(message)) => Err(Error::Media(format!(
            "{message}。{}",
            diagnostic
                .lines()
                .find(|s| !s.trim().is_empty() && !s.contains("://"))
                .unwrap_or("请检查媒体格式与日志")
        ))),
        other => other,
    }
}

pub async fn jpeg(bytes: &[u8], dir: &Path, cancel: &CancellationToken) -> Result<PathBuf> {
    // Restrict demuxers explicitly so a playlist can never be used as a cover.
    let format = match bytes {
        [0xff, 0xd8, 0xff, ..] => "jpeg_pipe",
        [0x89, b'P', b'N', b'G', ..] => "png_pipe",
        [b'B', b'M', ..] => "bmp_pipe",
        [b'G', b'I', b'F', b'8', ..] => "gif",
        _ if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") => "webp_pipe",
        _ if matches!(bytes.get(4..12), Some(b"ftypavif" | b"ftypavis")) => "mov",
        _ => return Err(Error::Media("无法识别封面格式".into())),
    };
    let input = dir.join("cover.source");
    let output = dir.join("cover.jpg");
    fs::write(&input, bytes).await?;
    let tool = media_tools_dir()?.join(format!("ffmpeg{}", std::env::consts::EXE_SUFFIX));
    let args = [
        "-nostdin",
        "-v",
        "error",
        "-y",
        "-protocol_whitelist",
        "file",
        "-max_pixels",
        "40000000",
        "-f",
        format,
        "-i",
        &input.to_string_lossy(),
        "-map",
        "0:v:0",
        "-frames:v",
        "1",
        "-c:v",
        "mjpeg",
        "-q:v",
        "2",
        "-update",
        "1",
        &output.to_string_lossy(),
    ]
    .into_iter()
    .map(String::from)
    .collect::<Vec<_>>();
    tokio::time::timeout(Duration::from_secs(45), run(&tool, &args, cancel))
        .await
        .map_err(|_| Error::Media("封面转码超时".into()))??;
    if fs::metadata(&output).await?.len() == 0 {
        return Err(Error::Media("无法生成 JPEG 封面".into()));
    }
    Ok(output)
}

pub async fn mux(
    video: Option<&Path>,
    audio: Option<&Path>,
    durl: &[PathBuf],
    cover: Option<&Path>,
    output: &Path,
    selection: &ContentSelection,
    cancel: &CancellationToken,
) -> Result<()> {
    let mut args = vec![
        "-nostdin".into(),
        "-hide_banner".into(),
        "-loglevel".into(),
        "error".into(),
        "-y".into(),
    ];
    let tools = media_tools_dir()?;
    let ffmpeg = tools.join(format!("ffmpeg{}", std::env::consts::EXE_SUFFIX));
    let ffprobe = tools.join(format!("ffprobe{}", std::env::consts::EXE_SUFFIX));
    let normalized;
    let durl = if durl.len() > 1 {
        normalized = prepare_segments(&ffprobe, &ffmpeg, durl, selection, cancel).await?;
        &normalized[..]
    } else {
        durl
    };
    let mut inputs = 0;
    if !durl.is_empty() {
        if durl.len() == 1 {
            args.extend(["-i".into(), durl[0].to_string_lossy().into_owned()]);
        } else {
            let list = output.with_extension("ffconcat");
            let text = durl
                .iter()
                .map(|p| format!("file '{}'\n", p.to_string_lossy().replace('\'', "'\\''")))
                .collect::<String>();
            fs::write(&list, text).await?;
            args.extend([
                "-f".into(),
                "concat".into(),
                "-safe".into(),
                "0".into(),
                "-i".into(),
                list.to_string_lossy().into_owned(),
            ]);
        }
        inputs = 1;
    } else {
        if let Some(video) = video {
            args.extend(["-i".into(), video.to_string_lossy().into_owned()]);
            inputs += 1;
        }
        if let Some(audio) = audio {
            args.extend(["-i".into(), audio.to_string_lossy().into_owned()]);
            inputs += 1;
        }
    }
    if let Some(path) = cover {
        args.extend(["-i".into(), path.to_string_lossy().into_owned()]);
    }
    if selection.video {
        args.extend(["-map".into(), "0:v:0".into()]);
    }
    if selection.audio {
        args.extend([
            "-map".into(),
            format!("{}:a:0", if inputs == 2 { 1 } else { 0 }),
        ]);
    }
    if cover.is_some() {
        args.extend([
            "-map".into(),
            format!("{inputs}:v:0"),
            "-disposition:v:1".into(),
            "attached_pic".into(),
        ]);
    }
    args.extend(["-c".into(), "copy".into()]);
    if !output.extension().is_some_and(|ext| ext == "flac") {
        args.extend([
            "-strict".into(),
            "-2".into(),
            "-movflags".into(),
            "+faststart".into(),
        ]);
    }
    args.push(output.to_string_lossy().into_owned());
    run(&ffmpeg, &args, cancel).await?;
    validate(&ffprobe, output, selection, cover.is_some(), cancel).await
}

async fn inspect(probe: &Path, path: &Path, cancel: &CancellationToken) -> Result<Value> {
    // DURL segment compatibility compares the stream objects verbatim. Keep
    // variable measurements such as average bit rate out of this projection.
    probe_file(probe, path, cancel, &[], "format=duration:stream=codec_type,codec_name,profile,pix_fmt,width,height,time_base,sample_rate,channels,channel_layout,extradata_hash:stream_disposition=attached_pic").await
}

async fn probe_file(
    probe: &Path,
    path: &Path,
    cancel: &CancellationToken,
    input_options: &[&str],
    entries: &str,
) -> Result<Value> {
    if fs::metadata(path).await?.len() == 0 {
        return Err(Error::Media("输出媒体文件为空".into()));
    }
    let mut child = Command::new(probe)
        .args(input_options)
        .args([
            "-v",
            "error",
            "-show_data_hash",
            "sha256",
            "-show_entries",
            entries,
            "-of",
            "json",
        ])
        .arg(path)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| startup_error("ffprobe", e))?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| Error::Media("无法读取 ffprobe 输出".into()))?;
    let reader = tokio::spawn(async move {
        let mut bytes = Vec::new();
        stdout
            .take(1024 * 1024)
            .read_to_end(&mut bytes)
            .await
            .map(|_| bytes)
    });
    let status = tokio::select! {
        _=cancel.cancelled()=>{child.kill().await?;child.wait().await?;return Err(Error::Cancelled);},
        _=tokio::time::sleep(Duration::from_secs(30))=>{child.kill().await?;child.wait().await?;return Err(Error::Media("媒体校验超时".into()));},
        status=child.wait()=>status?,
    };
    let bytes = reader
        .await
        .map_err(|_| Error::Media("无法读取媒体校验结果".into()))??;
    if !status.success() {
        return Err(Error::Media("媒体校验未通过".into()));
    }
    Ok(serde_json::from_slice(&bytes)?)
}

async fn prepare_segments(
    probe: &Path,
    ffmpeg: &Path,
    segments: &[PathBuf],
    selection: &ContentSelection,
    cancel: &CancellationToken,
) -> Result<Vec<PathBuf>> {
    let mut reference = None;
    let mut compatible = true;
    for segment in segments {
        let info = inspect(probe, segment, cancel).await?;
        let streams = info["streams"]
            .as_array()
            .ok_or_else(|| Error::Media("分段缺少轨道".into()))?;
        let duration = info["format"]["duration"]
            .as_str()
            .and_then(|v| v.parse::<f64>().ok());
        if !duration.is_some_and(|d| d.is_finite() && d > 0.0) {
            compatible = false;
        }
        if let Some(first) = &reference {
            if first != streams {
                compatible = false;
            }
        } else {
            reference = Some(streams.clone());
        }
    }
    if compatible {
        return Ok(segments.to_vec());
    }

    // Normalize incompatible segments one at a time. Their downloaded bytes
    // and resume ledgers remain untouched, including when conversion stops.
    let video = reference
        .as_ref()
        .and_then(|tracks| tracks.iter().find(|t| t["codec_type"] == "video"))
        .ok_or_else(|| Error::Media("分段缺少视频轨道".into()))?;
    let (w, h) = (
        video["width"].as_u64().unwrap_or(0) & !1,
        video["height"].as_u64().unwrap_or(0) & !1,
    );
    if !(2..=8192).contains(&w) || !(2..=8192).contains(&h) {
        return Err(Error::Media("分段尺寸无效".into()));
    }
    let mut normalized = Vec::new();
    for segment in segments {
        let path = segment.with_extension("normalized.mp4");
        let filter = format!(
            "scale={w}:{h}:force_original_aspect_ratio=decrease,pad={w}:{h}:(ow-iw)/2:(oh-ih)/2,setsar=1,format=yuv420p"
        );
        let mut args = vec![
            "-nostdin",
            "-v",
            "error",
            "-y",
            "-i",
            segment
                .to_str()
                .ok_or_else(|| Error::Media("路径编码无效".into()))?,
            "-map",
            "0:v:0",
            "-vf",
            &filter,
            "-video_track_timescale",
            "90000",
        ];
        #[cfg(target_os = "macos")]
        args.extend([
            "-c:v",
            "h264_videotoolbox",
            "-allow_sw",
            "1",
            "-b:v",
            "8000k",
        ]);
        #[cfg(not(target_os = "macos"))]
        args.extend(["-c:v", "mpeg4", "-q:v", "3"]);
        if selection.audio {
            args.extend([
                "-map", "0:a:0", "-c:a", "aac", "-ar", "48000", "-ac", "2", "-b:a", "192k",
            ]);
        }
        let mut args = args.into_iter().map(str::to_owned).collect::<Vec<_>>();
        args.push(path.to_string_lossy().into_owned());
        run(ffmpeg, &args, cancel).await?;
        normalized.push(path);
    }
    Ok(normalized)
}

async fn validate(
    probe: &Path,
    path: &Path,
    selection: &ContentSelection,
    expect_cover: bool,
    cancel: &CancellationToken,
) -> Result<()> {
    let data = inspect(probe, path, cancel).await?;
    let streams = data["streams"]
        .as_array()
        .ok_or_else(|| Error::Media("输出没有媒体轨道".into()))?;
    let attached = |s: &Value| s["disposition"]["attached_pic"] == 1;
    let video = streams
        .iter()
        .any(|s| s["codec_type"] == "video" && !attached(s));
    if expect_cover
        && !streams
            .iter()
            .any(|s| attached(s) && s["codec_name"] == "mjpeg")
    {
        return Err(Error::Media("MP4 缺少内嵌 JPEG 封面".into()));
    }
    let audio = streams.iter().any(|s| s["codec_type"] == "audio");
    if video != selection.video || audio != selection.audio {
        return Err(Error::Media("输出轨道与所选内容不一致".into()));
    }
    Ok(())
}

pub fn srt(data: &Value) -> Result<String> {
    let rows = data["body"]
        .as_array()
        .ok_or_else(|| Error::Protocol("字幕响应缺少正文".into()))?;
    let mut output = String::new();
    for (index, row) in rows.iter().enumerate() {
        let start = row["from"]
            .as_f64()
            .filter(|v| v.is_finite() && *v >= 0.0)
            .ok_or_else(|| Error::Protocol("字幕开始时间不正确".into()))?;
        let end = row["to"]
            .as_f64()
            .filter(|v| v.is_finite() && *v >= start)
            .ok_or_else(|| Error::Protocol("字幕结束时间不正确".into()))?;
        let content = row["content"]
            .as_str()
            .ok_or_else(|| Error::Protocol("字幕正文不正确".into()))?;
        output.push_str(&format!(
            "{}\n{} --> {}\n{}\n\n",
            index + 1,
            srt_time(start),
            srt_time(end),
            content.replace('\r', "")
        ));
    }
    Ok(output)
}
fn srt_time(time: f64) -> String {
    let ms = (time * 1000.0).round() as u64;
    format!(
        "{:02}:{:02}:{:02},{:03}",
        ms / 3600000,
        (ms / 60000) % 60,
        (ms / 1000) % 60,
        ms % 1000
    )
}
