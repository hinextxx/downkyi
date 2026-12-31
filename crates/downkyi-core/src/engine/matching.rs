//! Match by the original content and requested output, never by a display name.
//! Preview may omit the stream choice. Admission always uses the resolved pair.
use super::{ContentSelection, DownloadPlan, Engine, Error, Phase, Result, Store, Task};
use futures_util::{StreamExt, TryStreamExt, stream};
use std::collections::HashMap;

async fn intact(task: &Task) -> Result<bool> {
    if task.published.is_empty() {
        return Ok(false);
    }
    for path in &task.published {
        match tokio::fs::metadata(path).await {
            Ok(m) if m.is_file() && m.len() > 0 => (),
            Ok(_) => return Ok(false),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
            Err(e) => return Err(e.into()),
        }
    }
    Ok(true)
}

impl Engine {
    pub async fn existing(
        &self,
        requests: Vec<(String, u32, u32)>,
        selection: ContentSelection,
    ) -> Result<Vec<String>> {
        selection.validate()?;
        let cids = requests.iter().map(|r| r.0.clone()).collect::<Vec<_>>();
        let key = selection.key();
        let mut by_cid: HashMap<String, Vec<Task>> = HashMap::new();
        for task in self.existing_tasks(&cids).await? {
            if task.plan.selection.key() == key {
                by_cid
                    .entry(task.plan.page.cid.clone())
                    .or_default()
                    .push(task);
            }
        }
        stream::iter(requests.into_iter().map(|(cid, quality, codec)| {
            let entries = by_cid.get(&cid);
            async move {
                let mut status = "new";
                if let Some(rows) = entries {
                    for t in rows {
                        if selection.video
                            && ((quality != 0 && quality != t.plan.quality)
                                || (codec != 0 && codec != t.plan.codec))
                        {
                            continue;
                        }
                        match t.phase {
                            Phase::Queued | Phase::Downloading | Phase::Pausing => {
                                status = "active";
                                break;
                            }
                            Phase::Paused => status = "paused",
                            Phase::Failed if status != "paused" => status = "failed",
                            Phase::Completed if matches!(status, "new" | "missing") => {
                                status = if intact(t).await? {
                                    "completed"
                                } else {
                                    "missing"
                                };
                            }
                            _ => {}
                        }
                    }
                }
                Ok::<_, Error>(status.to_owned())
            }
        }))
        .buffered(8)
        .try_collect()
        .await
    }

    pub(super) async fn check_admission(
        store: &Store,
        plan: &DownloadPlan,
        force: bool,
    ) -> Result<()> {
        let identity = plan.identity();
        let rows = store
            .existing_tasks(std::slice::from_ref(&plan.page.cid))
            .await?;
        for task in rows {
            if task.plan.identity() != identity {
                continue;
            }
            match task.phase {
                Phase::Completed if !force && intact(&task).await? => {
                    return Err(Error::Conflict("已下载相同内容".into()));
                }
                Phase::Queued
                | Phase::Downloading
                | Phase::Pausing
                | Phase::Paused
                | Phase::Failed => {
                    return Err(Error::Conflict(
                        "相同内容已在下载列表中，请继续或重试已有任务".into(),
                    ));
                }
                _ => {}
            }
        }
        Ok(())
    }
}
