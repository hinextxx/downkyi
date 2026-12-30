//! Local stream-copy tools. Only fixed operations and containers reach FFmpeg.
use super::{media_tools_dir, probe_file, run};
use crate::{Error, Result, model::safe_filename};
use serde_json::Value;
use std::path::{Path, PathBuf};
use tokio::fs;
use tokio_util::sync::CancellationToken;

const DETAILS: &str = "format=duration,format_name,bit_rate,size:stream=codec_type,codec_name,width,height,avg_frame_rate,color_transfer,bit_rate,sample_rate,channels:stream_disposition=attached_pic:stream_side_data=side_data_type";
// Accept self-contained media, never playlists, concat scripts or remote protocols.
const LOCAL: &[&str] = &[
    "-protocol_whitelist",
    "file",
    "-format_whitelist",
    "mov,mp4,m4a,3gp,3g2,mj2,matroska,webm,mpegts,mpeg,mpegvideo,flv,avi,h264,hevc,av1,aac,ac3,eac3,mp3,flac,wav,ogg,aiff",
];

pub struct Request {
    pub action: String,
    pub source: PathBuf,
    pub audio: PathBuf,
    pub folder: PathBuf,
    pub format: String,
}

pub struct Report {
    pub info: Value,
    pub files: Vec<PathBuf>,
}

impl Report {
    pub fn tracks(&self, kind: &str) -> Vec<String> {
        self.info["streams"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|s| s["codec_type"] == kind && s["disposition"]["attached_pic"] != 1)
            .map(|s| {
                let mut parts = vec![s["codec_name"].as_str().unwrap_or("?").to_ascii_uppercase()];
                if kind == "video" {
                    parts.push(format!("{} × {}", s["width"], s["height"]));
                    if let Some((n, d)) =
                        s["avg_frame_rate"].as_str().and_then(|r| r.split_once('/'))
                        && let (Ok(n), Ok(d)) = (n.parse::<u32>(), d.parse::<u32>())
                        && d > 0
                        && n > 0
                    {
                        parts.push(format!("{:.2} fps", f64::from(n) / f64::from(d)));
                    }
                    if s["side_data_list"].as_array().is_some_and(|list| {
                        list.iter()
                            .any(|d| d["side_data_type"] == "DOVI configuration record")
                    }) {
                        parts.push("Dolby Vision".into());
                    } else if let Some(transfer) = s["color_transfer"].as_str() {
                        parts.push(
                            match transfer {
                                "smpte2084" => "HDR (PQ)",
                                "arib-std-b67" => "HDR (HLG)",
                                value => value,
                            }
                            .into(),
                        );
                    }
                } else {
                    if let Some(hz) = s["sample_rate"].as_str() {
                        parts.push(format!("{hz} Hz"));
                    }
                    if let Some(ch) = s["channels"].as_u64() {
                        parts.push(format!("{ch} ch"));
                    }
                }
                if let Some(rate) = s["bit_rate"].as_str().and_then(|n| n.parse::<u64>().ok()) {
                    parts.push(format!("{} kb/s", rate / 1000));
                }
                parts.join(" · ")
            })
            .collect()
    }
}

async fn local_file(path: &Path) -> Result<PathBuf> {
    if !path.is_absolute() || !fs::metadata(path).await?.is_file() {
        return Err(Error::Invalid("请选择本地媒体文件".into()));
    }
    Ok(fs::canonicalize(path).await?)
}

fn first<'a>(info: &'a Value, kind: &str) -> Option<&'a Value> {
    info["streams"]
        .as_array()?
        .iter()
        .find(|s| s["codec_type"] == kind && s["disposition"]["attached_pic"] != 1)
}

struct Output {
    suffix: &'static str,
    maps: &'static [&'static str],
    video: bool,
    audio: bool,
}

impl Output {
    fn audio(stream: &Value) -> Self {
        let suffix = match stream["codec_name"].as_str().unwrap_or_default() {
            "aac" | "alac" => "audio.m4a",
            "flac" => "audio.flac",
            "mp3" => "audio.mp3",
            "ac3" => "audio.ac3",
            "eac3" => "audio.eac3",
            "opus" => "audio.opus",
            _ => "audio.mka",
        };
        Self {
            suffix,
            maps: &["0:a:0"],
            video: false,
            audio: true,
        }
    }
}

