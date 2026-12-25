//! Bounded range workers, validated checkpoints, and credential-free CDN requests.
use crate::{Error, Result};
use futures_util::{StreamExt, stream};
use reqwest::{Client, Response, StatusCode};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use tokio::{
    fs,
    io::{AsyncReadExt, AsyncWriteExt},
    sync::Mutex,
};
use tokio_util::sync::CancellationToken;
use url::Url;

const SEGMENT: u64 = 20 * 1024 * 1024;
const CHECKPOINT: u64 = 4 * 1024 * 1024;
const STALL: Duration = Duration::from_secs(60);
pub type Progress = Arc<dyn Fn(u64, u64) + Send + Sync>;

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

// Give the primary a head start. Probe only one alternate, and retain the
// winning response so even a sequential source is not requested twice.
async fn probe_source<'a>(
    client: &Client,
    url: &'a str,
    alternate: Option<&'a str>,
    range: (u64, u64),
) -> Result<(&'a str, Option<&'a str>, Response)> {
    let probe = |source| async move {
        let response = get(client, source, Some(range), "").await?;
        if response.status() == StatusCode::PARTIAL_CONTENT {
            let (start, end, total) = content_range(&response)?;
            if total == 0
                || total > 256 * 1024 * 1024 * 1024
                || start != range.0
                || start > end
                || end != range.1.min(total - 1)
                || response
                    .content_length()
                    .is_some_and(|n| n != end - start + 1)
            {
                return Err(Error::ResumeRejected);
            }
        } else if response.status() != StatusCode::OK {
            return Err(Error::ResumeRejected);
        }
        Ok(response)
    };
    let Some(other) = alternate else {
        return Ok((url, None, probe(url).await?));
    };
    let first = probe(url);
    let second = async {
        tokio::time::sleep(Duration::from_millis(650)).await;
        probe(other).await
    };
    tokio::pin!(first, second);
    tokio::select! {
        result=&mut first=>match result {
            Ok(response)=>Ok((url,Some(other),response)),
            Err(_)=>Ok((other,Some(url),second.await?)),
        },
        result=&mut second=>match result {
            Ok(response)=>Ok((other,Some(url),response)),
            Err(_)=>Ok((url,Some(other),first.await?)),
        },
    }
}

// A backup has no access to the checkpoint, file or progress callback. Only a
// complete matching tail can win, and the primary remains the sole writer.
async fn read_backup(
    client: &Client,
    url: &str,
    start: u64,
    end: u64,
    total: u64,
    strong: &str,
) -> Result<Vec<u8>> {
    let response = get(client, url, Some((start, end)), strong).await?;
    if response.status() != StatusCode::PARTIAL_CONTENT
        || content_range(&response)? != (start, end, total)
        || validator(&response) != strong
    {
        return Err(Error::ResumeRejected);
    }
    let size = (end - start + 1) as usize;
    let data = crate::bilibili::bounded_bytes(response, size).await?;
    if data.len() != size {
        return Err(Error::ResumeRejected);
    }
    Ok(data)
}

