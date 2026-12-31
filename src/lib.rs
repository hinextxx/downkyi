//! NSH's typed adapter. Domain rules and persistence stay in the headless core.
use downkyi_core::{engine::Engine, model, network::Route};
use nsh_core::prelude::*;
use std::{
    collections::{BTreeMap, HashSet},
    sync::Arc,
};

mod updates;

/// The application's typed native services.
#[native_module("downkyi/native")]
fn native(registry: &mut Registry) {
    registry
        .class::<Backend>()
        .module::<Desktop>()
        .module::<updates::UpdatePromptUi>()
        .setup(updates::setup);
}

/// User-selected output content.
#[non_exhaustive]
#[derive(Clone, Default, JsObject)]
pub struct Selection {
    /// Download video.
    pub video: bool,
    /// Download audio.
    pub audio: bool,
    /// Download cover.
    pub cover: bool,
    /// Download subtitle tracks.
    pub subtitle: bool,
    /// Download danmaku.
    pub danmaku: bool,
    /// Save local XML metadata.
    pub nfo: bool,
    /// Best available or preferred original audio codec.
    pub audio_preference: String,
    /// BCP 47 language or all.
    pub subtitle_language: String,
    /// All tracks, prefer human subtitles, or prefer AI.
    pub subtitle_type: String,
    /// Save ASS, XML, or both.
    pub danmaku_format: String,
}
impl From<Selection> for model::ContentSelection {
    fn from(s: Selection) -> Self {
        Self {
            video: s.video,
            audio: s.audio,
            cover: s.cover,
            subtitle: s.subtitle,
            danmaku: s.danmaku,
            nfo: s.nfo,
            audio_preference: s.audio_preference,
            subtitle_language: s.subtitle_language,
            subtitle_type: s.subtitle_type,
            danmaku_format: s.danmaku_format,
        }
    }
}
impl From<model::ContentSelection> for Selection {
    fn from(s: model::ContentSelection) -> Self {
        Self {
            video: s.video,
            audio: s.audio,
            cover: s.cover,
            subtitle: s.subtitle,
            danmaku: s.danmaku,
            nfo: s.nfo,
            audio_preference: s.audio_preference,
            subtitle_language: s.subtitle_language,
            subtitle_type: s.subtitle_type,
            danmaku_format: s.danmaku_format,
        }
    }
}
/// One selectable content page. Its id refers to Rust-owned metadata.
#[non_exhaustive]
#[derive(Clone, Default, JsObject)]
pub struct PageView {
    /// Stable page identity.
    pub id: String,
    /// Stable across repeated requests for the same part.
    pub cid: String,
    /// Page title.
    pub title: String,
    /// Page number.
    pub index: u32,
    /// Duration in seconds.
    pub duration: f64,
}
/// Content handle and optional stream constraints for an existing download.
#[non_exhaustive]
#[derive(Default, JsObject)]
pub struct ExistingRequest {
    /// From a live resolution.
    pub page_id: String,
    /// Zero when a quality has not been chosen yet.
    pub quality: u32,
    /// Zero when a codec has not been chosen yet.
    pub codec: u32,
}

#[non_exhaustive]
#[derive(Default, JsObject)]
pub struct TaskPageView {
    /// Only this page crosses the bridge.
    pub tasks: Vec<TaskView>,
    /// Number of matches before paging.
    pub total: u32,
}

