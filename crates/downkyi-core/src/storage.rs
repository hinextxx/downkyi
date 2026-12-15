use crate::{Error, Result, model::Task};
use serde::{Serialize, de::DeserializeOwned};
use std::path::Path;

/// One application writer owns this connection; all durable changes are serialized.
pub struct Store {
    _database: turso::Database,
    connection: turso::Connection,
}

impl Store {
    pub async fn open(path: &Path) -> Result<Self> {
        let path = path
            .to_str()
            .ok_or_else(|| Error::Invalid("数据库路径必须是有效 Unicode".into()))?;
        let database = turso::Builder::new_local(path).build().await?;
        let connection = database.connect()?;
        connection
            .execute(
                "CREATE TABLE IF NOT EXISTS schema_version (version INTEGER PRIMARY KEY)",
                (),
            )
            .await?;
        let mut versions = connection
            .query(
                "SELECT version FROM schema_version ORDER BY version DESC LIMIT 1",
                (),
            )
            .await?;
        let version: i64 = match versions.next().await? {
            Some(row) => row.get(0)?,
            None => 0,
        };
        drop(versions);
        if version > 1 {
            return Err(Error::Invalid(
                "数据库来自较新版本，请使用新版应用打开".into(),
            ));
        }
        if version == 0 {
            connection.execute("BEGIN IMMEDIATE", ()).await?;
            let migration: Result<()> = async {
                connection.execute("CREATE TABLE tasks (id TEXT PRIMARY KEY, identity TEXT NOT NULL, phase TEXT NOT NULL, version INTEGER NOT NULL, created_at INTEGER NOT NULL, payload TEXT NOT NULL)", ()).await?;
                connection.execute("CREATE INDEX tasks_identity ON tasks(identity, phase)", ()).await?;
                connection.execute("CREATE TABLE output_claims (path TEXT PRIMARY KEY, task_id TEXT NOT NULL)", ()).await?;
                connection.execute("CREATE TABLE preferences (key TEXT PRIMARY KEY, value TEXT NOT NULL)", ()).await?;
                connection.execute("INSERT INTO schema_version(version) VALUES (1)", ()).await?;
                Ok(())
            }.await;
            match migration {
                Ok(()) => {
                    connection.execute("COMMIT", ()).await?;
                }
                Err(error) => {
                    connection.execute("ROLLBACK", ()).await?;
                    return Err(error);
                }
            }
        }
        Ok(Self {
            _database: database,
            connection,
        })
    }

    pub async fn list(&self) -> Result<Vec<Task>> {
        let mut rows = self
            .connection
            .query(
                "SELECT payload FROM tasks WHERE phase != 'deleted' ORDER BY created_at DESC",
                (),
            )
            .await?;
        let mut tasks = Vec::new();
        while let Some(row) = rows.next().await? {
            tasks.push(serde_json::from_str(&row.get::<String>(0)?)?);
        }
        Ok(tasks)
    }

    /// Admission and path reservations commit atomically before a task can run.
    pub async fn admit(&self, task: &mut Task) -> Result<()> {
        self.connection.execute("BEGIN IMMEDIATE", ()).await?;
        let result = self.admit_inner(task).await;
        match result {
            Ok(()) => {
                self.connection.execute("COMMIT", ()).await?;
                Ok(())
            }
            Err(error) => {
                self.connection.execute("ROLLBACK", ()).await?;
                Err(error)
            }
        }
    }

