use crate::{
    Error, Result,
    bilibili::{Bilibili, Session, Stream},
    media,
    model::*,
    storage::Store,
    transfer,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap},
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};
use tokio::{
    fs,
    sync::{Mutex, Notify, RwLock, Semaphore},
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
pub struct Snapshot {
    pub tasks: Vec<Task>,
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

pub struct Engine {
    store: Mutex<Store>,
    tasks: Arc<RwLock<BTreeMap<String, Task>>>,
    settings: RwLock<Settings>,
    session: RwLock<Session>,
    account: String,
    auth: Mutex<()>,
    operations: RwLock<()>,
    commands: Mutex<()>,
    pub bilibili: Bilibili,
    controls: Mutex<HashMap<String, CancellationToken>>,
    workers: Semaphore,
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
        let cookie = if store.get::<bool>("login.saved").await?.unwrap_or(false) {
            crate::credentials::read(account.clone()).await?
        } else {
            String::new()
        };
        let bilibili = Bilibili::new(cookie)?;
        let mut tasks = BTreeMap::new();
        for mut task in store.list().await? {
            if uuid::Uuid::parse_str(&task.id).is_err() {
                return Err(Error::Invalid("任务标识无效".into()));
            }
            if task.phase == Phase::Completed && !task.publications.is_empty() {
                let dir = staging(&task);
                if task
                    .publications
                    .iter()
                    .all(|p| p.staged.parent() == Some(dir.as_path()))
                    && fs::try_exists(&dir).await.unwrap_or(false)
                {
                    let _ = fs::remove_dir_all(&dir).await;
                }
            }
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
        let engine = Arc::new(Self {
            store: Mutex::new(store),
            tasks: Arc::new(RwLock::new(tasks)),
            settings: RwLock::new(settings),
            session: RwLock::new(Session::default()),
            account,
            auth: Mutex::new(()),
            operations: RwLock::new(()),
            commands: Mutex::new(()),
            bilibili,
            controls: Mutex::new(HashMap::new()),
            workers: Semaphore::new(workers),
            stopped: Notify::new(),
            shutdown: CancellationToken::new(),
        });
        let queued = engine
            .tasks
            .read()
            .await
            .values()
            .filter(|t| t.phase == Phase::Queued)
            .map(|t| t.id.clone())
            .collect::<Vec<_>>();
        for id in queued {
            engine.schedule(id).await;
        }
        Ok(engine)
    }
    pub async fn snapshot(&self) -> Snapshot {
        let mut tasks = self
            .tasks
            .read()
            .await
            .values()
            .filter(|t| t.phase != Phase::Deleted)
            .cloned()
            .collect::<Vec<_>>();
        tasks.sort_by_key(|t| std::cmp::Reverse(t.created_at));
        Snapshot {
            tasks,
            settings: self.settings.read().await.clone(),
            session: self.session.read().await.clone(),
        }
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
        edit(&mut candidate)?;
        candidate.updated_at = now_ms();
        if candidate.phase == Phase::Deleted {
            store.delete(&mut candidate).await?;
        } else {
            store.save(&mut candidate).await?;
        }
        self.tasks
            .write()
            .await
            .insert(id.into(), candidate.clone());
        Ok(candidate)
    }
    pub async fn resolve(&self, input: &str) -> Result<Content> {
        tokio::select! {_=self.shutdown.cancelled()=>Err(Error::Cancelled),result=self.bilibili.resolve(input)=>result}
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
        let playback = tokio::select! {_=self.shutdown.cancelled()=>return Err(Error::Cancelled),result=self.bilibili.playback(&page,127)=>result?};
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
        mut quality: u32,
        mut codec: u32,
    ) -> Result<String> {
        let _operation = self.operation().await?;
        selection.validate()?;
        let settings = self.settings.read().await.clone();
        let directory = if settings.group_by_title {
            settings.output_dir.join(safe_filename(page.content_name()))
        } else {
            settings.output_dir.clone()
        };
        fs::create_dir_all(&directory).await?;
        let output_dir = fs::canonicalize(&directory).await?;
        let mut transport = "none";
        let mut audio_quality = 0;
        let mut audio_codec = String::new();
        let mut durl_sizes = Vec::new();
        if selection.has_media() {
            let playback = tokio::select! {_=self.shutdown.cancelled()=>return Err(Error::Cancelled),result=self.bilibili.playback(&page,quality)=>result?};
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
                    .qualities
                    .first()
                    .ok_or_else(|| Error::Invalid("没有可下载的视频轨道".into()))?;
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
        let stem = page.file_stem();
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
            store.admit(&mut task).await?;
            self.tasks
                .write()
                .await
                .insert(task.id.clone(), task.clone());
        }
        // Handoff belongs to the committed operation, not to the screen's lifetime.
        self.schedule(task.id.clone()).await;
        Ok(task.id)
    }
    async fn schedule(self: &Arc<Self>, id: String) {
        let cancel = self.shutdown.child_token();
        {
            let mut controls = self.controls.lock().await;
            if controls.contains_key(&id) {
                return;
            }
            controls.insert(id.clone(), cancel.clone());
        }
        let engine = self.clone();
        tokio::spawn(async move {
            let permit =
                tokio::select! {_=cancel.cancelled()=>None,p=engine.workers.acquire()=>p.ok()};
            if let Some(_permit) = permit
                && engine
                    .change(&id, |t| {
                        t.transition(Phase::Downloading)?;
                        t.status = "正在准备资源".into();
                        Ok(())
                    })
                    .await
                    .is_ok()
            {
                let result = engine.execute(&id, &cancel).await;
                let finish = engine
                    .change(&id, |t| {
                        match result {
                            Ok(()) => {
                                if matches!(t.phase, Phase::Downloading | Phase::Pausing) {
                                    t.transition(Phase::Completed)?;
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
                    if task.phase == Phase::Completed
                        && let Err(error) = fs::remove_dir_all(staging(&task)).await
                    {
                        eprintln!("Completed task staging cleanup failed: {}", error.kind());
                    }
                } else {
                    eprintln!("Download final state could not be committed; checkpoints retained");
                }
            }
            engine.controls.lock().await.remove(&id);
            engine.stopped.notify_waiters();
        });
    }
    pub async fn pause(&self, id: &str) -> Result<()> {
        let _operation = self.operation().await?;
        let _command = self.commands.lock().await;
        let task = self
            .change(id, |t| {
                t.transition(if t.phase == Phase::Queued {
                    Phase::Paused
                } else {
                    Phase::Pausing
                })?;
                t.status = if t.phase == Phase::Paused {
                    "已暂停"
                } else {
                    "正在暂停"
                }
                .into();
                Ok(())
            })
            .await?;
        if let Some(cancel) = self.controls.lock().await.get(&task.id) {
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
        let task = self
            .tasks
            .read()
            .await
            .get(id)
            .cloned()
            .ok_or_else(|| Error::Invalid("任务不存在".into()))?;
        if task.phase == Phase::Failed
            && task.publications.is_empty()
            && task.plan.selection.has_media()
        {
            let dir = staging(&task);
            if fs::try_exists(&dir).await? {
                for name in ["video.bin", "audio.bin"] {
                    transfer::reset(&dir.join(name)).await?;
                }
                for index in 0..task.plan.durl_sizes.len() {
                    transfer::reset(&dir.join(format!("segment-{index}.bin"))).await?;
                }
            }
        }
        self.change(id, |t| {
            if t.phase == Phase::Failed && t.publications.is_empty() {
                t.received = 0;
                t.total = 0;
            }
            t.transition(Phase::Queued)?;
            t.status = "等待下载".into();
            Ok(())
        })
        .await?;
        self.schedule(id.into()).await;
        Ok(())
    }
    pub async fn control_all(self: &Arc<Self>, action: TaskAction) -> Result<BatchResult> {
        if self.shutdown.is_cancelled() {
            return Err(Error::Cancelled);
        }
        let targets = self
            .tasks
            .read()
            .await
            .values()
            .filter(|t| action.accepts(t.phase))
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
        let task = self
            .tasks
            .read()
            .await
            .get(id)
            .cloned()
            .ok_or_else(|| Error::Invalid("任务不存在".into()))?;
        if task.phase != Phase::Completed {
            for publication in &task.publications {
                if fs::try_exists(&publication.target).await? {
                    if !owned_link(&publication.staged, &publication.target).await? {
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
        self.store.lock().await.set("settings", &settings).await?;
        *self.settings.write().await = settings;
        Ok(())
    }
    pub async fn appearance(&self) -> Result<String> {
        Ok(self
            .store
            .lock()
            .await
            .get("appearance")
            .await?
            .unwrap_or_else(|| "system".into()))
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
        let session = tokio::select! {_=self.shutdown.cancelled()=>return Err(Error::Cancelled),session=self.bilibili.verify_cookie(&cookie)=>session?};
        crate::credentials::write(self.account.clone(), Some(cookie.clone())).await?;
        #[cfg(target_os = "macos")]
        if let Err(e) = self.store.lock().await.record_login(true).await {
            let _ = crate::credentials::write(self.account.clone(), None).await;
            return Err(e);
        }
        self.bilibili.set_cookie(cookie).await;
        self.bilibili.cancel_qr().await;
        *self.session.write().await = session.clone();
        Ok(session)
    }
    pub async fn refresh_session(&self) -> Result<Session> {
        let _operation = self.operation().await?;
        let _auth = self.auth.lock().await;
        let session = tokio::select! {_=self.shutdown.cancelled()=>return Err(Error::Cancelled),session=self.bilibili.session()=>session?};
        *self.session.write().await = session.clone();
        Ok(session)
    }
    pub async fn logout(&self) -> Result<()> {
        let _operation = self.operation().await?;
        let _auth = self.auth.lock().await;
        crate::credentials::write(self.account.clone(), None).await?;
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
        let (code, cookie) = tokio::select! {_=self.shutdown.cancelled()=>return Err(Error::Cancelled),result=self.bilibili.poll_qr(key)=>result?};
        if let Some(cookie) = cookie {
            self.commit_login(cookie).await?;
        }
        Ok(code)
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
        if !task.publications.is_empty() {
            return self.publish(id, &task.publications, cancel).await;
        }
        let dir = staging(&task);
        fs::create_dir_all(&dir).await?;
        let plan = &task.plan;
        let mut outputs = Vec::new();
        let mut absent = Vec::new();
        let mut cover = None;
        if plan.selection.cover {
            if plan.page.cover.is_empty() {
                absent.push("封面");
            } else {
                let url = crate::bilibili::secure_resource_url(&plan.page.cover)?;
                let client = transfer::client()?;
                let fetch = || async {
                    let response = transfer::get(&client, &url, None, "").await?;
                    crate::bilibili::bounded_bytes(response, 20 * 1024 * 1024).await
                };
                let bytes = tokio::select! {
                    _=cancel.cancelled()=>return Err(Error::Cancelled),
                    result=async {match fetch().await {Err(Error::Network(_))=>fetch().await,other=>other}}=>result?
                };
                let output = media::jpeg(&bytes, &dir, cancel).await?;
                outputs.push((
                    output.clone(),
                    plan.output_dir.join(format!("{}.jpg", plan.stem)),
                ));
                if plan.embed_cover {
                    cover = Some(output);
                }
            }
        }
        if plan.selection.has_media() {
            let video = dir.join("video.bin");
            let audio = dir.join("audio.bin");
            let mut segments = Vec::new();
            if plan.transport == "durl" {
                if plan.durl_sizes.is_empty() {
                    return Err(Error::Conflict(
                        "此旧任务缺少分段契约，请重新创建任务".into(),
                    ));
                }
                let mut pending = Vec::new();
                for index in 0..plan.durl_sizes.len() {
                    let target = dir.join(format!("segment-{index}.bin"));
                    if !transfer::complete(&target).await? {
                        pending.push(index);
                    }
                    segments.push(target);
                }
                if !pending.is_empty() {
                    let playback = tokio::select! {_=cancel.cancelled()=>return Err(Error::Cancelled),p=self.bilibili.playback(&plan.page,plan.quality)=>p?};
                    validate_durl(plan, &playback)?;
                    for index in pending {
                        self.download_stream(
                            id,
                            &playback.durl[index],
                            &segments[index],
                            &format!("{}:durl:{index}:{}", plan.page.cid, plan.quality),
                            cancel,
                        )
                        .await?;
                    }
                }
            } else {
                let video_done = !plan.selection.video || transfer::complete(&video).await?;
                let audio_done = !plan.selection.audio || transfer::complete(&audio).await?;
                if !video_done || !audio_done {
                    let playback = tokio::select! {_=cancel.cancelled()=>return Err(Error::Cancelled),p=self.bilibili.playback(&plan.page,plan.quality)=>p?};
                    if !video_done {
                        let stream = playback
                            .video
                            .iter()
                            .find(|s| s.id == plan.quality && s.codec == plan.codec)
                            .ok_or_else(|| {
                                Error::Conflict("已确认的视频画质或编码不可用".into())
                            })?;
                        self.download_stream(
                            id,
                            stream,
                            &video,
                            &format!("{}:video:{}:{}", plan.page.cid, plan.quality, plan.codec),
                            cancel,
                        )
                        .await?;
                    }
                    if !audio_done {
                        let stream = playback
                            .audio
                            .iter()
                            .find(|s| s.id == plan.audio_quality)
                            .ok_or_else(|| Error::Conflict("已确认的音频资源不可用".into()))?;
                        self.download_stream(
                            id,
                            stream,
                            &audio,
                            &format!("{}:audio:{}", plan.page.cid, plan.audio_quality),
                            cancel,
                        )
                        .await?;
                    }
                }
            }
            if cancel.is_cancelled() {
                return Err(Error::Cancelled);
            }
            self.change(id, |t| {
                t.status = "正在合并并校验媒体".into();
                Ok(())
            })
            .await?;
            let output = dir.join(format!("media.{}", plan.media_extension()));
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
            outputs.push((output, plan.media_path()));
        }
        if plan.selection.subtitle {
            let subtitles = tokio::select! {_=cancel.cancelled()=>return Err(Error::Cancelled),result=self.bilibili.subtitles(&plan.page)=>result?};
            if subtitles.is_empty() {
                absent.push("字幕");
            }
            for subtitle in subtitles {
                let data = tokio::select! {_=cancel.cancelled()=>return Err(Error::Cancelled),result=self.bilibili.public_json(&subtitle.url)=>result?};
                let text = media::srt(&data)?;
                if text.is_empty() {
                    continue;
                }
                let name = format!("{}.{}.srt", plan.stem, safe_filename(&subtitle.language));
                let output = dir.join(&name);
                fs::write(&output, text).await?;
                outputs.push((output, plan.output_dir.join(name)));
            }
        }
        if plan.selection.danmaku {
            let comments = tokio::select! {_=cancel.cancelled()=>return Err(Error::Cancelled),result=crate::danmaku::fetch(&self.bilibili,&plan.page.cid)=>result?};
            if comments.is_empty() {
                absent.push("弹幕");
            } else {
                for extension in ["xml", "ass"] {
                    let text = if extension == "xml" {
                        crate::danmaku::xml(&comments, cancel)?
                    } else {
                        crate::danmaku::ass(&comments, cancel)?
                    };
                    let name = format!("{}.{extension}", plan.stem);
                    let output = dir.join(&name);
                    fs::write(&output, text).await?;
                    outputs.push((output, plan.output_dir.join(name)));
                }
            }
        }
        if outputs.is_empty() {
            return Err(Error::Invalid("所选内容没有可输出资源".into()));
        }
        let publications: Vec<_> = outputs
            .into_iter()
            .map(|(staged, target)| Publication { staged, target })
            .collect();
        // Commit the entire publication intent before the first hard link. A retry
        // must never write into a staging inode that already has a visible link.
        self.change(id, |t| {
            t.publications = publications.clone();
            t.status = "正在发布文件".into();
            Ok(())
        })
        .await?;
        self.publish(id, &publications, cancel).await?;
        if !absent.is_empty() {
            self.change(id, |t| {
                t.status = format!("已输出可用内容；无{}", absent.join("、"));
                Ok(())
            })
            .await?;
        }
        Ok(())
    }
    async fn publish(
        &self,
        id: &str,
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
                if !owned_link(source, target).await?
                    || !transfer::identical(source, target).await?
                {
                    return Err(Error::Conflict("输出位置出现其他文件，已停止发布".into()));
                }
            } else {
                fs::hard_link(source, target).await?;
            }
            self.change(id, |t| {
                if !t.published.contains(target) {
                    t.published.push(target.clone());
                }
                Ok(())
            })
            .await?;
        }
        Ok(())
    }
    async fn download_stream(
        self: &Arc<Self>,
        id: &str,
        stream: &Stream,
        target: &Path,
        resource: &str,
        cancel: &CancellationToken,
    ) -> Result<()> {
        let client = transfer::client()?;
        let mut last = None;
        for attempt in 0..3 {
            if cancel.is_cancelled() {
                return Err(Error::Cancelled);
            }
            let url = stream
                .urls
                .get(attempt.min(stream.urls.len().saturating_sub(1)))
                .ok_or_else(|| Error::Protocol("媒体流缺少地址".into()))?;
            let tasks = self.tasks.clone();
            let task_id = id.to_owned();
            let progress: transfer::Progress = Arc::new(move |received, total| {
                if let Ok(mut tasks) = tasks.try_write()
                    && let Some(t) = tasks.get_mut(&task_id)
                {
                    t.received = received;
                    t.total = total;
                    t.status = "正在下载媒体".into();
                }
            });
            let alternate = stream.urls.iter().find(|u| *u != url).map(String::as_str);
            match transfer::download(
                &client,
                url,
                alternate,
                target,
                resource,
                cancel.clone(),
                progress,
            )
            .await
            {
                Ok(()) => return Ok(()),
                Err(Error::Cancelled) => return Err(Error::Cancelled),
                Err(Error::ResumeRejected) => {
                    transfer::reset(target).await?;
                    last = Some(Error::ResumeRejected);
                }
                Err(error) => last = Some(error),
            }
        }
        Err(last.unwrap_or_else(|| Error::Protocol("没有可用媒体地址".into())))
    }
}
fn staging(task: &Task) -> PathBuf {
    task.plan.output_dir.join(".downkyi-staging").join(&task.id)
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