/// Parsed content and its pages.
#[non_exhaustive]
#[derive(Default, JsObject)]
pub struct ContentView {
    /// The video is a branching offline story.
    pub interactive: bool,
    /// Default page for an episode, part link or collection member.
    pub preferred_id: String,
    /// Content title.
    pub title: String,
    /// Cover URL.
    pub cover: String,
    /// Content description.
    pub description: String,
    /// Available pages.
    pub pages: Vec<PageView>,
}
/// One currently available quality and codec combination.
#[non_exhaustive]
#[derive(Default, JsObject)]
pub struct QualityView {
    /// Quality identifier.
    pub id: u32,
    /// Localized quality name.
    pub label: String,
    /// Codec identifier.
    pub codec: u32,
    /// Codec name.
    pub codec_label: String,
}
/// Availability for a requested page.
#[non_exhaustive]
#[derive(Default, JsObject)]
pub struct PreparedView {
    /// Available media quality choices.
    pub qualities: Vec<QualityView>,
    /// An audio resource exists.
    pub audio_available: bool,
    /// DASH, DURL, or independent artifacts.
    pub transport: String,
}
/// Transient download data for a single active row.
#[non_exhaustive]
#[derive(Default, JsObject)]
pub struct ProgressView {
    /// Stable task identity.
    pub id: String,
    /// Current operation.
    pub status: String,
    /// Bytes per second.
    pub speed: f64,
    /// Bytes transferred.
    pub received: f64,
    /// Total bytes, zero when unknown.
    pub total: f64,
}
/// A task's read-only display projection.
#[non_exhaustive]
#[derive(Default, JsObject)]
pub struct TaskView {
    /// Stable task identity.
    pub id: String,
    /// Content title.
    pub title: String,
    /// Stable group for the same video or series.
    pub group: String,
    /// Human-readable title of the group.
    pub group_title: String,
    /// Unfiltered group size across pages.
    pub group_total: Option<u32>,
    /// Completed in the full group.
    pub group_completed: Option<u32>,
    /// Global waiting order, starting at one.
    pub queue_position: Option<u32>,
    /// Durable task phase.
    pub phase: String,
    /// Current operation.
    pub status: String,
    /// User-visible failure, if any.
    pub error: String,
    /// Recent media throughput in bytes per second, zero when inactive.
    pub speed: f64,
    /// Bytes received for the current media across tracks.
    pub received: f64,
    /// Combined byte count, zero until all track sizes are known.
    pub total: f64,
    /// Requested quality.
    pub quality: u32,
    /// Output directory.
    pub output_dir: String,
    /// Main published file, when available.
    pub output_file: Option<String>,
}
/// Result of applying a command to all eligible tasks.
#[non_exhaustive]
#[derive(Default, JsObject)]
pub struct BatchResultView {
    /// Number of tasks whose command committed.
    pub changed: u32,
    /// Per-task failures, without discarding successful commands.
    pub errors: Vec<String>,
}
/// Persisted application settings.
#[non_exhaustive]
#[derive(Default, JsObject)]
pub struct SettingsView {
    /// System, direct, or a manually selected route.
    pub proxy_mode: String,
    /// Explicit proxy address without credentials, empty for other modes.
    pub proxy_address: String,
    /// Initial output and track selection for new downloads.
    pub defaults: Selection,
    /// Preferred video quality identifier, zero for best.
    pub preferred_quality: u32,
    /// Preferred video codec identifier, zero for automatic.
    pub preferred_codec: u32,
    /// Dynamic range preference for new downloads.
    pub dynamic_range: String,
    /// Combined connections for a download.
    pub connections: u32,
    /// Combined media throughput ceiling in KiB/s, zero for unlimited.
    pub global_limit: u32,
    /// Per-task throughput ceiling in KiB/s, zero for unlimited.
    pub task_limit: u32,
    /// Default download directory.
    pub output_dir: String,
    /// Maximum simultaneous tasks, applied at next start.
    pub max_downloads: u32,
    /// Store content in a folder named after the video or series title.
    pub group_by_title: bool,
    /// Relative path pattern, empty to use the default.
    pub naming_template: String,
    /// Also attach the downloaded JPEG as an MP4 cover.
    pub embed_cover: bool,
    /// Allow highest available video quality if the selected pair disappears.
    pub auto_quality: bool,
    /// Check for a signed desktop update once after launch, when downloads are idle.
    pub check_updates_on_launch: bool,
    /// Opt in to private, grouped completion notifications.
    pub notify_completed: bool,
}
/// The account's non-sensitive display state.
#[non_exhaustive]
#[derive(Default, JsObject)]
pub struct SessionView {
    /// Verified login state.
    pub logged_in: bool,
    /// Account display name.
    pub name: String,
    /// Public user ID, also scopes in-memory library results.
    pub mid: String,
    /// Persistence and restoration state, never the credential.
    pub persistence: String,
}
/// A validated navigation target or expanded media address.
#[non_exhaustive]
#[derive(Default, JsObject)]
pub struct LibraryTarget {
    /// Content, space or folder.
    pub kind: String,
    /// Numeric ID for library targets, media address otherwise.
    pub value: String,
}
/// Display data for a library row. No remote action URLs or cookies.
#[non_exhaustive]
#[derive(Default, JsObject)]
pub struct LibraryItem {
    /// Validated content identifier or numeric folder ID.
    pub address: String,
    /// Original media or folder title.
    pub title: String,
    /// Creator or follow progress.
    pub author: String,
    /// Episode or current part name.
    pub detail: String,
    /// Number of items in a folder.
    pub count: u32,
    /// Watched seconds, negative for completed.
    pub progress: i32,
    /// Duration in seconds.
    pub duration: u32,
}
/// A page of the current account's library or a shared feed.
#[non_exhaustive]
#[derive(Default, JsObject)]
pub struct LibraryPageView {
    /// Remote folder name when available.
    pub title: String,
    /// Playable items or folders.
    pub items: Vec<LibraryItem>,
    /// Cursor for the next request, empty at the end.
    pub next: String,
}
/// One coherent application projection.
#[non_exhaustive]
#[derive(Default, JsObject)]
pub struct SnapshotView {
    /// Identity of this task list, excluding transient progress.
    pub revision: u32,
    /// Successful completions since this process opened the queue.
    pub completed: u32,
    /// Unfinished tasks only. Completed rows are read through taskPage.
    pub tasks: Vec<TaskView>,
    /// Current settings.
    pub settings: SettingsView,
    /// Verified account state.
    pub session: SessionView,
}
/// A short-lived QR login challenge.
#[non_exhaustive]
#[derive(Default, JsObject)]
pub struct QrView {
    /// Opaque login challenge key.
    pub key: String,
    /// Local QR image URI.
    pub image: String,
}