    async fn admit_inner(&self, task: &mut Task) -> Result<()> {
        let mut rows = self.connection.query("SELECT id FROM tasks WHERE identity = ? AND phase IN ('queued','downloading','pausing','paused','failed') LIMIT 1", (task.plan.identity(),)).await?;
        if rows.next().await?.is_some() {
            return Err(Error::Conflict(
                "相同内容已在下载列表中，请继续或重试已有任务".into(),
            ));
        }
        drop(rows);
        let original = task.plan.stem.clone();
        let mut names = std::collections::HashSet::new();
        let mut entries = tokio::fs::read_dir(&task.plan.output_dir).await?;
        while let Some(entry) = entries.next_entry().await? {
            names.insert(entry.file_name().to_string_lossy().to_lowercase());
        }
        // The writer transaction covers both suffix selection and every path claim.
        for number in 1..=10000 {
            if number > 1 {
                task.plan.stem = format!("{original} ({number})");
            }
            let subtitle_prefix = format!("{}.", task.plan.stem.to_lowercase());
            let mut occupied = task.plan.selection.subtitle
                && names
                    .iter()
                    .any(|n| n.starts_with(&subtitle_prefix) && n.ends_with(".srt"));
            for path in task.plan.output_paths() {
                if names.contains(&path.file_name().unwrap().to_string_lossy().to_lowercase()) {
                    occupied = true;
                    break;
                }
                let key = path.to_string_lossy().to_lowercase();
                let mut rows = self
                    .connection
                    .query("SELECT 1 FROM output_claims WHERE path = ?", (key,))
                    .await?;
                if rows.next().await?.is_some() {
                    occupied = true;
                    break;
                }
            }
            if !occupied {
                break;
            }
            if number == 10000 {
                return Err(Error::Conflict("同名文件过多，请更换目录".into()));
            }
        }
        for path in task.plan.output_paths() {
            let path = path.to_string_lossy().to_lowercase();
            self.connection
                .execute(
                    "INSERT INTO output_claims(path,task_id) VALUES (?,?)",
                    (path, task.id.as_str()),
                )
                .await?;
        }
        self.connection.execute("INSERT INTO tasks(id,identity,phase,version,created_at,payload) VALUES (?,?,?,?,?,?)",
            (task.id.clone(), task.plan.identity(), task.phase.as_str(), task.version as i64, task.created_at as i64, serde_json::to_string(task)?)).await?;
        Ok(())
    }

    /// Updates a detached candidate; callers publish it only after this succeeds.
    pub async fn save(&self, candidate: &mut Task) -> Result<()> {
        let previous = candidate.version;
        let mut committed = candidate.clone();
        committed.version = previous
            .checked_add(1)
            .ok_or_else(|| Error::Invalid("任务版本溢出".into()))?;
        let changed = self
            .connection
            .execute(
                "UPDATE tasks SET phase=?,version=?,payload=? WHERE id=? AND version=?",
                (
                    committed.phase.as_str(),
                    committed.version as i64,
                    serde_json::to_string(&committed)?,
                    committed.id.as_str(),
                    previous as i64,
                ),
            )
            .await?;
        if changed != 1 {
            return Err(Error::Conflict("任务已发生变化，请刷新后重试".into()));
        }
        *candidate = committed;
        Ok(())
    }

    pub async fn release_claims(&self, id: &str) -> Result<()> {
        self.connection
            .execute("DELETE FROM output_claims WHERE task_id=?", (id,))
            .await?;
        Ok(())
    }

    pub async fn delete(&self, candidate: &mut Task) -> Result<()> {
        self.connection.execute("BEGIN IMMEDIATE", ()).await?;
        let result: Result<()> = async {
            self.save(candidate).await?;
            self.release_claims(&candidate.id).await?;
            Ok(())
        }
        .await;
        match result {
            Ok(()) => {
                self.connection.execute("COMMIT", ()).await?;
                Ok(())
            }
            Err(error) => {
                self.connection.execute("ROLLBACK", ()).await?;
                Err(error)
            }
        }
    }
    pub async fn record_login(&self, saved: bool) -> Result<()> {
        self.set("login.saved", &saved).await?;
        self.connection
            .execute("DELETE FROM preferences WHERE key='login.cookie'", ())
            .await?;
        Ok(())
    }
    pub async fn get<T: DeserializeOwned>(&self, key: &str) -> Result<Option<T>> {
        let mut rows = self
            .connection
            .query("SELECT value FROM preferences WHERE key=?", (key,))
            .await?;
        match rows.next().await? {
            Some(row) => Ok(Some(serde_json::from_str(&row.get::<String>(0)?)?)),
            None => Ok(None),
        }
    }
    pub async fn set<T: Serialize>(&self, key: &str, value: &T) -> Result<()> {
        self.connection.execute("INSERT INTO preferences(key,value) VALUES (?,?) ON CONFLICT(key) DO UPDATE SET value=excluded.value", (key, serde_json::to_string(value)?)).await?;
        Ok(())
    }
}
