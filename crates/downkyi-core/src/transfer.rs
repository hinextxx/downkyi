//! Bounded range workers, validated checkpoints, and credential-free CDN requests.
use crate::{Error, Result, pacing::Flow};
use futures_util::{StreamExt, stream};
use reqwest::{Client, Response, StatusCode};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
    time::{Duration, Instant},
};
use tokio::{
    fs,
    io::{AsyncReadExt, AsyncWriteExt},
    sync::Mutex,
};
use tokio_util::sync::CancellationToken;
use url::Url;

const MAX_SEGMENT: u64 = 64 * 1024 * 1024;
const MAX_MEDIA: u64 = 256 * 1024 * 1024 * 1024;
const CHECKPOINT: u64 = 4 * 1024 * 1024;
const STALL: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Chunk {
    start: u64,
    end: u64,
    written: u64,
    digest: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Ledger {
    version: u32,
    resource: String,
    total: u64,
    validator: String,
    chunks: Vec<Chunk>,
    complete_digest: String,
}

fn state_path(target: &Path) -> PathBuf {
    target.with_extension("resume.json")
}
fn chunk_path(target: &Path, index: usize) -> PathBuf {
    target.with_extension(format!("part-{index}"))
}
fn hex(bytes: impl AsRef<[u8]>) -> String {
    bytes.as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

async fn save(target: &Path, ledger: &Ledger) -> Result<()> {
    let temp = target.with_extension("resume.pending");
    let mut file = fs::File::create(&temp).await?;
    file.write_all(&serde_json::to_vec(ledger)?).await?;
    file.sync_all().await?;
    drop(file);
    fs::rename(temp, state_path(target)).await?;
    Ok(())
}
async fn read_ledger(target: &Path) -> Result<Option<Ledger>> {
    match fs::metadata(state_path(target)).await {
        Ok(m) if m.len() > 4 * 1024 * 1024 => Err(Error::ResumeRejected),
        Ok(_) => Ok(Some(
            serde_json::from_slice(&fs::read(state_path(target)).await?)
                .map_err(|_| Error::ResumeRejected)?,
        )),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}
pub(crate) async fn hash_file(path: &Path) -> Result<(u64, String)> {
    let mut file = fs::File::open(path).await?;
    let mut hash = Sha256::new();
    let mut total = 0;
    let mut buffer = vec![0; 256 * 1024];
    loop {
        let n = file.read(&mut buffer).await?;
        if n == 0 {
            break;
        }
        total += n as u64;
        hash.update(&buffer[..n]);
    }
    Ok((total, hex(hash.finalize())))
}
pub async fn complete(target: &Path) -> Result<bool> {
    let ledger = match read_ledger(target).await {
        Ok(Some(ledger)) => ledger,
        Ok(None) => return Ok(false),
        Err(Error::ResumeRejected) => {
            reset(target).await?;
            return Ok(false);
        }
        Err(err) => return Err(err),
    };
    if ledger.complete_digest.is_empty() {
        return Ok(false);
    }
    if !fs::try_exists(target).await? {
        return Ok(false);
    }
    let (size, hash) = hash_file(target).await?;
    Ok(size == ledger.total && hash == ledger.complete_digest)
}

pub fn client() -> Result<Client> {
    Ok(Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .user_agent("Mozilla/5.0 DownKyiNative/0.1")
        .connect_timeout(Duration::from_secs(15))
        .build()?)
}

/// Follows media redirects without carrying API credentials or allowing HTTPS downgrade.
pub async fn get(
    client: &Client,
    raw: &str,
    range: Option<(u64, u64)>,
    validator: &str,
) -> Result<Response> {
    let mut url = Url::parse(raw).map_err(|_| Error::Protocol("媒体地址不正确".into()))?;
    for _ in 0..8 {
        let secure = url.scheme() == "https";
        if !secure || !url.username().is_empty() || url.password().is_some() {
            return Err(Error::Protocol("媒体地址必须使用 HTTPS".into()));
        }
        let mut request = client
            .get(url.clone())
            .header("Referer", "https://www.bilibili.com/")
            .header("Accept-Encoding", "identity");
        if let Some((start, end)) = range {
            request = request.header("Range", format!("bytes={start}-{end}"));
        }
        if !validator.is_empty() {
            request = request.header("If-Range", validator);
        }
        let response = tokio::time::timeout(STALL, request.send())
            .await
            .map_err(|_| Error::Protocol("媒体服务器响应超时".into()))??;
        if response.status().is_redirection() {
            let next = response
                .headers()
                .get("location")
                .and_then(|v| v.to_str().ok())
                .ok_or_else(|| Error::Protocol("媒体跳转缺少地址".into()))?;
            url = url
                .join(next)
                .map_err(|_| Error::Protocol("媒体跳转地址不正确".into()))?;
        } else {
            return Ok(response.error_for_status()?);
        }
    }
    Err(Error::Protocol("媒体跳转次数过多".into()))
}

fn content_range(response: &Response) -> Result<(u64, u64, u64)> {
    let raw = response
        .headers()
        .get("content-range")
        .and_then(|v| v.to_str().ok())
        .ok_or(Error::ResumeRejected)?;
    let (range, total) = raw
        .strip_prefix("bytes ")
        .and_then(|s| s.split_once('/'))
        .ok_or(Error::ResumeRejected)?;
    let (start, end) = range.split_once('-').ok_or(Error::ResumeRejected)?;
    let parse = |s: &str| s.parse::<u64>().map_err(|_| Error::ResumeRejected);
    Ok((parse(start)?, parse(end)?, parse(total)?))
}
fn validator(response: &Response) -> String {
    response
        .headers()
        .get("etag")
        .and_then(|v| v.to_str().ok())
        .filter(|s| !s.starts_with("W/"))
        .unwrap_or("")
        .into()
}

// Race up to three fresh sources for a validated response. The winner keeps
// its permit and response. Only that source serves this track for this attempt.
async fn probe_source<'a>(
    client: &Client,
    urls: &'a [String],
    attempt: usize,
    range: (u64, u64),
    flow: &'a Flow,
    cancel: &CancellationToken,
    fresh: bool,
) -> Result<(&'a str, Response, crate::pacing::Permit<'a>)> {
    if urls.is_empty() {
        return Err(Error::Protocol("媒体流缺少地址".into()));
    }
    let count = if fresh {
        urls.len().min(3).min(flow.maximum)
    } else {
        1
    };
    let probes = stream::iter(0..count)
        .map(|offset| async move {
            if offset != 0 {
                tokio::time::sleep(Duration::from_millis(160 * offset as u64)).await;
            }
            let permit = flow.acquire(cancel).await?;
            let source = &urls[(attempt + offset) % urls.len()];
            let response = get(client, source, Some(range), "").await?;
            if response.status() == StatusCode::PARTIAL_CONTENT {
                let (start, end, total) = content_range(&response)?;
                if total == 0
                    || total > MAX_MEDIA
                    || start != range.0
                    || start > end
                    || end != range.1.min(total - 1)
                    || response
                        .content_length()
                        .is_some_and(|n| n != end - start + 1)
                {
                    return Err(Error::ResumeRejected);
                }
            } else if response.status() != StatusCode::OK
                || !matches!(response.content_length(), Some(1..=MAX_MEDIA))
            {
                return Err(Error::ResumeRejected);
            }
            Ok((source.as_str(), response, permit))
        })
        .buffer_unordered(count);
    tokio::pin!(probes);
    let mut last = Error::ResumeRejected;
    while let Some(result) = probes.next().await {
        match result {
            Ok(winner) => return Ok(winner),
            Err(err) => last = err,
        }
    }
    Err(last)
}

pub struct Track<'a> {
    pub urls: &'a [String],
    pub target: &'a Path,
    pub resource: &'a str,
    pub index: usize,
}

pub async fn download(
    client: &Client,
    track: Track<'_>,
    attempt: usize,
    cancel: &CancellationToken,
    flow: &Flow,
) -> Result<()> {
    let Track {
        urls,
        target,
        resource,
        index: track_id,
    } = track;
    if cancel.is_cancelled() {
        return Err(Error::Cancelled);
    }
    let saved = read_ledger(target).await?;
    // Request the first missing range itself. Reuse the response only after
    // checking the ledger, entity validator and exact Content-Range below.
    let range = match &saved {
        None => (0, flow.segment(0) - 1),
        Some(old) => {
            if old.resource != resource || !matches!(old.version, 1 | 2) || old.chunks.is_empty() {
                return Err(Error::ResumeRejected);
            }
            old.chunks
                .iter()
                .find_map(|c| {
                    let offset = c.start.checked_add(c.written)?;
                    (offset <= c.end && c.end < old.total && c.end - offset < MAX_SEGMENT)
                        .then_some((offset, c.end))
                })
                .or_else(|| {
                    let start = old.chunks.last()?.end.checked_add(1)?;
                    (start < old.total && old.total <= MAX_MEDIA)
                        .then(|| (start, (start + flow.segment(old.total)).min(old.total) - 1))
                })
                .unwrap_or((0, 0))
        }
    };
    let (url, mut probe, permit) = tokio::select! {
        _=cancel.cancelled()=>return Err(Error::Cancelled),
        response=probe_source(client,urls,attempt,range,flow,cancel,saved.is_none() && attempt==0)=>response?
    };
    if probe.status() != StatusCode::PARTIAL_CONTENT {
        let total = probe
            .content_length()
            .filter(|n| *n > 0)
            .ok_or_else(|| Error::Protocol("媒体响应缺少长度".into()))?;
        // A non-range server is safe to restart, never safe to append blindly.
        let mut file = fs::File::create(target.with_extension("sequential.download")).await?;
        flow.begin(track_id, 0, total);
        let mut received = 0;
        let mut hash = Sha256::new();
        loop {
            let next = tokio::select! { _ = cancel.cancelled() => return Err(Error::Cancelled), value = tokio::time::timeout(STALL, probe.chunk()) => value.map_err(|_| Error::Protocol("媒体读取超时".into()))?? };
            let Some(bytes) = next else {
                break;
            };
            flow.pace(bytes.len(), cancel).await?;
            file.write_all(&bytes).await?;
            hash.update(&bytes);
            received += bytes.len() as u64;
            if received > total {
                return Err(Error::ResumeRejected);
            }
            flow.advance(track_id, bytes.len());
        }
        if received != total {
            return Err(Error::Protocol("媒体响应提前结束".into()));
        }
        file.sync_all().await?;
        drop(file);
        fs::rename(target.with_extension("sequential.download"), target).await?;
        save(
            target,
            &Ledger {
                version: 1,
                resource: resource.into(),
                total,
                validator: String::new(),
                chunks: Vec::new(),
                complete_digest: hex(hash.finalize()),
            },
        )
        .await?;
        return Ok(());
    }
    let (start, end, total) = content_range(&probe)?;
    let strong_validator = validator(&probe);

    let mut ledger = if let Some(saved) = saved {
        if !matches!(saved.version, 1 | 2)
            || saved.resource != resource
            || saved.total != total
            || saved.validator != strong_validator
        {
            return Err(Error::ResumeRejected);
        }
        saved
    } else {
        Ledger {
            version: 2,
            resource: resource.into(),
            total,
            validator: strong_validator,
            chunks: Vec::new(),
            complete_digest: String::new(),
        }
    };
    // Revalidating saved bytes uses this same permit. Close the probe first
    // so even a one-connection task has at most one live response body.
    let probe = if ledger.validator.is_empty() && ledger.chunks.iter().any(|c| c.written > 0) {
        drop(probe);
        None
    } else {
        Some(probe)
    };
    let mut expected = 0;
    for (index, chunk) in ledger.chunks.iter().enumerate() {
        if chunk.start != expected
            || chunk.end < chunk.start
            || chunk.end >= total
            || chunk.end - chunk.start >= MAX_SEGMENT
            || chunk.written > chunk.end - chunk.start + 1
        {
            return Err(Error::ResumeRejected);
        }
        expected = chunk.end + 1;
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        let path = chunk_path(target, index);
        if chunk.written == 0 {
            continue;
        }
        let file = fs::OpenOptions::new()
            .write(true)
            .open(&path)
            .await
            .map_err(|e| {
                if e.kind() == std::io::ErrorKind::NotFound {
                    Error::ResumeRejected
                } else {
                    e.into()
                }
            })?;
        if file.metadata().await?.len() < chunk.written {
            return Err(Error::ResumeRejected);
        }
        file.set_len(chunk.written).await?;
        drop(file);
        if hash_file(&path).await?.1 != chunk.digest {
            return Err(Error::ResumeRejected);
        }
        if ledger.validator.is_empty() {
            // Without a strong validator compare every saved byte against the source.
            let mut response = tokio::select! {
                _=cancel.cancelled()=>return Err(Error::Cancelled),
                response=get(client,url,Some((chunk.start,chunk.start+chunk.written-1)),"")=>response?,
            };
            if response.status() != StatusCode::PARTIAL_CONTENT
                || content_range(&response)?
                    != (chunk.start, chunk.start + chunk.written - 1, total)
            {
                return Err(Error::ResumeRejected);
            }
            let mut hash = Sha256::new();
            let mut size = 0;
            while let Some(bytes) = tokio::select! {
                _=cancel.cancelled()=>return Err(Error::Cancelled),
                part=tokio::time::timeout(STALL,response.chunk())=>part.map_err(|_|Error::Protocol("续传验证超时".into()))??,
            } {
                flow.pace(bytes.len(), cancel).await?;
                size += bytes.len() as u64;
                hash.update(&bytes);
            }
            if size != chunk.written || hex(hash.finalize()) != chunk.digest {
                return Err(Error::ResumeRejected);
            }
        }
    }
    if ledger.version == 1 && expected != total {
        return Err(Error::ResumeRejected);
    }
    // Version 2 records a contiguous assigned prefix. On restart schedule its
    // incomplete ranges before allocating more bytes from the unassigned tail.
    if start == expected && expected < total {
        ledger.chunks.push(Chunk::new(start, end));
    }
    let pending: Vec<_> = ledger
        .chunks
        .iter()
        .enumerate()
        .filter(|(_, c)| c.written < c.end - c.start + 1)
        .map(|(i, _)| i)
        .collect();
    flow.begin(
        track_id,
        ledger.chunks.iter().map(|c| c.written).sum(),
        total,
    );
    ledger.complete_digest.clear();
    ledger.version = 2;
    save(target, &ledger).await?;
    let workers = if ledger.validator.is_empty() {
        1
    } else {
        flow.maximum
    };
    let state = Mutex::new(ledger);
    let group = cancel.child_token();
    let next = AtomicUsize::new(0);
    let mut first = Some((probe, permit));
    if pending.is_empty() {
        first.take();
    }
    let parts = Parts {
        client,
        url,
        target,
        state: &state,
        cancel: &group,
        flow,
        track_id,
    };
    let jobs = stream::iter(0..workers)
        .map(|_| {
            let mut initial = first.take();
            let parts = &parts;
            let pending = &pending;
            let next = &next;
            async move {
                loop {
                    let (response, _permit) = match initial.take() {
                        Some(first) => first,
                        None => (None, parts.flow.acquire(parts.cancel).await?),
                    };
                    let index = match pending.get(next.fetch_add(1, Ordering::Relaxed)) {
                        Some(i) => *i,
                        None => {
                            let mut ledger = parts.state.lock().await;
                            let offset = ledger.chunks.last().map_or(0, |chunk| chunk.end + 1);
                            if offset == total {
                                return Ok(());
                            }
                            let end = (offset + parts.flow.segment(total)).min(total) - 1;
                            ledger.chunks.push(Chunk::new(offset, end));
                            ledger.chunks.len() - 1
                        }
                    };
                    parts.download_chunk(index, response).await?;
                }
            }
        })
        .buffer_unordered(workers);
    tokio::pin!(jobs);
    let mut first_error = None;
    while let Some(result) = jobs.next().await {
        if let Err(error) = result
            && first_error.is_none()
        {
            first_error = Some(error);
            group.cancel();
        }
    }
    if let Some(error) = first_error {
        return Err(error);
    }
    if cancel.is_cancelled() {
        return Err(Error::Cancelled);
    }
    let mut ledger = state.lock().await;
    let count = ledger.chunks.len();
    if ledger.chunks.last().is_none_or(|c| c.end + 1 != total)
        || ledger
            .chunks
            .iter()
            .any(|c| c.written != c.end - c.start + 1)
    {
        return Err(Error::ResumeRejected);
    }
    let assembled = target.with_extension("assembled.download");
    let mut output = fs::File::create(&assembled).await?;
    let mut hash = Sha256::new();
    let mut length = 0;
    let mut buffer = vec![0; 256 * 1024];
    for index in 0..count {
        let mut input = fs::File::open(chunk_path(target, index)).await?;
        loop {
            let n = input.read(&mut buffer).await?;
            if n == 0 {
                break;
            }
            if cancel.is_cancelled() {
                return Err(Error::Cancelled);
            }
            hash.update(&buffer[..n]);
            output.write_all(&buffer[..n]).await?;
            length += n as u64;
        }
    }
    if length != total {
        return Err(Error::ResumeRejected);
    }
    output.sync_all().await?;
    drop(output);
    fs::rename(assembled, target).await?;
    ledger.complete_digest = hex(hash.finalize());
    save(target, &ledger).await?;

    Ok(())
}

impl Chunk {
    fn new(start: u64, end: u64) -> Self {
        Self {
            start,
            end,
            written: 0,
            digest: hex(Sha256::digest([])),
        }
    }
}

struct Parts<'a> {
    client: &'a Client,
    url: &'a str,
    target: &'a Path,
    state: &'a Mutex<Ledger>,
    cancel: &'a CancellationToken,
    flow: &'a Flow,
    track_id: usize,
}
impl Parts<'_> {
    async fn download_chunk(&self, index: usize, initial: Option<Response>) -> Result<()> {
        let Self {
            client,
            url,
            target,
            state,
            cancel,
            flow,
            track_id,
        } = *self;
        let (chunk, total, strong) = {
            let state = state.lock().await;
            (
                state.chunks[index].clone(),
                state.total,
                state.validator.clone(),
            )
        };
        if chunk.written == chunk.end - chunk.start + 1 {
            return Ok(());
        }
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        let path = chunk_path(target, index);
        let mut hash = Sha256::new();
        if chunk.written > 0 {
            let mut input = fs::File::open(&path).await?;
            let mut buffer = vec![0; 256 * 1024];
            loop {
                let n = input.read(&mut buffer).await?;
                if n == 0 {
                    break;
                }
                hash.update(&buffer[..n]);
            }
        }
        let mut file = fs::OpenOptions::new()
            .create(true)
            .truncate(chunk.written == 0)
            .append(chunk.written > 0)
            .write(true)
            .open(&path)
            .await?;
        let mut response = match initial {
            Some(response) => response,
            None => {
                tokio::select! {_=cancel.cancelled()=>return Err(Error::Cancelled),response=get(client,url,Some((chunk.start+chunk.written,chunk.end)),&strong)=>response?}
            }
        };
        if response.status() != StatusCode::PARTIAL_CONTENT
            || content_range(&response)? != (chunk.start + chunk.written, chunk.end, total)
            || (!strong.is_empty() && validator(&response) != strong)
        {
            return Err(Error::ResumeRejected);
        }
        let mut written = chunk.written;
        let mut checkpoint = written;
        let mut last = Instant::now();
        let result: Result<()> = async {
            let length = chunk.end - chunk.start + 1;
            while written < length {
                let next = tokio::select! {
                    _ = cancel.cancelled() => return Err(Error::Cancelled),
                    value = tokio::time::timeout(STALL, response.chunk()) =>
                        value.map_err(|_| Error::Protocol("媒体读取超时".into()))??,
                };
                let Some(bytes) = next else {
                    return Err(Error::Protocol("媒体分段提前结束".into()));
                };
                if written + bytes.len() as u64 > length {
                    return Err(Error::ResumeRejected);
                }
                flow.pace(bytes.len(), cancel).await?;
                file.write_all(&bytes).await?;
                hash.update(&bytes);
                written += bytes.len() as u64;
                flow.advance(track_id, bytes.len());
                if written < length
                    && (written - checkpoint >= CHECKPOINT
                        || last.elapsed() >= Duration::from_secs(2))
                {
                    file.sync_all().await?;
                    let mut state = state.lock().await;
                    state.chunks[index].written = written;
                    state.chunks[index].digest = hex(hash.clone().finalize());
                    save(target, &state).await?;
                    checkpoint = written;
                    last = Instant::now();
                }
            }
            Ok(())
        }
        .await;
        if written == checkpoint {
            return result;
        }
        file.sync_all().await?;
        let mut state = state.lock().await;
        state.chunks[index].written = written;
        state.chunks[index].digest = hex(hash.finalize());
        save(target, &state).await?;
        result
    }
}

pub async fn reset(target: &Path) -> Result<()> {
    let parent = target
        .parent()
        .ok_or_else(|| Error::Invalid("缺少任务目录".into()))?;
    let name = target
        .file_stem()
        .and_then(|n| n.to_str())
        .ok_or_else(|| Error::Invalid("文件名不正确".into()))?;
    let mut entries = fs::read_dir(parent).await?;
    while let Some(entry) = entries.next_entry().await? {
        let file = entry.file_name();
        let file = file.to_string_lossy();
        if file == target.file_name().unwrap().to_string_lossy()
            || file.starts_with(&format!("{name}.part-"))
            || [
                "resume.json",
                "resume.pending",
                "assembled.download",
                "sequential.download",
            ]
            .iter()
            .any(|suffix| file == format!("{name}.{suffix}"))
        {
            if !entry.file_type().await?.is_file() {
                return Err(Error::Invalid("任务文件已被替换，停止清理".into()));
            }
            fs::remove_file(entry.path()).await?;
        }
    }
    Ok(())
}