/// Local file selection and the requested stream operation.
#[non_exhaustive]
#[derive(Default, JsObject)]
pub struct ToolRequest {
    /// Inspect, extract, split, merge or remux.
    pub action: String,
    /// Primary media file.
    pub source: String,
    /// Secondary input for merging.
    pub audio: String,
    /// Destination folder.
    pub folder: String,
    /// Target container.
    pub format: String,
}

/// Probed media information or completed output paths.
#[non_exhaustive]
#[derive(Default, JsObject)]
pub struct ToolResult {
    /// Written files, in publication order.
    pub files: Vec<String>,
    /// Container and available measurements.
    pub summary: String,
    /// Video tracks excluding attached artwork.
    pub video: Vec<String>,
    /// Audio tracks.
    pub audio: Vec<String>,
}

/// The app-owned engine handle. Pages borrow it and never construct an engine.
#[class]
pub struct Backend {
    engine: Arc<tokio::sync::OnceCell<Arc<Engine>>>,
    pages: BTreeMap<String, model::ContentPage>,
    resolution: u64,
    qr_image: Option<tempfile::NamedTempFile>,
}
impl Default for Backend {
    fn default() -> Self {
        Self::new()
    }
}
impl Drop for Backend {
    fn drop(&mut self) {
        if let Some(engine) = self.engine.get() {
            engine.cancel_all();
        }
    }
}

fn handle(this: &Instance<Backend>) -> Result<Arc<Engine>, String> {
    this.with(|s| s.engine.get().cloned())
        .ok_or_else(|| "应用尚未初始化".into())
}
async fn work<T: Send + 'static>(
    future: impl std::future::Future<Output = downkyi_core::Result<T>> + Send + 'static,
) -> Result<T, String> {
    background(future)
        .await
        .map_err(|_| "后台任务意外结束".to_string())?
        .map_err(|e| e.to_string())
}
fn current_speed(t: &model::Task) -> f64 {
    t.speed
        .filter(|(last, _)| last.elapsed() < std::time::Duration::from_secs(3))
        .map_or(0., |(_, rate)| rate as f64)
}

fn progress_view(t: &model::Task) -> ProgressView {
    ProgressView {
        id: t.id.clone(),
        status: t.status.clone(),
        speed: current_speed(t),
        received: t.received as f64,
        total: t.total as f64,
    }
}

fn task_view(t: &model::Task) -> TaskView {
    TaskView {
        id: t.id.clone(),
        title: t.plan.stem.clone(),
        group: t.group_key(),
        group_total: None,
        group_completed: None,
        queue_position: None,
        group_title: t.plan.page.content_name().to_string(),
        phase: t.phase.as_str().into(),
        status: t.status.clone(),
        error: t.error.clone(),
        speed: current_speed(t),
        received: t.received as f64,
        total: t.total as f64,
        quality: t.plan.quality,
        output_file: if t.phase == model::Phase::Completed {
            let primary = if t.plan.page.kind == "interactive" {
                t.plan.output_dir.join(&t.plan.stem).join("index.html")
            } else {
                t.plan.media_path()
            };
            t.published
                .iter()
                .find(|p| **p == primary)
                .or_else(|| t.published.first())
                .map(|p| p.to_string_lossy().into_owned())
        } else {
            None
        },
        output_dir: if t.plan.page.kind == "interactive" {
            t.plan
                .output_dir
                .join(&t.plan.stem)
                .to_string_lossy()
                .into_owned()
        } else {
            t.plan.output_dir.to_string_lossy().into_owned()
        },
    }
}