pub async fn download(
    client: &Client,
    url: &str,
    alternate: Option<&str>,
    target: &Path,
    resource: &str,
    cancel: CancellationToken,
    progress: Progress,
) -> Result<()> {
    if cancel.is_cancelled() {
        return Err(Error::Cancelled);
    }
    let saved = read_ledger(target).await?;
    // Request the first missing range itself. Reuse the response only after
    // checking the ledger, entity validator and exact Content-Range below.
    let range = match &saved {
        None => (0, SEGMENT - 1),
        Some(old) => {
            if old.resource != resource || old.version != 1 || old.chunks.is_empty() {
                return Err(Error::ResumeRejected);
            }
            old.chunks
                .iter()
                .find_map(|c| {
                    let offset = c.start.checked_add(c.written)?;
                    (offset <= c.end && c.end < old.total && c.end - offset < SEGMENT)
                        .then_some((offset, c.end))
                })
                .unwrap_or((0, 0))
        }
    };
    let (url, alternate, mut probe) = tokio::select! {_=cancel.cancelled()=>return Err(Error::Cancelled),response=probe_source(client,url,alternate,range)=>response?};
    if probe.status() != StatusCode::PARTIAL_CONTENT {
        let total = probe
            .content_length()
            .filter(|n| *n > 0)
            .ok_or_else(|| Error::Protocol("媒体响应缺少长度".into()))?;
        // A non-range server is safe to restart, never safe to append blindly.
        let mut file = fs::File::create(target.with_extension("sequential.download")).await?;
        let mut received = 0;
        let mut hash = Sha256::new();
        loop {
            let next = tokio::select! { _ = cancel.cancelled() => return Err(Error::Cancelled), value = tokio::time::timeout(STALL, probe.chunk()) => value.map_err(|_| Error::Protocol("媒体读取超时".into()))?? };
            let Some(bytes) = next else {
                break;
            };
            file.write_all(&bytes).await?;
            hash.update(&bytes);
            received += bytes.len() as u64;
            if received > total {
                return Err(Error::ResumeRejected);
            }
            progress(received, total);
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
    let mut first_response = Some(probe);
    let mut ledger = if let Some(saved) = saved {
        if saved.version != 1
            || saved.resource != resource
            || saved.total != total
            || saved.validator != strong_validator
        {
            return Err(Error::ResumeRejected);
        }
        saved
    } else {
        let chunks = (0..total)
            .step_by(SEGMENT as usize)
            .map(|start| Chunk {
                start,
                end: (start + SEGMENT).min(total) - 1,
                written: 0,
                digest: hex(Sha256::digest([])),
            })
            .collect();
        Ledger {
            version: 1,
            resource: resource.into(),
            total,
            validator: strong_validator,
            chunks,
            complete_digest: String::new(),
        }
    };
    let mut expected = 0;
    for (index, chunk) in ledger.chunks.iter().enumerate() {
        if chunk.start != expected
            || chunk.end < chunk.start
            || chunk.end >= total
            || chunk.end - chunk.start >= SEGMENT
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
                size += bytes.len() as u64;
                hash.update(&bytes);
            }
            if size != chunk.written || hex(hash.finalize()) != chunk.digest {
                return Err(Error::ResumeRejected);
            }
        }
    }
    if expected != total {
        return Err(Error::ResumeRejected);
    }
    progress(ledger.chunks.iter().map(|c| c.written).sum(), total);
    let initial = ledger
        .chunks
        .iter()
        .position(|c| c.start + c.written == start && c.end == end);
    ledger.complete_digest.clear();
    save(target, &ledger).await?;
    let state = Arc::new(Mutex::new(ledger));
    let count = state.lock().await.chunks.len();
    let group = cancel.child_token();
    let budget = AtomicBool::new(true);
    let jobs = stream::iter(0..count)
        .map(|index| {
            let state = state.clone();
            let cancel = group.clone();
            let progress = progress.clone();
            let budget = &budget;
            let response = if Some(index) == initial {
                first_response.take()
            } else {
                None
            };
            async move {
                download_chunk(
                    client, url, alternate, budget, target, index, state, cancel, progress,
                    response,
                )
                .await
            }
        })
        .buffer_unordered(4);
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
    if ledger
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
    progress(total, total);
    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn download_chunk(
    client: &Client,
    url: &str,
    alternate: Option<&str>,
    budget: &AtomicBool,
    target: &Path,
    index: usize,
    state: Arc<Mutex<Ledger>>,
    cancel: CancellationToken,
    progress: Progress,
    initial: Option<Response>,
) -> Result<()> {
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
    let result:Result<()> = async {
        let length=chunk.end-chunk.start+1;
        let mut backup=None;
        let mut backup_start=0;
        let mut measured=Instant::now();
        let mut sample_start=written;
        let mut rate=None;
        loop {
            let remaining=length-written;
            if remaining==0 {break;}
            let elapsed=measured.elapsed().as_secs_f64();
            if elapsed>=1.0 {
                rate=Some((written-sample_start) as f64 / elapsed);
                measured=Instant::now();sample_start=written;
            }
            if let Some(other)=alternate && !strong.is_empty() && remaining <= (total/8).min(4*1024*1024)
                && backup.is_none() && budget.load(Ordering::Relaxed) {
                let slow=rate.is_some_and(|speed| remaining as f64 / speed.max(1.0) > 8.0);
                if slow && budget.swap(false, Ordering::Relaxed) {
                    backup_start=written;
                    backup=Some(Box::pin(read_backup(client,other,chunk.start+written,chunk.end,total,&strong)));
                }
            }
            let next=tokio::select! {
                _=cancel.cancelled()=>return Err(Error::Cancelled),
                result=async {backup.as_mut().unwrap().await}, if backup.is_some()=>{
                    backup=None;
                    if let Ok(data)=result {
                        let tail=&data[(written-backup_start) as usize..];
                        file.write_all(tail).await?;
                        hash.update(tail);
                        written+=tail.len() as u64;
                        break;
                    }
                    continue;
                }
                _=tokio::time::sleep(Duration::from_secs(3)), if alternate.is_some() && !strong.is_empty() && remaining <= (total/8).min(4*1024*1024) && budget.load(Ordering::Relaxed) => {rate=Some(0.0);measured=Instant::now();sample_start=written;continue;}
                value=tokio::time::timeout(STALL,response.chunk())=>value.map_err(|_|Error::Protocol("媒体读取超时".into()))??,
            };
            let Some(bytes)=next else {break;};
            if written+bytes.len() as u64>chunk.end-chunk.start+1 {return Err(Error::ResumeRejected);}
            file.write_all(&bytes).await?; hash.update(&bytes); written+=bytes.len() as u64;
            if written<length && (written-checkpoint>=CHECKPOINT || last.elapsed()>=Duration::from_secs(2)) {
                file.sync_all().await?;
                let mut state=state.lock().await;
                state.chunks[index].written=written; state.chunks[index].digest=hex(hash.clone().finalize());
                save(target,&state).await?;
                progress(state.chunks.iter().map(|c|c.written).sum(),total);
                checkpoint=written; last=Instant::now();
            }
        }
        if written!=chunk.end-chunk.start+1 {return Err(Error::Protocol("媒体分段提前结束".into()));}
        Ok(())
    }.await;
    if written == checkpoint {
        return result;
    }
    file.sync_all().await?;
    let mut state = state.lock().await;
    state.chunks[index].written = written;
    state.chunks[index].digest = hex(hash.finalize());
    save(target, &state).await?;
    progress(state.chunks.iter().map(|c| c.written).sum(), total);
    result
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
