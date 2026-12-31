//! Only a free worker claims a queued task. Changing the waiting order never
//! cancels a transfer, or loses a worker permit during a pause or shutdown.
use super::{BatchResult, Engine, Phase, Result, Task};
use std::{collections::HashSet, sync::Arc};
use tokio_util::sync::CancellationToken;

fn order(t: &Task) -> (i64, u64, &str) {
    (t.queue_order, t.created_at, &t.id)
}

impl Drop for Engine {
    fn drop(&mut self) {
        // Idle workers hold only a weak reference and may be waiting for work.
        self.shutdown.cancel();
    }
}

impl Engine {
    pub(super) fn start_workers(self: &Arc<Self>, count: usize) {
        for _ in 0..count {
            let weak = Arc::downgrade(self);
            let available = self.available.clone();
            let shutdown = self.shutdown.clone();
            tokio::spawn(async move {
                loop {
                    let Some(engine) = weak.upgrade() else { break };
                    if shutdown.is_cancelled() {
                        break;
                    }
                    match engine.claim_next().await {
                        Ok(Some((id, cancel))) => {
                            // A burst of admissions can coalesce into one notification.
                            available.notify_one();
                            engine.run_download(&id, &cancel).await;
                            engine.controls.lock().await.remove(&id);
                            engine.stopped.notify_waiters();
                            continue;
                        }
                        Ok(None) => {}
                        Err(_) if shutdown.is_cancelled() => break,
                        Err(_) => {
                            // A transient storage error must not spin or strand the queue.
                            tokio::select! {
                                _ = shutdown.cancelled() => break,
                                _ = tokio::time::sleep(std::time::Duration::from_secs(2)) => continue,
                            }
                        }
                    }
                    drop(engine);
                    tokio::select! {
                        _ = shutdown.cancelled() => break,
                        _ = available.notified() => {}
                    }
                }
            });
        }
    }

    async fn claim_next(&self) -> Result<Option<(String, CancellationToken)>> {
        let _operation = self.operation().await?;
        let _command = self.commands.lock().await;
        let next = self
            .tasks
            .read()
            .await
            .values()
            .filter(|t| t.phase == Phase::Queued)
            .min_by(|a, b| order(a).cmp(&order(b)))
            .map(|t| t.id.clone());
        let Some(id) = next else { return Ok(None) };
        let cancel = self.shutdown.child_token();
        self.change(&id, |t| {
            t.transition(Phase::Downloading)?;
            t.status = if t.received > 0 || !t.publications.is_empty() {
                "正在核对续传进度"
            } else {
                "正在准备资源"
            }
            .into();
            Ok(())
        })
        .await?;
        self.controls
            .lock()
            .await
            .insert(id.clone(), cancel.clone());
        Ok(Some((id, cancel)))
    }

    pub async fn waiting(&self) -> Vec<String> {
        let tasks = self.tasks.read().await;
        let mut queue: Vec<_> = tasks
            .values()
            .filter(|t| t.phase == Phase::Queued)
            .collect();
        queue.sort_unstable_by(|a, b| order(a).cmp(&order(b)));
        queue.into_iter().map(|t| t.id.clone()).collect()
    }

    pub async fn move_first(&self, ids: &HashSet<String>) -> Result<BatchResult> {
        let _operation = self.operation().await?;
        let _command = self.commands.lock().await;
        let queue = self.waiting().await;
        let mut rank = match queue.first() {
            Some(id) => self.tasks.read().await[id].queue_order.min(0),
            None => return Ok(BatchResult::default()),
        };
        let mut result = BatchResult::default();
        // Traverse backwards so moving a whole group preserves its internal order.
        for id in queue.iter().rev().filter(|id| ids.contains(*id)) {
            rank = rank.saturating_sub(1);
            match self
                .change(id, |t| {
                    t.queue_order = rank;
                    Ok(())
                })
                .await
            {
                Ok(_) => result.changed += 1,
                Err(err) => result.errors.push(err.to_string()),
            }
        }
        self.available.notify_one();
        Ok(result)
    }
}