fn projection(s: downkyi_core::engine::Snapshot<TaskView>) -> SnapshotView {
    SnapshotView {
        revision: s.revision,
        completed: s.completed,
        tasks: s.tasks,
        settings: SettingsView {
            proxy_mode: s.settings.proxy.fields().0.into(),
            proxy_address: s.settings.proxy.fields().1.into(),
            defaults: s.settings.defaults.into(),
            preferred_quality: s.settings.preferred_quality,
            preferred_codec: s.settings.preferred_codec,
            dynamic_range: s.settings.dynamic_range,
            connections: s.settings.connections,
            global_limit: s.settings.global_limit,
            task_limit: s.settings.task_limit,
            output_dir: s.settings.output_dir.to_string_lossy().into_owned(),
            max_downloads: s.settings.max_downloads as u32,
            group_by_title: s.settings.group_by_title,
            naming_template: s.settings.naming_template,
            embed_cover: s.settings.embed_cover,
            auto_quality: s.settings.auto_quality,
            check_updates_on_launch: s.settings.check_updates_on_launch,
            notify_completed: s.settings.notify_completed,
        },
        session: SessionView {
            logged_in: s.session.logged_in,
            name: s.session.name,
            mid: s.session.mid,
            persistence: s.session.persistence,
        },
    }
}

#[class]
impl Backend {
    /// Creates an uninitialized application handle.
    pub fn new() -> Self {
        Self {
            engine: Arc::new(tokio::sync::OnceCell::new()),
            pages: BTreeMap::new(),
            resolution: 0,
            qr_image: None,
        }
    }
    /// Opens local Turso storage and restores interrupted tasks.
    pub async fn initialize(this: Instance<Self>) -> Result<SnapshotView, String> {
        let cell = this.with(|s| s.engine.clone());
        let engine = work(async move {
            Ok(cell
                .get_or_try_init(|| async {
                    let directory = model::data_dir();
                    Engine::open(&directory).await
                })
                .await?
                .clone())
        })
        .await?;
        work(async move { Ok(engine.project(task_view).await) })
            .await
            .map(projection)
    }
    /// Reads a current display projection without modifying task state.
    pub async fn snapshot(this: Instance<Self>) -> Result<SnapshotView, String> {
        let engine = handle(&this)?;
        work(async move { Ok(engine.project(task_view).await) })
            .await
            .map(projection)
    }
    /// Search all download records, with group counts independent of the current filter.
    pub async fn task_page(
        this: Instance<Self>,
        query: String,
        phase: String,
        oldest: bool,
        offset: u32,
        limit: u32,
    ) -> Result<TaskPageView, String> {
        let engine = handle(&this)?;
        work(async move {
            let (rows, total) = engine
                .task_page(&query, &phase, oldest, offset, limit.clamp(1, 200))
                .await?;
            let mut tasks: Vec<_> = rows.iter().map(task_view).collect();
            let groups: Vec<_> = tasks
                .iter()
                .map(|t| t.group.clone())
                .collect::<HashSet<_>>()
                .into_iter()
                .collect();
            let counts = engine.group_counts(&groups).await?;
            let order: BTreeMap<_, _> = engine
                .waiting()
                .await
                .into_iter()
                .enumerate()
                .map(|(i, id)| (id, i as u32 + 1))
                .collect();
            for task in &mut tasks {
                if let Some(&(total, done)) = counts.get(&task.group) {
                    task.group_total = Some(total);
                    task.group_completed = Some(done);
                }
                task.queue_position = order.get(&task.id).copied();
            }
            Ok(TaskPageView { tasks, total })
        })
        .await
    }

