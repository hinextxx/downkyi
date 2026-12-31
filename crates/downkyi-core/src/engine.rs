mod matching;
mod queue;

use crate::{
    Error, Result,
    artifacts::{self, output},
    bilibili::{Bilibili, Playback, Session, Stream, select_subtitles},
    interactive, media,
    model::*,
    naming,
    pacing::{Bandwidth, Flow},
    storage::Store,
    transfer,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
    time::Duration,
};
use tokio::{
    fs,
    sync::{Mutex, Notify, RwLock},
};
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreparedPage {
    pub page: ContentPage,
    pub qualities: Vec<Quality>,
    pub audio_available: bool,
    pub transport: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot<T = Task> {
    pub tasks: Vec<T>,
    pub revision: u32,
    pub completed: u32,
    pub settings: Settings,
    pub session: Session,
}

#[derive(Clone, Copy)]
pub enum TaskAction {
    Pause,
    Start,
    Retry,
}
impl TaskAction {
    fn accepts(self, phase: Phase) -> bool {
        match self {
            Self::Pause => matches!(phase, Phase::Queued | Phase::Downloading),
            Self::Start => phase == Phase::Paused,
            Self::Retry => phase == Phase::Failed,
        }
    }
}
#[derive(Default)]
pub struct BatchResult {
    pub changed: u32,
    pub errors: Vec<String>,
}

#[derive(Default)]
struct Outputs {
    files: Vec<Publication>,
    absent: Vec<&'static str>,
    subtitle: Option<String>,
    comments: Vec<serde_json::Value>,
}

pub struct Engine {
    diagnostics: crate::diagnostics::Diagnostics,
    tool: Mutex<Option<CancellationToken>>,
    store: Mutex<Store>,
    tasks: Arc<RwLock<BTreeMap<String, Task>>>,
    revision: AtomicU32,
    settings: RwLock<Settings>,
    session: RwLock<Session>,
    account: String,
    auth: Mutex<()>,
    operations: RwLock<()>,
    commands: Mutex<()>,
    pub bilibili: Bilibili,
    controls: Mutex<HashMap<String, CancellationToken>>,
    bandwidth: Arc<Bandwidth>,
    available: Arc<Notify>,
    completed: AtomicU32,
    stopped: Notify,
    shutdown: CancellationToken,
}

impl Engine {
    pub async fn open(directory: &Path) -> Result<Arc<Self>> {
        fs::create_dir_all(directory).await?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(directory, std::fs::Permissions::from_mode(0o700)).await?;
        }
        let store = Store::open(&directory.join("downkyi.db")).await?;
        let settings: Settings = store.get("settings").await?.unwrap_or_default();
        let account: String = match store.get::<String>("login.account").await? {
            Some(value) => value,
            None => {
                let value = uuid::Uuid::new_v4().to_string();
                store.set("login.account", &value).await?;
                value
            }
        };
        let mut session = Session::default();
        let cookie = if store.get::<bool>("login.saved").await?.unwrap_or(false) {
            match crate::credentials::read(account.clone()).await {
                Ok(cookie) if !cookie.is_empty() => {
                    session.persistence = "restoring".into();
                    cookie
                }
                Ok(_) => {
                    store.record_login(false).await?;
                    String::new()
                }
                Err(_) => {
                    // A locked vault must not prevent access to local downloads.
                    session.persistence = "locked".into();
                    String::new()
                }
            }
        } else {
            String::new()
        };
        let bilibili = Bilibili::with_route(cookie, &settings.proxy)?;
        let mut tasks = BTreeMap::new();
        // Only a commit interrupted before staging cleanup needs its files revisited.
        let mut after = String::new();
        loop {
            let pending = store.cleanup_batch(&after).await?;
            if pending.is_empty() {
                break;
            }
            let mut cleaned = Vec::new();
            for task in &pending {
                if clean_staging(task).await {
                    cleaned.push(task.id.as_str());
                }
                after.clone_from(&task.id);
            }
            store.clear_cleanup(&cleaned).await?;
        }
        for mut task in store.live().await? {
            if task.phase == Phase::Downloading {
                task.transition(Phase::Pausing)?;
            }
            if task.phase == Phase::Pausing {
                task.transition(Phase::Paused)?;
                task.status = "上次下载中断，可继续下载".into();
                store.save(&mut task).await?;
            }
            tasks.insert(task.id.clone(), task);
        }
        let workers = settings.max_downloads.clamp(1, 16);
        let bandwidth = Arc::new(Bandwidth::default());
        bandwidth.set(settings.global_limit, settings.task_limit);
        let engine = Arc::new(Self {
            bandwidth,
            diagnostics: Default::default(),
            tool: Mutex::new(None),
            store: Mutex::new(store),
            tasks: Arc::new(RwLock::new(tasks)),
            revision: AtomicU32::new(0),
            settings: RwLock::new(settings),
            session: RwLock::new(session),
            account,
            auth: Mutex::new(()),
            operations: RwLock::new(()),
            commands: Mutex::new(()),
            bilibili,
            controls: Mutex::new(HashMap::new()),
            available: Arc::new(Notify::new()),
            completed: AtomicU32::new(0),
            stopped: Notify::new(),
            shutdown: CancellationToken::new(),
        });
        engine.start_workers(workers);
        Ok(engine)
    }
    /// The live queue only. Read completed records by id or through task_page.
    pub async fn snapshot(&self) -> Snapshot {
        self.project(Task::clone).await
    }

    pub async fn task(&self, id: &str) -> Result<Task> {
        if let Some(t) = self.tasks.read().await.get(id) {
            return Ok(t.clone());
        }
        self.store.lock().await.task(id).await
    }

    pub async fn task_page(
        &self,
        query: &str,
        phase: &str,
        oldest: bool,
        offset: u32,
        limit: u32,
    ) -> Result<(Vec<Task>, u32)> {
        let store = self.store.lock().await;
        let (mut page, total) = store.task_page(query, phase, oldest, offset, limit).await?;
        // Hold the same writer lock until phases and volatile progress agree.
        let tasks = self.tasks.read().await;
        for row in &mut page {
            if let Some(live) = tasks.get(&row.id) {
                *row = live.clone();
            }
        }
        Ok((page, total))
    }

    pub async fn group_ids(&self, group: &str) -> Result<Vec<String>> {
        self.store.lock().await.group_ids(group).await
    }

    pub async fn group_counts(&self, groups: &[String]) -> Result<HashMap<String, (u32, u32)>> {
        self.store.lock().await.group_counts(groups).await
    }

    pub async fn existing_tasks(&self, cids: &[String]) -> Result<Vec<Task>> {
        self.store.lock().await.existing_tasks(cids).await
    }

    /// Polling a list should not copy playlists, staging paths and file manifests.
    pub async fn project<T>(&self, project: impl Fn(&Task) -> T) -> Snapshot<T> {
        let (tasks, revision, completed) = {
            let store = self.tasks.read().await;
            let mut rows: Vec<_> = store.values().collect();
            rows.sort_by_key(|t| std::cmp::Reverse(t.created_at));
            (
                rows.into_iter().map(project).collect(),
                self.revision.load(Ordering::Relaxed),
                self.completed.load(Ordering::Relaxed),
            )
        };
        Snapshot {
            revision,
            completed,
            tasks,
            settings: self.settings.read().await.clone(),
            session: self.session.read().await.clone(),
        }
    }
    // The task lock also protects the revision. Only durable changes invalidate
    // the list, so progress polling can look up just the active IDs.
    async fn replace_task(&self, task: &Task) {
        let mut tasks = self.tasks.write().await;
        if matches!(task.phase, Phase::Completed | Phase::Deleted) {
            tasks.remove(&task.id);
            if task.phase == Phase::Completed {
                self.completed.fetch_add(1, Ordering::Relaxed);
            }
        } else {
            tasks.insert(task.id.clone(), task.clone());
        }
        self.revision.fetch_add(1, Ordering::Relaxed);
    }

    pub async fn progress<T>(
        &self,
        revision: u32,
        ids: &[String],
        project: impl Fn(&Task) -> T,
    ) -> Option<Vec<T>> {
        let tasks = self.tasks.read().await;
        if self.revision.load(Ordering::Relaxed) != revision {
            return None;
        }
        ids.iter()
            .map(|id| {
                tasks
                    .get(id)
                    .filter(|t| t.phase == Phase::Downloading)
                    .map(&project)
            })
            .collect()
    }

    async fn change(&self, id: &str, edit: impl FnOnce(&mut Task) -> Result<()>) -> Result<Task> {
        let store = self.store.lock().await;
        let mut candidate = self
            .tasks
            .read()
            .await
            .get(id)
            .cloned()
            .ok_or_else(|| Error::Invalid("任务不存在".into()))?;
        let previous = candidate.phase;
        edit(&mut candidate)?;
        candidate.updated_at = now_ms();
        if candidate.phase == Phase::Deleted {
            store.delete(&mut candidate).await?;
        } else {
            store.save(&mut candidate).await?;
        }
        self.replace_task(&candidate).await;
        if previous != candidate.phase {
            self.diagnostics.record(candidate.phase.as_str(), None);
        }
        Ok(candidate)
    }
    pub async fn resolve(&self, input: &str) -> Result<Content> {
        let result = tokio::select! {_=self.shutdown.cancelled()=>Err(Error::Cancelled),result=self.bilibili.resolve(input)=>result};
        self.diagnostics.observe("resolve", result)
    }
    pub async fn library_page(
        &self,
        kind: &str,
        target: &str,
        cursor: &str,
    ) -> Result<crate::library::Page> {
        let mid = self.session.read().await.mid.clone();
        if mid.is_empty() && !matches!(kind, "folder" | "space") {
            return Err(Error::Invalid("请先登录 Bilibili".into()));
        }
        let result = tokio::select! {
            _=self.shutdown.cancelled()=>return Err(Error::Cancelled),
            result=self.bilibili.library_page(kind,target,&mid,cursor)=>result,
        };
        self.diagnostics.record("library", result.as_ref().err());
        let _auth = self.auth.lock().await;
        if mid != self.session.read().await.mid {
            return Err(Error::Cancelled);
        }
        if matches!(result, Err(Error::Api { code: -101, .. })) && !mid.is_empty() {
            *self.session.write().await = Session {
                persistence: "expired".into(),
                ..Session::default()
            };
        }
        result
    }
    pub async fn prepare(
        &self,
        page: ContentPage,
        selection: ContentSelection,
    ) -> Result<PreparedPage> {
        let _operation = self.operation().await?;
        selection.validate()?;
        if page.cid.parse::<u64>().ok().filter(|n| *n > 0).is_none() {
            return Err(Error::Invalid("分集 CID 不正确".into()));
        }
        if !selection.has_media() {
            return Ok(PreparedPage {
                page,
                qualities: Vec::new(),
                audio_available: false,
                transport: "none".into(),
            });
        }
        let playback = tokio::select! {_=self.shutdown.cancelled()=>return Err(Error::Cancelled),result=self.bilibili.discover(&page)=>result};
        let playback = self.diagnostics.observe("prepare", playback)?;
        Ok(PreparedPage {
            page,
            qualities: playback.qualities,
            audio_available: !playback.audio.is_empty() || !playback.durl.is_empty(),
            transport: if playback.video.is_empty() && playback.audio.is_empty() {
                "durl"
            } else {
                "dash"
            }
            .into(),
        })
    }
    pub async fn enqueue(
        self: &Arc<Self>,
        page: ContentPage,
        selection: ContentSelection,
        quality: u32,
        codec: u32,
    ) -> Result<String> {
        self.enqueue_checked(page, selection, quality, codec, false)
            .await
    }

    pub async fn enqueue_checked(
        self: &Arc<Self>,
        page: ContentPage,
        selection: ContentSelection,
        mut quality: u32,
        mut codec: u32,
        mut force: bool,
    ) -> Result<String> {
        let _operation = self.operation().await?;
        selection.validate()?;
        let settings = self.settings.read().await.clone();
        if page.kind == "interactive" && !selection.video {
            return Err(Error::Invalid("互动视频需要勾选视频".into()));
        }
        let mut transport = "none";
        let mut audio_quality = 0;
        let mut audio_codec = String::new();
        let mut durl_sizes = Vec::new();
        if selection.has_media() {
            let audio = selection
                .audio
                .then_some(match selection.audio_preference.as_str() {
                    "eac3" => 30250,
                    "flac" => 30251,
                    "aac" => 30280,
                    _ => 0,
                });
            let playback = tokio::select! {
                _ = self.shutdown.cancelled() => return Err(Error::Cancelled),
                result = self.bilibili.selected(&page, quality, audio) => self.diagnostics.observe("select",result)?,
            };
            transport = if playback.video.is_empty() && playback.audio.is_empty() {
                "durl"
            } else {
                "dash"
            };
            if selection.video
                && settings.auto_quality
                && !playback
                    .qualities
                    .iter()
                    .any(|q| q.id == quality && q.codec == codec)
            {
                let best = playback
                    .fallback(quality)
                    .ok_or_else(|| Error::Invalid("没有可下载的视频轨道".into()))?;
                // Consent to make an extra copy applies only to the stream shown.
                force = false;
                quality = best.id;
                codec = best.codec;
            }
            if transport == "durl" {
                durl_sizes = playback.durl.iter().map(|stream| stream.size).collect();
                if !selection.video {
                    return Err(Error::Invalid("此来源不支持仅下载音频".into()));
                }
                if playback.quality != quality || codec != 0 {
                    return Err(Error::Conflict("所选画质已不可用，请重新选择".into()));
                }
            } else {
                if selection.video
                    && !playback
                        .video
                        .iter()
                        .any(|s| s.id == quality && s.codec == codec)
                {
                    return Err(Error::Conflict("所选画质或编码已不可用，请重新选择".into()));
                }
                if selection.audio {
                    let best = playback
                        .audio
                        .iter()
                        .max_by_key(|s| {
                            (
                                s.audio_codec == selection.audio_preference,
                                match s.audio_codec.as_str() {
                                    "flac" => 3,
                                    "eac3" => 2,
                                    _ => 1,
                                },
                                s.id,
                            )
                        })
                        .ok_or_else(|| Error::Invalid("此来源没有独立音频".into()))?;
                    audio_quality = best.id;
                    audio_codec = best.audio_codec.clone();
                }
            }
        }
        let parts = naming::render(
            &settings.naming_template,
            settings.group_by_title,
            &page,
            if selection.video { quality } else { 0 },
            if selection.video { codec } else { 0 },
        )?;
        let (output_dir, stem) = naming::destination(&settings.output_dir, parts).await?;
        let mut task = Task::new(DownloadPlan {
            audio_codec,
            embed_cover: settings.embed_cover && selection.video && selection.cover,
            page,
            selection,
            quality,
            codec,
            audio_quality,
            durl_sizes,
            transport: transport.into(),
            output_dir,
            stem,
        })?;
        {
            let store = self.store.lock().await;
            // Check again after quality fallback, under the same writer lock as admission.
            Self::check_admission(&store, &task.plan, force).await?;
            self.diagnostics
                .observe("admit", store.admit(&mut task).await)?;
            self.replace_task(&task).await;
        }
        // Handoff belongs to the committed operation, not to the screen's lifetime.
        self.available.notify_one();
        Ok(task.id)
    }
    async fn run_download(self: &Arc<Self>, id: &str, cancel: &CancellationToken) {
        let result = self.execute(id, cancel).await;
        self.diagnostics.record("download", result.as_ref().err());
        let finish = self
            .change(id, |t| {
                match result {
                    Ok(()) => {
                        if matches!(t.phase, Phase::Downloading | Phase::Pausing) {
                            t.transition(Phase::Completed)?;
                            t.published = t.publications.iter().map(|p| p.target.clone()).collect();
                            if t.total > 0 {
                                t.received = t.total;
                            }
                            if !t.status.starts_with("已输出") {
                                t.status = "下载完成".into();
                            }
                        } else {
                            return Err(Error::Cancelled);
                        }
                    }
                    Err(Error::Cancelled) => {
                        if t.phase == Phase::Downloading {
                            t.transition(Phase::Pausing)?;
                        }
                        if t.phase == Phase::Pausing {
                            t.transition(Phase::Paused)?;
                            t.status = "已暂停".into();
                        }
                    }
                    Err(error) => {
                        if matches!(t.phase, Phase::Downloading | Phase::Pausing) {
                            t.transition(Phase::Failed)?;
                            t.status = "下载失败".into();
                            t.error = error.download_feedback();
                        }
                    }
                }
                Ok(())
            })
            .await;
        if let Ok(task) = finish {
            if task.phase == Phase::Completed && clean_staging(&task).await {
                let _ = self.store.lock().await.clear_cleanup(&[id]).await;
            }
        } else {
            eprintln!("Download final state could not be committed; checkpoints retained");
        }
    }

    pub async fn pause(&self, id: &str) -> Result<()> {
        let _operation = self.operation().await?;
        let _command = self.commands.lock().await;
        let token = self.controls.lock().await.get(id).cloned();
        self.change(id, |t| {
            if t.phase == Phase::Queued {
                t.transition(Phase::Paused)?;
                t.status = "已暂停".into();
            } else {
                t.transition(Phase::Pausing)?;
                t.status = "正在暂停".into();
                // The worker can checkpoint while Turso persists Pausing.
                // Its final transition is serialized by the same writer lock.
                if let Some(cancel) = &token {
                    cancel.cancel();
                }
            }
            Ok(())
        })
        .await?;
        if let Some(cancel) = token {
            cancel.cancel();
        }
        Ok(())
    }
    pub async fn resume(self: &Arc<Self>, id: &str) -> Result<()> {
        let _operation = self.operation().await?;
        let _command = self.commands.lock().await;
        let wait = async {
            loop {
                let stopped = self.stopped.notified();
                if !self.controls.lock().await.contains_key(id) {
                    break;
                }
                stopped.await;
            }
        };
        tokio::select! {
            _=self.shutdown.cancelled()=>return Err(Error::Cancelled),
            result=tokio::time::timeout(Duration::from_secs(5),wait)=>result.map_err(|_|Error::Conflict("任务仍在停止，请稍后重试".into()))?,
        }
        // Keep valid parts and finished tracks. Only a rejected checkpoint
        // is reset by download_stream, independently of other resources.
        self.change(id, |t| {
            t.transition(Phase::Queued)?;
            t.queue_order = 0;
            t.status = if t.received > 0 {
                "等待续传"
            } else {
                "等待下载"
            }
            .into();
            Ok(())
        })
        .await?;
        self.available.notify_one();
        Ok(())
    }
    pub async fn control_all(self: &Arc<Self>, action: TaskAction) -> Result<BatchResult> {
        self.control(action, None).await
    }
    pub async fn control(
        self: &Arc<Self>,
        action: TaskAction,
        ids: Option<&std::collections::HashSet<String>>,
    ) -> Result<BatchResult> {
        if self.shutdown.is_cancelled() {
            return Err(Error::Cancelled);
        }
        let targets = self
            .tasks
            .read()
            .await
            .values()
            .filter(|t| action.accepts(t.phase) && ids.is_none_or(|set| set.contains(&t.id)))
            .map(|t| (t.id.clone(), t.plan.page.title.clone()))
            .collect::<Vec<_>>();
        let mut result = BatchResult::default();
        for (id, title) in targets {
            let outcome = match action {
                TaskAction::Pause => self.pause(&id).await,
                TaskAction::Start | TaskAction::Retry => self.resume(&id).await,
            };
            match outcome {
                Ok(()) => result.changed += 1,
                Err(Error::Cancelled) => return Err(Error::Cancelled),
                Err(error) => {
                    // A worker may finish while a batch command is being applied.
                    if self
                        .tasks
                        .read()
                        .await
                        .get(&id)
                        .is_some_and(|t| action.accepts(t.phase))
                    {
                        result.errors.push(format!("{title}：{error}"));
                    }
                }
            }
        }
        Ok(result)
    }
    pub async fn remove(&self, id: &str) -> Result<()> {
        let _operation = self.operation().await?;
        let _command = self.commands.lock().await;
        if let Some(cancel) = self.controls.lock().await.get(id) {
            cancel.cancel();
        }
        while self.controls.lock().await.contains_key(id) {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        let mut task = self.task(id).await?;
        if task.phase == Phase::Completed {
            // History is evicted on completion. Remove only its record and reservations.
            let store = self.store.lock().await;
            task.transition(Phase::Deleted)?;
            store.delete(&mut task).await?;
            self.replace_task(&task).await;
            self.diagnostics.record("deleted", None);
            return Ok(());
        } else {
            for publication in &task.publications {
                if fs::try_exists(&publication.target).await? {
                    if !owned_link(&publication.staged, &publication.target).await?
                        || !artifacts::valid(&publication.staged).await?
                    {
                        return Err(Error::Conflict(
                            "输出文件已被替换，已停止删除以保留文件".into(),
                        ));
                    }
                    fs::remove_file(&publication.target).await?;
                }
            }
            if fs::try_exists(staging(&task)).await? {
                fs::remove_dir_all(staging(&task)).await?;
            }
        }
        self.change(id, |t| {
            t.transition(Phase::Deleted)?;
            Ok(())
        })
        .await?;
        Ok(())
    }
    pub async fn save_settings(&self, settings: Settings) -> Result<()> {
        let _operation = self.operation().await?;
        if !(1..=16).contains(&settings.max_downloads) || settings.output_dir.as_os_str().is_empty()
        {
            return Err(Error::Invalid("请填写有效目录和并发数".into()));
        }
        settings.defaults.validate()?;
        naming::preview(&settings.naming_template, settings.group_by_title)?;
        if !(1..=16).contains(&settings.connections)
            || settings.global_limit > 1_048_576
            || settings.task_limit > 1_048_576
            || !matches!(
                settings.preferred_quality,
                0 | 16 | 32 | 64 | 74 | 80 | 112 | 116 | 120 | 122 | 127
            )
            || !matches!(settings.preferred_codec, 0 | 7 | 12 | 13)
            || !matches!(
                settings.dynamic_range.as_str(),
                "auto" | "sdr" | "hdr" | "dolby"
            )
        {
            return Err(Error::Invalid("下载偏好无效".into()));
        }
        let store = self.store.lock().await;
        // Re-read the OS configuration on explicit save, even if the mode stayed the same.
        let clients = (settings.proxy == crate::network::Route::System
            || self.settings.read().await.proxy != settings.proxy)
            .then(|| crate::network::Clients::new(&settings.proxy))
            .transpose()?;
        store.set("settings", &settings).await?;
        if let Some(clients) = clients {
            self.bilibili.replace_clients(clients);
        }
        self.bandwidth
            .set(settings.global_limit, settings.task_limit);
        *self.settings.write().await = settings;
        Ok(())
    }
    async fn preference(&self, key: &str) -> Result<String> {
        Ok(self
            .store
            .lock()
            .await
            .get(key)
            .await?
            .unwrap_or_else(|| "system".into()))
    }
    pub async fn appearance(&self) -> Result<String> {
        self.preference("appearance").await
    }
    pub async fn language(&self) -> Result<String> {
        self.preference("language").await
    }
    pub async fn set_language(&self, language: &str) -> Result<()> {
        let _operation = self.operation().await?;
        if !matches!(language, "system" | "zh" | "zh-Hant" | "en" | "ja") {
            return Err(Error::Invalid("不支持的语言".into()));
        }
        self.store.lock().await.set("language", &language).await
    }
    pub async fn set_appearance(&self, mode: &str) -> Result<()> {
        let _operation = self.operation().await?;
        if !matches!(mode, "system" | "light" | "dark") {
            return Err(Error::Invalid("不支持的主题".into()));
        }
        self.store.lock().await.set("appearance", &mode).await
    }
    pub async fn login(&self, cookie: String) -> Result<Session> {
        let _operation = self.operation().await?;
        let _auth = self.auth.lock().await;
        self.commit_login(cookie).await
    }
    async fn commit_login(&self, cookie: String) -> Result<Session> {
        let cookie = cookie
            .trim()
            .strip_prefix("Cookie:")
            .unwrap_or(&cookie)
            .trim()
            .to_owned();
        let session = tokio::select! {_=self.shutdown.cancelled()=>return Err(Error::Cancelled),session=self.bilibili.verify_cookie(&cookie)=>session};
        let mut session = self.diagnostics.observe("verify", session)?;
        let saved =
            match crate::credentials::write(self.account.clone(), Some(cookie.clone())).await {
                Ok(()) => true,
                Err(e) => {
                    // Never silently switch back to a different saved account on restart.
                    if self
                        .store
                        .lock()
                        .await
                        .get::<bool>("login.saved")
                        .await?
                        .unwrap_or(false)
                    {
                        return Err(e);
                    }
                    false
                }
            };
        if let Err(e) = self.store.lock().await.record_login(saved).await {
            if saved {
                let _ = crate::credentials::write(self.account.clone(), None).await;
            }
            return Err(e);
        }
        session.persistence = if saved { "saved" } else { "memory" }.into();
        self.bilibili.set_cookie(cookie).await;
        self.bilibili.cancel_qr().await;
        *self.session.write().await = session.clone();
        Ok(session)
    }
    pub async fn refresh_session(&self) -> Result<Session> {
        let _operation = self.operation().await?;
        let _auth = self.auth.lock().await;
        let state = self.session.read().await.persistence.clone();
        if state == "locked" {
            self.bilibili
                .set_cookie(crate::credentials::read(self.account.clone()).await?)
                .await;
        }
        let result = tokio::select! {_=self.shutdown.cancelled()=>return Err(Error::Cancelled),session=self.bilibili.session()=>session};
        let mut session = match result {
            Ok(s) => s,
            Err(Error::Api { code: -101, .. } | Error::Invalid(_)) => Session {
                persistence: "expired".into(),
                ..Session::default()
            },
            Err(e) => {
                if matches!(state.as_str(), "restoring" | "locked") {
                    self.session.write().await.persistence = "offline".into();
                }
                return Err(e);
            }
        };
        if session.logged_in {
            session.persistence = if state == "memory" { "memory" } else { "saved" }.into();
        }
        *self.session.write().await = session.clone();
        Ok(session)
    }
    pub async fn logout(&self) -> Result<()> {
        let _operation = self.operation().await?;
        let _auth = self.auth.lock().await;
        if self
            .store
            .lock()
            .await
            .get::<bool>("login.saved")
            .await?
            .unwrap_or(false)
        {
            crate::credentials::write(self.account.clone(), None).await?;
        }
        self.store.lock().await.record_login(false).await?;
        self.bilibili.set_cookie(String::new()).await;
        self.bilibili.cancel_qr().await;
        *self.session.write().await = Session::default();
        Ok(())
    }
    pub async fn begin_qr(&self) -> Result<crate::bilibili::QrLogin> {
        let _operation = self.operation().await?;
        let _auth = self.auth.lock().await;
        tokio::select! {_=self.shutdown.cancelled()=>Err(Error::Cancelled),result=self.bilibili.begin_qr()=>result}
    }
    pub async fn poll_qr(&self, key: &str) -> Result<u32> {
        let _operation = self.operation().await?;
        let _auth = self.auth.lock().await;
        let (code, cookie) = tokio::select! {_=self.shutdown.cancelled()=>return Err(Error::Cancelled),result=self.bilibili.poll_qr(key)=>result.inspect_err(|e|self.diagnostics.record("qr",Some(e)))?};
        if let Some(cookie) = cookie {
            self.commit_login(cookie).await?;
        }
        Ok(code)
    }
    pub async fn run_tool(&self, req: media::toolbox::Request) -> Result<media::toolbox::Report> {
        let _operation = self.operation().await?;
        let cancel = self.shutdown.child_token();
        {
            let mut job = self.tool.lock().await;
            if job.is_some() {
                return Err(Error::Conflict("媒体工具正在运行".into()));
            }
            *job = Some(cancel.clone());
        }
        let result = media::toolbox::execute(req, &cancel).await;
        self.tool.lock().await.take();
        self.diagnostics.observe("tool", result)
    }

    pub async fn cancel_tool(&self) {
        if let Some(job) = self.tool.lock().await.as_ref() {
            job.cancel();
        }
    }

    pub async fn export_diagnostics(&self, folder: PathBuf) -> Result<PathBuf> {
        let _operation = self.operation().await?;
        let settings = self.settings.read().await.clone();
        let data = self
            .diagnostics
            .report(&settings, self.store.lock().await.phase_counts().await?);
        tokio::task::spawn_blocking(move || crate::diagnostics::save(&folder, data))
            .await
            .map_err(|_| Error::Invalid("后台任务意外结束".into()))?
    }

    pub fn cancel_all(&self) {
        self.shutdown.cancel();
    }
    async fn operation(&self) -> Result<tokio::sync::RwLockReadGuard<'_, ()>> {
        let operation = self.operations.read().await;
        if self.shutdown.is_cancelled() {
            return Err(Error::Cancelled);
        }
        Ok(operation)
    }
    pub async fn shutdown(&self) -> Result<()> {
        self.shutdown.cancel();
        let wait = async {
            // Drain admitted commands before observing the worker registry as empty.
            let _operations = self.operations.write().await;
            loop {
                let notified = self.stopped.notified();
                if self.controls.lock().await.is_empty() {
                    break;
                }
                notified.await;
            }
            let _auth = self.auth.lock().await;
        };
        tokio::time::timeout(Duration::from_secs(20), wait)
            .await
            .map_err(|_| Error::Conflict("下载器仍在停止，检查点会在下次启动时恢复".into()))?;
        Ok(())
    }

    async fn execute(self: &Arc<Self>, id: &str, cancel: &CancellationToken) -> Result<()> {
        let task = self
            .tasks
            .read()
            .await
            .get(id)
            .cloned()
            .ok_or_else(|| Error::Invalid("任务不存在".into()))?;
        let dir = staging(&task);
        artifacts::directory(dir.parent().unwrap()).await?;
        artifacts::directory(&dir).await?;
        let plan = &task.plan;
        let story = plan.page.kind == "interactive";
        if story {
            let root = plan.output_dir.join(&plan.stem);
            artifacts::directory(&root).await?;
            artifacts::directory(&root.join("videos")).await?;
        }
        // A complete intent can be delivered offline, even after a crash
        // between creating the first link and committing the final task state.
        if !task.publications.is_empty() {
            let mut ready = true;
            for file in &task.publications {
                if cancel.is_cancelled() {
                    return Err(Error::Cancelled);
                }
                if !file.staged.starts_with(&dir) || !file.target.starts_with(&plan.output_dir) {
                    return Err(Error::Conflict("任务文件不在保存目录内".into()));
                }
                if !artifacts::valid(&file.staged).await? {
                    if fs::try_exists(&file.target).await? {
                        return Err(Error::Conflict("已发布文件被修改，已停止覆盖".into()));
                    }
                    ready = false;
                }
            }
            if ready {
                return self.publish(&task.publications, cancel).await;
            }
        }
        let mut outputs = if story {
            self.story(id, plan, &dir, cancel).await?
        } else {
            self.stage_page(id, plan, &dir, false, cancel).await?
        };
        if plan.selection.nfo {
            let staged = dir.join("metadata.nfo");
            if !artifacts::valid(&staged).await? {
                artifacts::write(&staged, naming::nfo(&plan.page)).await?;
            }
            let target = if story {
                plan.output_dir.join(&plan.stem).join("movie.nfo")
            } else {
                plan.output_dir.join(format!("{}.nfo", plan.stem))
            };
            // Keep the interactive index last in publication order.
            outputs.files.insert(0, output(staged, target));
        }
        if outputs.files.is_empty() {
            return Err(Error::Invalid("所选内容没有可输出资源".into()));
        }
        let mut targets = std::collections::HashSet::new();
        for file in &outputs.files {
            if !targets.insert(file.target.to_string_lossy().to_lowercase()) {
                return Err(Error::Conflict("下载内容包含同名文件".into()));
            }
        }
        // Commit all destinations before exposing any output. The index of a
        // branching video is deliberately the last link.
        let committed = self
            .change(id, |t| {
                t.publications = outputs.files;
                t.status = if outputs.absent.is_empty() {
                    "正在发布文件".into()
                } else {
                    format!("已输出可用内容；无{}", outputs.absent.join("、"))
                };
                Ok(())
            })
            .await?;
        self.publish(&committed.publications, cancel).await
    }

    // Transient stages, like byte counters, do not require database commits.
    async fn stage(&self, id: &str, label: &str) {
        if let Some(t) = self.tasks.write().await.get_mut(id)
            && t.phase == Phase::Downloading
        {
            t.status = label.into();
            t.speed = None;
        }
    }

    async fn stage_page(
        self: &Arc<Self>,
        id: &str,
        plan: &DownloadPlan,
        dir: &Path,
        story: bool,
        cancel: &CancellationToken,
    ) -> Result<Outputs> {
        let mut out = Outputs::default();
        let mut cover = None;
        if plan.selection.cover {
            if plan.page.cover.is_empty() {
                out.absent.push("封面");
            } else {
                let path = dir.join("cover.jpg");
                if !artifacts::valid(&path).await? {
                    self.stage(id, "正在下载封面").await;
                    let url = crate::bilibili::secure_resource_url(&plan.page.cover)?;
                    let client = self.bilibili.transfer_client();
                    let fetch = || async {
                        let response = transfer::get(&client, &url, None, "").await?;
                        crate::bilibili::bounded_bytes(response, 20 * 1024 * 1024).await
                    };
                    let bytes = tokio::select! {
                        _=cancel.cancelled()=>return Err(Error::Cancelled),
                        result=async {match fetch().await {Err(Error::Network(_))=>fetch().await,other=>other}}=>result?
                    };
                    let output = media::jpeg(&bytes, dir, cancel).await?;

                    artifacts::verify(&output).await?;
                }
                let target = if story {
                    plan.output_dir.parent().unwrap().join("cover.jpg")
                } else {
                    plan.output_dir.join(format!("{}.jpg", plan.stem))
                };
                out.files.push(output(path.clone(), target));
                if plan.embed_cover {
                    cover = Some(path)
                }
            }
        }
        if plan.selection.has_media() {
            let output = dir.join(format!("media.{}", plan.media_extension()));
            if !artifacts::valid(&output).await? {
                let video = dir.join("video.bin");
                let audio = dir.join("audio.bin");
                let segments = self.download_media(id, plan, dir, cancel).await?;
                if cancel.is_cancelled() {
                    return Err(Error::Cancelled);
                }
                self.stage(id, "正在合并并校验媒体").await;
                media::mux(
                    plan.selection.video.then_some(video.as_path()),
                    plan.selection.audio.then_some(audio.as_path()),
                    &segments,
                    cover.as_deref(),
                    &output,
                    &plan.selection,
                    cancel,
                )
                .await?;
                artifacts::verify(&output).await?;
            }
            out.files.push(artifacts::output(output, plan.media_path()));
        }
        if plan.selection.subtitle {
            self.stage(id, "正在处理字幕").await;
            let subtitles = tokio::select! {_=cancel.cancelled()=>return Err(Error::Cancelled),result=self.bilibili.subtitles(&plan.page)=>result?};
            let mut names = std::collections::HashSet::new();
            for subtitle in select_subtitles(subtitles, &plan.selection) {
                let lang = safe_filename(&subtitle.language);
                let lang = &lang[..lang.floor_char_boundary(48)];
                let mut name = format!("{}.{lang}.srt", plan.stem);
                let mut i = 1;
                while !names.insert(name.to_lowercase()) {
                    i += 1;
                    name = format!("{}.{lang}.{i}.srt", plan.stem);
                }
                let path = dir.join(&name);
                if !artifacts::valid(&path).await? {
                    let data = tokio::select! {_=cancel.cancelled()=>return Err(Error::Cancelled),result=self.bilibili.public_json(&subtitle.url)=>result?};
                    let text = media::srt(&data)?;
                    if text.is_empty() {
                        continue;
                    }
                    artifacts::write(&path, text).await?;
                }
                if story && out.subtitle.is_none() {
                    out.subtitle = Some(fs::read_to_string(&path).await?)
                }
                out.files.push(output(path, plan.output_dir.join(name)));
            }
            if !out
                .files
                .iter()
                .any(|f| f.target.extension().is_some_and(|x| x == "srt"))
            {
                out.absent.push("字幕")
            }
        }
        if plan.selection.danmaku {
            self.stage(id, "正在处理弹幕").await;
            let player_comments = dir.join("comments.json");
            let load_comments = story && !artifacts::valid(&player_comments).await?;
            if story && !load_comments {
                out.comments = serde_json::from_slice(&fs::read(&player_comments).await?)?;
            }
            let mut comments = None;
            for &ext in plan.selection.danmaku_formats() {
                let name = format!("{}.{ext}", plan.stem);
                let path = dir.join(&name);
                let ready = artifacts::valid(&path).await?;
                if (!ready || load_comments) && comments.is_none() {
                    let list = tokio::select! {_=cancel.cancelled()=>return Err(Error::Cancelled),result=crate::danmaku::fetch(&self.bilibili,&plan.page.cid)=>result?};
                    if story {
                        out.comments=list.iter()
                            .filter(|c|c.progress>=0 && (1..=6).contains(&c.mode) && c.color<=0xffffff)
                            .map(|c|serde_json::json!({
                                "time":c.progress as f64/1000.0,"text":c.text,"mode":c.mode,"color":c.color
                            })).collect();
                        artifacts::write(&player_comments, serde_json::to_vec(&out.comments)?)
                            .await?;
                    }
                    comments = Some(list);
                }
                if !ready {
                    let list = comments.as_deref().unwrap_or_default();
                    if list.is_empty() {
                        out.absent.push("弹幕");
                        continue;
                    }
                    let text = if ext == "xml" {
                        crate::danmaku::xml(list, cancel)?
                    } else {
                        crate::danmaku::ass(list, cancel)?
                    };
                    artifacts::write(&path, text).await?;
                }
                out.files.push(output(path, plan.output_dir.join(name)));
            }
        }
        Ok(out)
    }

    async fn story(
        self: &Arc<Self>,
        id: &str,
        plan: &DownloadPlan,
        dir: &Path,
        cancel: &CancellationToken,
    ) -> Result<Outputs> {
        self.stage(id, "正在解析互动剧情").await;
        let graph = dir.join("story.json");
        let mut story = if artifacts::valid(&graph).await? {
            serde_json::from_slice(&fs::read(&graph).await?)?
        } else {
            let data = tokio::select! {_=cancel.cancelled()=>return Err(Error::Cancelled),r=interactive::fetch(&self.bilibili,&plan.page)=>r?};
            artifacts::write(&graph, serde_json::to_vec(&data)?).await?;
            data
        };
        let segments = interactive::segments(&story, &plan.page.cid)?;
        let root = plan.output_dir.join(&plan.stem);
        let mut out = Outputs::default();
        for (i, cid) in segments.iter().enumerate() {
            if cancel.is_cancelled() {
                return Err(Error::Cancelled);
            }
            self.stage(
                id,
                &format!("正在准备剧情片段 {} / {}", i + 1, segments.len()),
            )
            .await;
            let mut part = plan.clone();
            let key = cid.to_string();
            part.page.cid = key.clone();
            part.stem = key.clone();
            part.output_dir = root.join("videos");
            part.selection.cover = plan.selection.cover && key == plan.page.cid;
            part.embed_cover = false;
            let folder = dir.join(&key);
            artifacts::directory(&folder).await?;
            if part.transport == "durl"
                && key != plan.page.cid
                && !artifacts::valid(&folder.join("media.mp4")).await?
            {
                let playback = tokio::select! {_=cancel.cancelled()=>return Err(Error::Cancelled),p=self.bilibili.playback(&part.page,part.quality)=>p?};
                if playback.quality != part.quality || playback.durl.is_empty() {
                    return Err(Error::Conflict("此剧情片段没有所选画质".into()));
                }
                part.durl_sizes = playback.durl.iter().map(|s| s.size).collect();
            }
            let piece = self.stage_page(id, &part, &folder, true, cancel).await?;
            if piece
                .files
                .iter()
                .any(|p| p.target == root.join("cover.jpg"))
            {
                story["cover"] = serde_json::json!("cover.jpg")
            }
            story["sidecars"][&key] =
                serde_json::json!({"subtitle":piece.subtitle,"danmaku":piece.comments});
            out.files.extend(piece.files);
        }
        let index = dir.join("index.html");
        story["language"] = serde_json::json!(self.language().await?);
        let html = interactive::html(&story)?;
        if !artifacts::valid(&index).await? || fs::read(&index).await? != html.as_bytes() {
            artifacts::write(&index, html).await?;
        }
        out.files.push(output(index, root.join("index.html")));
        Ok(out)
    }

    async fn publish(
        &self,
        publications: &[Publication],
        cancel: &CancellationToken,
    ) -> Result<()> {
        for Publication {
            staged: source,
            target,
        } in publications
        {
            if cancel.is_cancelled() {
                return Err(Error::Cancelled);
            }
            if fs::try_exists(target).await? {
                if !owned_link(source, target).await? {
                    return Err(Error::Conflict("输出位置出现其他文件，已停止发布".into()));
                }
            } else {
                fs::hard_link(source, target).await?;
            }
        }
        Ok(())
    }
    async fn download_media(
        &self,
        id: &str,
        plan: &DownloadPlan,
        dir: &Path,
        cancel: &CancellationToken,
    ) -> Result<Vec<PathBuf>> {
        let mut files = Vec::new();
        let mut segments = Vec::new();
        if plan.transport == "durl" {
            if plan.durl_sizes.is_empty() {
                return Err(Error::Conflict(
                    "此旧任务缺少分段契约，请重新创建任务".into(),
                ));
            }
            for i in 0..plan.durl_sizes.len() {
                let path = dir.join(format!("segment-{i}.bin"));
                files.push((Media::Segment(i), path.clone()));
                segments.push(path);
            }
        } else {
            if plan.selection.video {
                files.push((Media::Video, dir.join("video.bin")));
            }
            if plan.selection.audio {
                files.push((Media::Audio, dir.join("audio.bin")));
            }
        }
        let mut tracks = Vec::new();
        let mut pending = Vec::new();
        for (index, (kind, path)) in files.iter().enumerate() {
            if cancel.is_cancelled() {
                return Err(Error::Cancelled);
            }
            if transfer::complete(path).await? {
                let n = fs::metadata(path).await?.len();
                tracks.push((n, n));
            } else {
                tracks.push((0, plan.durl_sizes.get(index).copied().unwrap_or_default()));
                pending.push((index, *kind, path));
            }
        }
        if pending.is_empty() {
            return Ok(segments);
        }
        let has_audio = pending
            .iter()
            .any(|(_, kind, _)| matches!(kind, Media::Audio));
        let playback = tokio::select! {
            _=cancel.cancelled()=>return Err(Error::Cancelled),
            p=self.bilibili.selected(&plan.page,plan.quality,has_audio.then_some(plan.audio_quality))=>p?,
        };
        if !segments.is_empty() {
            validate_durl(plan, &playback)?;
        }
        for &(i, kind, _) in &pending {
            tracks[i].1 = kind.stream(&playback, plan)?.size;
        }

        let tasks = self.tasks.clone();
        let task_id = id.to_owned();
        let connections = self.settings.read().await.connections;
        let flow = Flow::new(
            self.bandwidth.clone(),
            connections,
            tracks,
            move |received, total, speed| {
                if let Ok(mut tasks) = tasks.try_write()
                    && let Some(t) = tasks.get_mut(&task_id)
                    && t.phase == Phase::Downloading
                {
                    t.received = received;
                    t.total = total;
                    t.speed = Some((std::time::Instant::now(), speed));
                    t.status = "正在下载媒体".into();
                }
            },
        );
        let client = self.bilibili.transfer_client();
        let group = cancel.child_token();
        let download = |slot: usize| {
            let (index, kind, path) = pending[slot];
            let context = StreamContext {
                plan,
                client: &client,
                flow: &flow,
                cancel: &group,
                playback: &playback,
            };
            async move {
                let result = self.download_stream(context, index, kind, path).await;
                if result.is_err() {
                    context.cancel.cancel();
                }
                result
            }
        };
        if segments.is_empty() && pending.len() == 2 && connections > 1 {
            // Join both sides so cancellation always finishes writing each checkpoint.
            let (a, b) = tokio::join!(download(0), download(1));
            match (a, b) {
                (Err(Error::Cancelled), Err(other)) => return Err(other),
                (a, b) => {
                    a?;
                    b?;
                }
            }
        } else {
            for slot in 0..pending.len() {
                download(slot).await?;
            }
        }
        Ok(segments)
    }

    async fn download_stream(
        &self,
        context: StreamContext<'_>,
        index: usize,
        kind: Media,
        target: &Path,
    ) -> Result<()> {
        let StreamContext {
            client,
            flow,
            cancel,
            plan,
            playback,
        } = context;
        let resource = kind.resource(plan);
        let mut urls = kind.stream(playback, plan)?.urls.clone();
        for attempt in 0..3 {
            if cancel.is_cancelled() {
                return Err(Error::Cancelled);
            }
            let track = transfer::Track {
                urls: &urls,
                target,
                resource: &resource,
                index,
            };
            let error = match transfer::download(client, track, attempt, cancel, flow).await {
                Ok(()) => return Ok(()),
                Err(Error::Cancelled) => return Err(Error::Cancelled),
                Err(error) => error,
            };
            if matches!(error, Error::ResumeRejected) {
                transfer::reset(target).await?;
            }
            if attempt == 2 || matches!(error, Error::Io(_)) {
                return Err(error);
            }
            flow.backoff();
            let status = match &error {
                Error::Network(e) => e.status().map(|s| s.as_u16()),
                _ => None,
            };
            let delay = if status == Some(429) { 2_000 } else { 350 };
            tokio::select! {
                _=cancel.cancelled()=>return Err(Error::Cancelled),
                _=tokio::time::sleep(Duration::from_millis(delay << attempt))=>{}
            }
            if attempt == 1 || matches!(status, Some(401 | 403 | 404 | 410)) {
                // Refresh only the failed track. A completed peer stays on disk.
                let new = tokio::select! {
                    _=cancel.cancelled()=>return Err(Error::Cancelled),
                    p=self.bilibili.selected(&plan.page,plan.quality,matches!(kind,Media::Audio).then_some(plan.audio_quality))=>p,
                };
                if let Ok(fresh) = new {
                    if matches!(kind, Media::Segment(_)) {
                        validate_durl(plan, &fresh)?;
                    }
                    urls = kind.stream(&fresh, plan)?.urls.clone();
                }
            }
        }
        unreachable!()
    }
}