pub async fn execute(req: Request, cancel: &CancellationToken) -> Result<Report> {
    let tools = media_tools_dir()?;
    let ffprobe = tools.join(format!("ffprobe{}", std::env::consts::EXE_SUFFIX));
    let ffmpeg = tools.join(format!("ffmpeg{}", std::env::consts::EXE_SUFFIX));
    let source = local_file(&req.source).await?;
    let info = probe_file(&ffprobe, &source, cancel, LOCAL, DETAILS).await?;
    let video = first(&info, "video").is_some();
    let audio = first(&info, "audio");
    let missing = || Error::Invalid("媒体缺少所需的视频或音频轨道".into());
    if !video && audio.is_none() {
        return Err(missing());
    }
    let mut inputs = vec![source];
    let outputs = match req.action.as_str() {
        "inspect" => {
            return Ok(Report {
                info,
                files: vec![],
            });
        }
        "extract" => vec![Output::audio(audio.ok_or_else(missing)?)],
        "split" if video => vec![
            Output {
                suffix: "video.mkv",
                maps: &["0:V:0"],
                video: true,
                audio: false,
            },
            Output::audio(audio.ok_or_else(missing)?),
        ],
        "merge" | "remux" if video => {
            let merge = req.action == "merge";
            if merge {
                let other = local_file(&req.audio).await?;
                let second = probe_file(&ffprobe, &other, cancel, LOCAL, DETAILS).await?;
                first(&second, "audio").ok_or_else(missing)?;
                inputs.push(other);
            }
            let suffix = match (merge, req.format.as_str()) {
                (true, "mp4") => "merged.mp4",
                (true, "mkv") => "merged.mkv",
                (false, "mp4") => "remux.mp4",
                (false, "mkv") => "remux.mkv",
                _ => return Err(Error::Invalid("请选择 MP4 或 MKV".into())),
            };
            vec![Output {
                suffix,
                maps: if merge {
                    &["0:V:0", "1:a:0"]
                } else {
                    &["0:V:0", "0:a?"]
                },
                video: true,
                audio: merge || audio.is_some(),
            }]
        }
        _ => return Err(missing()),
    };
    if !req.folder.is_absolute() || !fs::metadata(&req.folder).await?.is_dir() {
        return Err(Error::Invalid("请选择输出文件夹".into()));
    }
    let stem = safe_filename(
        req.source
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("media"),
    );
    let temp = tempfile::Builder::new()
        .prefix(".downkyi-")
        .tempdir_in(&req.folder)?;
    for output in &outputs {
        let path = temp.path().join(output.suffix);
        let mut args: Vec<String> = ["-nostdin", "-v", "error", "-n", "-xerror"]
            .map(String::from)
            .into();
        for input in &inputs {
            args.extend(LOCAL.iter().copied().map(String::from));
            args.push("-i".into());
            args.push(input.to_string_lossy().into_owned());
        }
        for map in output.maps {
            args.extend(["-map".into(), (*map).into()]);
        }
        args.extend(["-map_chapters", "-1", "-c", "copy"].map(String::from));
        args.push(path.to_string_lossy().into_owned());
        run(&ffmpeg, &args, cancel).await?;
        let result = probe_file(&ffprobe, &path, cancel, LOCAL, DETAILS).await?;
        if output.video != first(&result, "video").is_some()
            || output.audio != first(&result, "audio").is_some()
        {
            return Err(Error::Media("输出轨道与所选内容不一致".into()));
        }
    }
    let files = publish(temp.path(), &req.folder, &stem, &outputs, cancel).await?;
    Ok(Report {
        info: Value::Null,
        files,
    })
}

// Choose one suffix for a split pair, even if only one track collides.
// Hard-link publication is exclusive. Undo only links to our own staged files.
async fn publish(
    staging: &Path,
    folder: &Path,
    stem: &str,
    outputs: &[Output],
    cancel: &CancellationToken,
) -> Result<Vec<PathBuf>> {
    'name: for index in 1..=10_000 {
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        let name = if index == 1 {
            stem.to_string()
        } else {
            format!("{stem} ({index})")
        };
        let mut linked = Vec::<PathBuf>::new();
        for output in outputs {
            let target = folder.join(format!("{name}.{}", output.suffix));
            if let Err(e) = fs::hard_link(staging.join(output.suffix), &target).await {
                for (file, previous) in linked.iter().zip(outputs) {
                    if same_file::is_same_file(file, staging.join(previous.suffix)).unwrap_or(false)
                    {
                        fs::remove_file(file).await?;
                    }
                }
                if e.kind() == std::io::ErrorKind::AlreadyExists {
                    continue 'name;
                }
                return Err(e.into());
            }
            linked.push(target);
        }
        return Ok(linked);
    }
    Err(Error::Conflict("同名文件过多，请更换目录".into()))
}