    /// Returns null when task membership or durable state has changed.
    pub async fn progress(
        this: Instance<Self>,
        revision: u32,
        ids: Vec<String>,
    ) -> Result<Option<Vec<ProgressView>>, String> {
        let engine = handle(&this)?;
        work(async move { Ok(engine.progress(revision, &ids, progress_view).await) }).await
    }
    /// Classify links in Rust using the same URL validation as the media resolver.
    pub async fn library_target(
        this: Instance<Self>,
        input: String,
    ) -> Result<LibraryTarget, String> {
        let engine = handle(&this)?;
        work(async move {
            let expanded = engine.bilibili.expand_link(&input).await?;
            let (kind, value) =
                downkyi_core::library::target(&expanded)?.unwrap_or(("content", expanded));
            Ok(LibraryTarget {
                kind: kind.into(),
                value,
            })
        })
        .await
    }
    /// Load a read-only page using the authenticated native session.
    pub async fn library_page(
        this: Instance<Self>,
        kind: String,
        target: String,
        cursor: String,
    ) -> Result<LibraryPageView, String> {
        let engine = handle(&this)?;
        let page = work(async move { engine.library_page(&kind, &target, &cursor).await }).await?;
        Ok(LibraryPageView {
            title: page.title,
            next: page.next,
            items: page
                .items
                .into_iter()
                .map(|r| LibraryItem {
                    address: r.address,
                    title: r.title,
                    author: r.author,
                    detail: r.detail,
                    count: r.count,
                    progress: r.progress,
                    duration: r.duration,
                })
                .collect(),
        })
    }
    /// Resolves a Bilibili content address or identity.
    pub async fn resolve(this: Instance<Self>, input: String) -> Result<ContentView, String> {
        let engine = handle(&this)?;
        let content = work(async move { engine.resolve(&input).await }).await?;
        let interactive = content
            .pages
            .first()
            .is_some_and(|p| p.kind == "interactive");
        let mut preferred_id = String::new();
        let pages = this.with_mut(|backend| {
            backend.resolution += 1;
            content
                .pages
                .into_iter()
                .map(|page| {
                    let id = format!("{}:{}:{}", backend.resolution, page.index, page.cid);
                    if page.cid == content.preferred_cid {
                        preferred_id = id.clone();
                    }
                    let view = PageView {
                        id: id.clone(),
                        cid: page.cid.clone(),
                        title: page.title.clone(),
                        index: page.index,
                        duration: page.duration as f64,
                    };
                    backend.pages.insert(id, page);
                    view
                })
                .collect()
        });
        Ok(ContentView {
            interactive,
            preferred_id,
            title: content.title,
            cover: content.cover,
            description: content.description,
            pages,
        })
    }
    /// Discard handles no longer used by the form or by a queued retry.
    pub async fn release_pages(this: Instance<Self>, ids: Vec<String>) -> Result<(), String> {
        this.with_mut(|backend| {
            for id in ids {
                backend.pages.remove(&id);
            }
        });
        Ok(())
    }
    /// Queries available quality choices only when media was requested.
    pub async fn prepare(
        this: Instance<Self>,
        page_id: String,
        selection: Selection,
    ) -> Result<PreparedView, String> {
        let engine = handle(&this)?;
        let page = this
            .with(|s| s.pages.get(&page_id).cloned())
            .ok_or_else(|| "请重新解析内容".to_string())?;
        let p = work(async move { engine.prepare(page, selection.into()).await }).await?;
        Ok(PreparedView {
            qualities: p
                .qualities
                .into_iter()
                .map(|q| QualityView {
                    id: q.id,
                    label: q.label,
                    codec: q.codec,
                    codec_label: q.codec_label,
                })
                .collect(),
            audio_available: p.audio_available,
            transport: p.transport,
        })
    }
    /// Commits a confirmed plan before handing it to the download workers.
    pub async fn enqueue(
        this: Instance<Self>,
        page_id: String,
        selection: Selection,
        quality: u32,
        codec: u32,
    ) -> Result<String, String> {
        let engine = handle(&this)?;
        let page = this
            .with(|s| s.pages.get(&page_id).cloned())
            .ok_or_else(|| "请重新解析内容".to_string())?;
        work(async move { engine.enqueue(page, selection.into(), quality, codec).await }).await
    }
    /// Match a batch against local history, without exposing output paths.
    pub async fn existing(
        this: Instance<Self>,
        requests: Vec<ExistingRequest>,
        selection: Selection,
    ) -> Result<Vec<String>, String> {
        let engine = handle(&this)?;
        let requests = this.with(|backend| {
            requests
                .into_iter()
                .map(|request| {
                    let page = backend
                        .pages
                        .get(&request.page_id)
                        .ok_or_else(|| "请重新解析内容".to_string())?;
                    Ok((page.cid.clone(), request.quality, request.codec))
                })
                .collect::<Result<Vec<_>, String>>()
        })?;
        work(async move { engine.existing(requests, selection.into()).await }).await
    }