#[derive(Clone, Copy)]
struct StreamContext<'a> {
    plan: &'a DownloadPlan,
    flow: &'a Flow,
    client: &'a reqwest::Client,
    cancel: &'a CancellationToken,
    playback: &'a Playback,
}

#[derive(Clone, Copy)]
enum Media {
    Video,
    Audio,
    Segment(usize),
}

impl Media {
    fn resource(self, plan: &DownloadPlan) -> String {
        let cid = &plan.page.cid;
        match self {
            Self::Video => format!("{cid}:video:{}:{}", plan.quality, plan.codec),
            Self::Audio => format!("{cid}:audio:{}", plan.audio_quality),
            Self::Segment(index) => format!("{cid}:durl:{index}:{}", plan.quality),
        }
    }
    fn stream<'a>(self, playback: &'a Playback, plan: &DownloadPlan) -> Result<&'a Stream> {
        match self {
            Self::Video => playback
                .video
                .iter()
                .find(|s| s.id == plan.quality && s.codec == plan.codec)
                .ok_or_else(|| Error::Conflict("已确认的视频画质或编码不可用".into())),
            Self::Audio => playback
                .audio
                .iter()
                .find(|s| s.id == plan.audio_quality && s.audio_codec == plan.audio_codec)
                .ok_or_else(|| Error::Conflict("已确认的音频资源不可用".into())),
            Self::Segment(i) => playback.durl.get(i).ok_or(Error::ResumeRejected),
        }
    }
}
fn staging(task: &Task) -> PathBuf {
    task.plan.output_dir.join(".downkyi-staging").join(&task.id)
}

