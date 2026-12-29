//! Opt-in anonymous live smoke test. Outputs and its isolated database are retained.
use downkyi_core::{
    engine::{Engine, TaskAction},
    model::{ContentSelection, Phase},
};
use std::{path::PathBuf, time::Duration};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if !(args.len() == 2
        || args.len() == 3 && matches!(args[2].as_str(), "--extras-only" | "--exercise-controls"))
    {
        return Err(
            "Usage: download <Bilibili address> <new absolute test directory> [--extras-only|--exercise-controls]"
                .into(),
        );
    }
    let extras_only = args.get(2).is_some_and(|arg| arg == "--extras-only");
    let exercise_controls = args.get(2).is_some_and(|arg| arg == "--exercise-controls");
    let root = PathBuf::from(&args[1]);
    if !root.is_absolute() {
        return Err("Test directory must be absolute".into());
    }
    tokio::fs::create_dir(&root).await?;
    let engine = Engine::open(&root.join("data")).await?;
    let result = tokio::time::timeout(Duration::from_secs(240), async {
        let mut settings = engine.snapshot().await.settings;
        settings.output_dir = root.join("output");
        engine.save_settings(settings).await?;
        let content = engine.resolve(&args[0]).await?;
        let page = content.pages.into_iter().next().ok_or("No pages")?;
        if page.duration == 0 || page.duration > 300 {
            return Err("Use a public video shorter than five minutes".into());
        }
        println!("{} · {} 秒", content.title, page.duration);
        let selection = ContentSelection {
            video: !extras_only,
            audio: !extras_only,
            cover: true,
            subtitle: extras_only,
            danmaku: extras_only,
            ..Default::default()
        };
        let prepared = engine.prepare(page.clone(), selection.clone()).await?;
        let (quality, codec) = if selection.has_media() {
            let quality = prepared
                .qualities
                .iter()
                .min_by_key(|q| (q.id, q.codec != 7))
                .ok_or("No available video quality")?;
            (quality.id, quality.codec)
        } else {
            (0, 0)
        };
        let id = engine.enqueue(page, selection, quality, codec).await?;
        let mut previous = String::new();
        let mut exercised = false;
        loop {
            let task = engine
                .snapshot()
                .await
                .tasks
                .into_iter()
                .find(|t| t.id == id)
                .ok_or("Missing task")?;
            if task.status != previous {
                println!("{}", task.status);
                previous = task.status.clone();
            }
            if exercise_controls
                && !exercised
                && task.phase == Phase::Downloading
                && task.received > 0
            {
                let paused = engine.control_all(TaskAction::Pause).await?;
                if paused.changed != 1 || !paused.errors.is_empty() {
                    return Err("Pause command was not applied".into());
                }
                loop {
                    let snapshot = engine.snapshot().await;
                    let phase = snapshot
                        .tasks
                        .iter()
                        .find(|task| task.id == id)
                        .ok_or("Missing task")?
                        .phase;
                    if phase == Phase::Paused {
                        break;
                    }
                    if matches!(phase, Phase::Completed | Phase::Failed) {
                        return Err("Task finished instead of pausing".into());
                    }
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
                let started = engine.control_all(TaskAction::Start).await?;
                if started.changed != 1 || !started.errors.is_empty() {
                    return Err("Start command was not applied".into());
                }
                exercised = true;
                println!("已验证全部暂停、检查点落盘与全部开始");
                continue;
            }
            match task.phase {
                Phase::Completed => {
                    if exercise_controls && !exercised {
                        return Err("Download finished before controls were exercised".into());
                    }
                    for path in task.published {
                        println!(
                            "{} · {} bytes",
                            path.display(),
                            tokio::fs::metadata(&path).await?.len()
                        );
                    }
                    return Ok::<_, Box<dyn std::error::Error>>(id);
                }
                Phase::Failed => return Err(task.error.into()),
                _ => {
                    tokio::time::sleep(Duration::from_millis(if exercise_controls {
                        20
                    } else {
                        250
                    }))
                    .await
                }
            }
        }
    })
    .await;
    engine.shutdown().await?;
    let id = result??;
    drop(engine);
    let restored = Engine::open(&root.join("data")).await?;
    let task = restored
        .snapshot()
        .await
        .tasks
        .into_iter()
        .find(|t| t.id == id)
        .ok_or("Task not persisted")?;
    if task.phase != Phase::Completed {
        return Err("Completed task did not survive database reopen".into());
    }
    restored.shutdown().await?;
    println!("已确认下载、输出文件与 Turso 重开恢复");
    Ok(())
}