    /// Force only bypasses existing completed files, never active downloads.
    pub async fn enqueue_checked(
        this: Instance<Self>,
        page_id: String,
        selection: Selection,
        quality: u32,
        codec: u32,
        force: bool,
    ) -> Result<String, String> {
        let engine = handle(&this)?;
        let page = this
            .with(|s| s.pages.get(&page_id).cloned())
            .ok_or_else(|| "请重新解析内容".to_string())?;
        work(async move {
            engine
                .enqueue_checked(page, selection.into(), quality, codec, force)
                .await
        })
        .await
    }

    /// Freeze group membership before presenting a destructive confirmation.
    pub async fn group_members(this: Instance<Self>, group: String) -> Result<Vec<String>, String> {
        let engine = handle(&this)?;
        work(async move { engine.group_ids(&group).await }).await
    }

    /// Apply a command to a frozen selection or to all members of a single source.
    pub async fn control_tasks(
        this: Instance<Self>,
        command: String,
        ids: Vec<String>,
        group: String,
    ) -> Result<BatchResultView, String> {
        use downkyi_core::engine::{BatchResult, TaskAction};
        let engine = handle(&this)?;
        work(async move {
            let targets: HashSet<_> = if group.is_empty() {
                ids
            } else {
                engine.group_ids(&group).await?
            }
            .into_iter()
            .collect();
            let result = match command.as_str() {
                "first" => engine.move_first(&targets).await?,
                "remove" => {
                    let mut result = BatchResult::default();
                    for id in targets {
                        match engine.remove(&id).await {
                            Ok(()) => result.changed += 1,
                            Err(downkyi_core::Error::Cancelled) => {
                                return Err(downkyi_core::Error::Cancelled);
                            }
                            Err(e) => result.errors.push(e.to_string()),
                        }
                    }
                    result
                }
                cmd => {
                    let action = match cmd {
                        "pause" => TaskAction::Pause,
                        "start" => TaskAction::Start,
                        "retry" => TaskAction::Retry,
                        _ => {
                            return Err(downkyi_core::Error::Invalid(
                                "当前任务状态不允许此操作".into(),
                            ));
                        }
                    };
                    engine.control(action, Some(&targets)).await?
                }
            };
            Ok(BatchResultView {
                changed: result.changed,
                errors: result.errors,
            })
        })
        .await
    }

