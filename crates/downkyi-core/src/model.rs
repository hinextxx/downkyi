use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::{
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
pub struct ContentSelection {
    pub video: bool,
    pub audio: bool,
    pub cover: bool,
    pub subtitle: bool,
    pub danmaku: bool,
    pub nfo: bool,
    pub audio_preference: String,
    pub subtitle_language: String,
    pub subtitle_type: String,
    pub danmaku_format: String,
}
impl Default for ContentSelection {
    fn default() -> Self {
        Self {
            video: true,
            audio: true,
            cover: false,
            subtitle: false,
            danmaku: false,
            nfo: false,
            audio_preference: "best".into(),
            subtitle_language: "all".into(),
            subtitle_type: "all".into(),
            danmaku_format: "both".into(),
        }
    }
}
impl ContentSelection {
    pub fn has_media(&self) -> bool {
        self.video || self.audio
    }
    pub fn validate(&self) -> Result<()> {
        if !matches!(
            self.audio_preference.as_str(),
            "best" | "flac" | "eac3" | "aac"
        ) || !matches!(
            self.subtitle_language.as_str(),
            "all" | "zh-Hans" | "zh-Hant" | "en" | "ja" | "ko"
        ) || !matches!(self.subtitle_type.as_str(), "all" | "standard" | "ai")
            || !matches!(self.danmaku_format.as_str(), "both" | "xml" | "ass")
        {
            return Err(Error::Invalid("下载偏好无效".into()));
        }
        if !(self.has_media() || self.cover || self.subtitle || self.danmaku || self.nfo) {
            return Err(Error::Invalid("至少选择一种下载内容".into()));
        }
        Ok(())
    }
    pub fn danmaku_formats(&self) -> &'static [&'static str] {
        match self.danmaku_format.as_str() {
            "xml" => &["xml"],
            "ass" => &["ass"],
            _ => &["xml", "ass"],
        }
    }
    pub fn key(&self) -> String {
        format!(
            "{}{}{}{}{}{}:{}:{}:{}:{}",
            self.video as u8,
            self.audio as u8,
            self.danmaku as u8,
            self.subtitle as u8,
            self.cover as u8,
            self.nfo as u8,
            if self.audio {
                &self.audio_preference
            } else {
                ""
            },
            if self.subtitle {
                &self.subtitle_language
            } else {
                ""
            },
            if self.subtitle {
                &self.subtitle_type
            } else {
                ""
            },
            if self.danmaku {
                &self.danmaku_format
            } else {
                ""
            }
        )
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContentPage {
    pub cid: String,
    pub aid: String,
    pub bvid: String,
    pub episode_id: String,
    pub kind: String,
    pub index: u32,
    pub title: String,
    #[serde(default)]
    pub content_title: String,
    #[serde(default)]
    pub total_episodes: u32,
    pub duration: u64,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub published: String,
    #[serde(default)]
    pub description: String,
    pub cover: String,
}

impl ContentPage {
    pub fn content_name(&self) -> &str {
        if self.content_title.trim().is_empty() {
            &self.title
        } else {
            &self.content_title
        }
    }
    pub fn number(&self) -> String {
        let width = self.total_episodes.max(self.index).to_string().len();
        format!("{:0width$}", self.index)
    }
    pub fn file_stem(&self) -> String {
        if self.total_episodes > 1 {
            format!("{} {}", self.number(), safe_filename(&self.title))
        } else {
            safe_filename(self.content_name())
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Content {
    pub title: String,
    pub cover: String,
    pub description: String,
    pub pages: Vec<ContentPage>,
    pub preferred_cid: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Quality {
    pub id: u32,
    pub label: String,
    pub codec: u32,
    pub codec_label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadPlan {
    pub page: ContentPage,
    pub selection: ContentSelection,
    pub quality: u32,
    pub codec: u32,
    #[serde(default)]
    pub audio_quality: u32,
    #[serde(default)]
    pub audio_codec: String,
    #[serde(default)]
    pub embed_cover: bool,
    #[serde(default)]
    pub durl_sizes: Vec<u64>,
    pub transport: String,
    pub output_dir: PathBuf,
    pub stem: String,
}
impl DownloadPlan {
    pub fn identity(&self) -> String {
        let (quality, codec) = if self.selection.video {
            (self.quality, self.codec)
        } else {
            (0, 0)
        };
        format!(
            "{}:{}:{quality}:{codec}",
            self.page.cid,
            self.selection.key()
        )
    }
    pub fn output_paths(&self) -> Vec<PathBuf> {
        if self.page.kind == "interactive" {
            return vec![self.output_dir.join(&self.stem)];
        }
        let mut paths = Vec::new();
        if self.selection.has_media() {
            paths.push(self.media_path());
        }
        if self.selection.cover {
            paths.push(self.output_dir.join(format!("{}.jpg", self.stem)));
        }
        if self.selection.nfo {
            paths.push(self.output_dir.join(format!("{}.nfo", self.stem)));
        }
        if self.selection.danmaku {
            for ext in self.selection.danmaku_formats() {
                paths.push(self.output_dir.join(format!("{}.{ext}", self.stem)));
            }
        }
        // Subtitle tracks are a reserved file family, not guessed from current languages.
        if self.selection.subtitle {
            paths.push(self.output_dir.join(format!("{}.subtitles", self.stem)));
        }
        paths
    }
    pub fn media_extension(&self) -> &'static str {
        match (self.selection.video, self.audio_codec.as_str()) {
            (true, _) | (_, "eac3") => "mp4",
            (false, "flac") => "flac",
            _ => "m4a",
        }
    }
    pub fn media_path(&self) -> PathBuf {
        self.output_dir
            .join(format!("{}.{}", self.stem, self.media_extension()))
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    Queued,
    Downloading,
    Pausing,
    Paused,
    Completed,
    Failed,
    Canceled,
    Deleted,
}

impl Phase {
    pub fn active(self) -> bool {
        matches!(
            self,
            Self::Queued | Self::Downloading | Self::Pausing | Self::Paused
        )
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Downloading => "downloading",
            Self::Pausing => "pausing",
            Self::Paused => "paused",
            Self::Completed => "completed",
            Self::Failed => "failed",
            Self::Canceled => "canceled",
            Self::Deleted => "deleted",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Publication {
    pub staged: PathBuf,
    pub target: PathBuf,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    /// Negative ranks move waiting work ahead of the normal FIFO.
    #[serde(default)]
    pub queue_order: i64,
    pub id: String,
    pub plan: DownloadPlan,
    pub phase: Phase,
    pub version: u64,
    pub created_at: u64,
    pub updated_at: u64,
    #[serde(skip)]
    pub speed: Option<(std::time::Instant, u64)>,
    pub received: u64,
    pub total: u64,
    pub status: String,
    pub error: String,
    pub published: Vec<PathBuf>,
    #[serde(default)]
    pub publications: Vec<Publication>,
}
impl Task {
    /// The same stable group key is used by persisted searches and the queue UI.
    pub fn group_key(&self) -> String {
        let page = &self.plan.page;
        if page.kind == "video" && !page.aid.is_empty() {
            format!("av{} {}", page.aid, page.bvid)
        } else {
            format!("{}:{}", page.kind, page.content_name())
        }
    }

    pub fn new(plan: DownloadPlan) -> Result<Self> {
        plan.selection.validate()?;
        if plan
            .page
            .cid
            .parse::<u64>()
            .ok()
            .filter(|n| *n > 0)
            .is_none()
        {
            return Err(Error::Invalid("分集 CID 不正确".into()));
        }
        Ok(Self {
            id: uuid::Uuid::new_v4().to_string(),
            queue_order: 0,
            plan,
            phase: Phase::Queued,
            version: 0,
            created_at: now_ms(),
            updated_at: now_ms(),
            speed: None,
            received: 0,
            total: 0,
            status: "等待下载".into(),
            error: String::new(),
            published: Vec::new(),
            publications: Vec::new(),
        })
    }
    pub fn transition(&mut self, next: Phase) -> Result<()> {
        use Phase::*;
        let allowed = matches!(
            (self.phase, next),
            (Queued, Downloading | Paused | Canceled | Deleted)
                | (Downloading, Pausing | Completed | Failed | Canceled)
                | (Pausing, Paused | Completed | Failed | Canceled)
                | (Paused, Queued | Canceled | Deleted)
                | (Failed, Queued | Deleted)
                | (Completed | Canceled, Deleted)
        );
        if !allowed {
            return Err(Error::Conflict("当前任务状态不允许此操作".into()));
        }
        self.speed = None;
        self.phase = next;
        self.error.clear();
        self.updated_at = now_ms();
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub proxy: crate::network::Route,
    pub naming_template: String,
    pub defaults: ContentSelection,
    pub preferred_quality: u32,
    pub preferred_codec: u32,
    pub dynamic_range: String,
    pub connections: u32,
    pub global_limit: u32,
    pub task_limit: u32,
    pub output_dir: PathBuf,
    pub max_downloads: usize,
    #[serde(default = "enabled")]
    pub group_by_title: bool,
    #[serde(default = "enabled")]
    pub embed_cover: bool,
    #[serde(default)]
    pub auto_quality: bool,
    #[serde(default = "enabled")]
    pub check_updates_on_launch: bool,
    #[serde(default)]
    pub notify_completed: bool,
}
fn enabled() -> bool {
    true
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            proxy: Default::default(),
            output_dir: std::env::var_os("DOWNKYI_OUTPUT_DIR")
                .map(PathBuf::from)
                .unwrap_or_else(|| data_dir().join("Media")),
            defaults: ContentSelection::default(),
            naming_template: String::new(),
            preferred_quality: 0,
            preferred_codec: 0,
            dynamic_range: "auto".into(),
            connections: 8,
            global_limit: 0,
            task_limit: 0,
            max_downloads: 3,
            group_by_title: true,
            embed_cover: true,
            auto_quality: false,
            check_updates_on_launch: true,
            notify_completed: false,
        }
    }
}
pub fn data_dir() -> PathBuf {
    if let Some(path) = std::env::var_os("DOWNKYI_DATA_DIR") {
        return path.into();
    }
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    if cfg!(target_os = "macos") {
        home.join("Library/Application Support/DownKyiNative")
    } else if cfg!(target_os = "windows") {
        std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or(home)
            .join("DownKyiNative")
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".config"))
            .join("DownKyiNative")
    }
}
pub fn safe_filename(value: &str) -> String {
    let mut name = String::new();
    for c in value.chars() {
        let c = if c.is_control() || "<>:\"/\\|?*".contains(c) {
            '_'
        } else {
            c
        };
        if name.len() + c.len_utf8() > 160 {
            break;
        }
        name.push(c);
    }
    let name = name.trim().trim_end_matches(['.', ' ']);
    if name.is_empty() {
        return "未命名".into();
    }
    // Device names remain reserved on Windows even with a file extension.
    let base = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_ascii_uppercase();
    let device = matches!(
        base.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) || ["COM", "LPT"].iter().any(|p| {
        base.strip_prefix(p).is_some_and(|s| {
            matches!(
                s,
                "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
            )
        })
    });
    if device {
        format!("_{name}")
    } else {
        name.into()
    }
}