async fn clean_staging(task: &Task) -> bool {
    let dir = staging(task);
    if task.publications.is_empty() || !task.publications.iter().all(|p| p.staged.starts_with(&dir))
    {
        return true;
    }
    match fs::remove_dir_all(dir).await {
        Ok(()) => true,
        Err(e) => e.kind() == std::io::ErrorKind::NotFound,
    }
}

fn validate_durl(plan: &DownloadPlan, playback: &crate::bilibili::Playback) -> Result<()> {
    if playback.quality != plan.quality
        || playback.durl.len() != plan.durl_sizes.len()
        || playback
            .durl
            .iter()
            .zip(&plan.durl_sizes)
            .any(|(stream, size)| *size != 0 && stream.size != *size)
    {
        return Err(Error::Conflict("已确认的 DURL 分段或画质不可用".into()));
    }
    Ok(())
}

async fn owned_link(source: &Path, target: &Path) -> Result<bool> {
    if fs::symlink_metadata(target).await?.file_type().is_symlink()
        || !fs::try_exists(source).await?
    {
        return Ok(false);
    }
    let source = source.to_owned();
    let target = target.to_owned();
    tokio::task::spawn_blocking(move || same_file::is_same_file(source, target))
        .await
        .map_err(|_| Error::Conflict("无法验证文件归属".into()))?
        .map_err(Error::Io)
}