    /// Requests pause and waits for the durable command to commit.
    pub async fn pause(this: Instance<Self>, id: String) -> Result<(), String> {
        let e = handle(&this)?;
        work(async move { e.pause(&id).await }).await
    }
    /// Resumes a paused task or retries a failed task.
    pub async fn resume(this: Instance<Self>, id: String) -> Result<(), String> {
        let e = handle(&this)?;
        work(async move { e.resume(&id).await }).await
    }
    /// Pauses every queued or downloading task, including filtered-out tasks.
    pub async fn pause_all(this: Instance<Self>) -> Result<BatchResultView, String> {
        bulk(&this, downkyi_core::engine::TaskAction::Pause).await
    }
    /// Starts every paused task. Failed tasks have their own retry command.
    pub async fn start_all(this: Instance<Self>) -> Result<BatchResultView, String> {
        bulk(&this, downkyi_core::engine::TaskAction::Start).await
    }
    /// Retries every failed task without restarting completed downloads.
    pub async fn retry_failed(this: Instance<Self>) -> Result<BatchResultView, String> {
        bulk(&this, downkyi_core::engine::TaskAction::Retry).await
    }
    /// Stops unfinished work, removes its private files, and removes the record.
    pub async fn remove(this: Instance<Self>, id: String) -> Result<(), String> {
        let e = handle(&this)?;
        work(async move { e.remove(&id).await }).await
    }
    /// Persists validated settings. Concurrency applies at next application start.
    pub async fn save_settings(this: Instance<Self>, settings: SettingsView) -> Result<(), String> {
        let e = handle(&this)?;
        work(async move {
            e.save_settings(model::Settings {
                proxy: Route::parse(&settings.proxy_mode, &settings.proxy_address)?,
                defaults: settings.defaults.into(),
                preferred_quality: settings.preferred_quality,
                preferred_codec: settings.preferred_codec,
                dynamic_range: settings.dynamic_range,
                connections: settings.connections,
                global_limit: settings.global_limit,
                task_limit: settings.task_limit,
                output_dir: settings.output_dir.into(),
                max_downloads: settings.max_downloads as usize,
                group_by_title: settings.group_by_title,
                naming_template: settings.naming_template,
                embed_cover: settings.embed_cover,
                auto_quality: settings.auto_quality,
                check_updates_on_launch: settings.check_updates_on_launch,
                notify_completed: settings.notify_completed,
            })
            .await
        })
        .await
    }
    /// Reads the user's saved appearance preference (system, light or dark).
    pub async fn appearance(this: Instance<Self>) -> Result<String, String> {
        let e = handle(&this)?;
        work(async move { e.appearance().await }).await
    }
    /// Saves the appearance independently of the download settings form.
    pub async fn set_appearance(this: Instance<Self>, mode: String) -> Result<(), String> {
        let e = handle(&this)?;
        work(async move { e.set_appearance(&mode).await }).await
    }
    /// Reads the language preference, defaulting to the system languages.
    pub async fn language(this: Instance<Self>) -> Result<String, String> {
        let e = handle(&this)?;
        work(async move { e.language().await }).await
    }
    /// Persists a language change independently of the download settings form.
    pub async fn set_language(this: Instance<Self>, language: String) -> Result<(), String> {
        let e = handle(&this)?;
        work(async move { e.set_language(&language).await }).await
    }
    /// Verifies a pasted Cookie before replacing saved credentials.
    pub async fn login(this: Instance<Self>, cookie: String) -> Result<(), String> {
        let e = handle(&this)?;
        work(async move { e.login(cookie).await.map(|_| ()) }).await
    }
    /// Removes saved login credentials.
    pub async fn logout(this: Instance<Self>) -> Result<(), String> {
        let e = handle(&this)?;
        work(async move { e.logout().await }).await
    }
    /// Checks saved credentials against Bilibili.
    pub async fn refresh_session(this: Instance<Self>) -> Result<(), String> {
        let e = handle(&this)?;
        work(async move { e.refresh_session().await.map(|_| ()) }).await
    }
    /// Generates a QR login image in the application's private cache.
    pub async fn begin_qr(this: Instance<Self>) -> Result<QrView, String> {
        let e = handle(&this)?;
        let (key, file) = work(async move {
            let qr = e.begin_qr().await?;
            let code = qrcode::QrCode::new(qr.url.as_bytes())
                .map_err(|_| downkyi_core::Error::Protocol("无法生成二维码".into()))?;
            let svg = code
                .render::<qrcode::render::svg::Color>()
                .min_dimensions(240, 240)
                .build();
            let mut file = tempfile::Builder::new()
                .prefix("downkyi-login-")
                .suffix(".svg")
                .tempfile()?;
            std::io::Write::write_all(file.as_file_mut(), svg.as_bytes())?;
            Ok((qr.key, file))
        })
        .await?;
        let image = url::Url::from_file_path(file.path())
            .map_err(|_| "二维码路径不正确".to_string())?
            .to_string();
        this.with_mut(|backend| backend.qr_image = Some(file));
        Ok(QrView { key, image })
    }
    /// Polls a QR challenge and saves credentials only after verification.
    pub async fn poll_qr(this: Instance<Self>, key: String) -> Result<u32, String> {
        let e = handle(&this)?;
        work(async move { e.poll_qr(&key).await }).await
    }
    /// Probes or processes local media with bundled tools.
    pub async fn run_tool(
        this: Instance<Self>,
        request: ToolRequest,
    ) -> Result<ToolResult, String> {
        let engine = handle(&this)?;
        work(async move {
            let report = engine
                .run_tool(downkyi_core::media::toolbox::Request {
                    action: request.action,
                    source: request.source.into(),
                    audio: request.audio.into(),
                    folder: request.folder.into(),
                    format: request.format,
                })
                .await?;
            let format = &report.info["format"];
            let mut summary = Vec::new();
            if let Some(name) = format["format_name"].as_str() {
                summary.push(match name {
                    "mov,mp4,m4a,3gp,3g2,mj2" => "MP4 / QuickTime".into(),
                    "matroska,webm" => "Matroska / WebM".into(),
                    other => other.to_ascii_uppercase(),
                });
            }
            for (key, scale, unit) in [
                ("duration", 1., "s"),
                ("size", 1048576., "MiB"),
                ("bit_rate", 1000., "kb/s"),
            ] {
                if let Some(n) = format[key].as_str().and_then(|s| s.parse::<f64>().ok()) {
                    summary.push(format!("{:.2} {unit}", n / scale));
                }
            }
            Ok(ToolResult {
                summary: summary.join(" · "),
                video: report.tracks("video"),
                audio: report.tracks("audio"),
                files: report
                    .files
                    .into_iter()
                    .map(|p| p.to_string_lossy().into_owned())
                    .collect(),
            })
        })
        .await
    }
    /// Stop the active local process and discard unfinished files.
    pub async fn cancel_tool(this: Instance<Self>) -> Result<(), String> {
        let e = handle(&this)?;
        work(async move {
            e.cancel_tool().await;
            Ok(())
        })
        .await
    }
    /// Writes a bounded, allowlisted session report to a chosen folder.
    pub async fn export_diagnostics(
        this: Instance<Self>,
        folder: String,
    ) -> Result<String, String> {
        let e = handle(&this)?;
        work(async move {
            Ok(e.export_diagnostics(folder.into())
                .await?
                .to_string_lossy()
                .into_owned())
        })
        .await
    }
    /// Saves checkpoints and stops workers before normal application exit.
    pub async fn shutdown(this: Instance<Self>) -> Result<(), String> {
        let e = handle(&this)?;
        work(async move { e.shutdown().await }).await
    }
}

async fn bulk(
    this: &Instance<Backend>,
    action: downkyi_core::engine::TaskAction,
) -> Result<BatchResultView, String> {
    let engine = handle(this)?;
    let result = work(async move { engine.control_all(action).await }).await?;
    Ok(BatchResultView {
        changed: result.changed,
        errors: result.errors,
    })
}

/// Platform window appearance, file dialogs and file-manager commands.
#[module]
pub struct Desktop;
#[module]
impl Desktop {
    /// Validate an explicit proxy with the same rules as saving.
    pub fn valid_proxy(address: String) -> bool {
        Route::parse("custom", &address).is_ok()
    }
    /// Probe a draft network setting without the saved login.
    pub async fn test_proxy(mode: String, address: String) -> Result<u32, String> {
        work(async move { Route::parse(&mode, &address)?.probe().await }).await
    }
    /// Select a published item in the system file manager.
    pub async fn reveal_file(path: String) -> Result<(), String> {
        reveal_path(std::path::PathBuf::from(path)).await
    }

    /// Convert a public video identifier locally. An empty string denotes invalid input.
    pub fn convert_id(input: String) -> String {
        downkyi_core::video_id::convert(&input).unwrap_or_default()
    }
    /// Render a representative download using the same rules as admission.
    pub fn preview_name(template: String, group: bool) -> Result<String, String> {
        downkyi_core::naming::preview(&template, group).map_err(|e| e.to_string())
    }
    /// Extends NSH's content appearance to the native macOS window frame.
    pub fn set_window_appearance(mode: String, cx: &mut ModuleCx) {
        #[cfg(target_os = "macos")]
        drop(cx.run_on_main_thread(move || {
            use objc2::MainThreadMarker;
            use objc2_app_kit::{
                NSAppearance, NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSApplication,
            };

            let Some(main) = MainThreadMarker::new() else {
                return;
            };
            // NSH sets the main content view's appearance. The native title
            // bar also needs the application appearance to follow this choice.
            let appearance = match mode.as_str() {
                // SAFETY: these are immutable AppKit appearance-name constants.
                "dark" => NSAppearance::appearanceNamed(unsafe { NSAppearanceNameDarkAqua }),
                "light" => NSAppearance::appearanceNamed(unsafe { NSAppearanceNameAqua }),
                "system" => None,
                _ => return,
            };
            NSApplication::sharedApplication(main).setAppearance(appearance.as_deref());
        }));
        #[cfg(not(target_os = "macos"))]
        let _ = (mode, cx);
    }

    /// Opens a local output directory in the platform's file manager.
    pub async fn open_directory(path: String) -> Result<(), String> {
        open_path(std::path::PathBuf::from(path)).await
    }
    /// Shows a native output-directory picker, or null when canceled.
    pub async fn choose_directory() -> Result<Option<String>, String> {
        let picked = file_dialog().open_folder().await?;
        Ok(picked.map(|p| p.to_string_lossy().into_owned()))
    }
}
