use crate::{
    Error, Result,
    model::{Phase, Task},
};
use serde::{Serialize, de::DeserializeOwned};
use std::{
    collections::{BTreeMap, HashMap},
    path::Path,
};

// Fold once, including non-ASCII characters. instr() treats % and _ literally.
fn search_text(t: &Task) -> String {
    format!(
        "{}\n{}\n{}\n{}\n{}\nav{}",
        t.plan.stem,
        t.group_key(),
        t.plan.page.content_name(),
        t.plan.page.title,
        t.plan.page.bvid,
        t.plan.page.aid
    )
    .to_lowercase()
}

fn decode(payload: &str) -> Result<Task> {
    let task: Task = serde_json::from_str(payload)?;
    if uuid::Uuid::parse_str(&task.id).is_err() {
        return Err(Error::Invalid("任务标识无效".into()));
    }
    Ok(task)
}

fn placeholders(n: usize) -> String {
    vec!["?"; n].join(",")
}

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
        if version > 2 {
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
        if version < 2 {
            connection.execute("BEGIN IMMEDIATE", ()).await?;
            if let Err(error) = Self::migrate_history(&connection).await {
                connection.execute("ROLLBACK", ()).await?;
                return Err(error);
            }
            connection.execute("COMMIT", ()).await?;
        }
        Ok(Self {
            _database: database,
            connection,
        })
    }

    async fn migrate_history(db: &turso::Connection) -> Result<()> {
        for sql in [
            "ALTER TABLE tasks ADD COLUMN cid TEXT NOT NULL DEFAULT ''",
            "ALTER TABLE tasks ADD COLUMN group_key TEXT NOT NULL DEFAULT ''",
            "ALTER TABLE tasks ADD COLUMN search_text TEXT NOT NULL DEFAULT ''",
            "ALTER TABLE tasks ADD COLUMN cleanup INTEGER NOT NULL DEFAULT 0",
        ] {
            db.execute(sql, ()).await?;
        }
        // Keyset batches keep the one-time migration bounded even for large libraries.
        let mut cursor = String::new();
        let mut read = db
            .prepare(
                "SELECT id,payload FROM tasks WHERE id>? AND phase!='deleted' ORDER BY id LIMIT 64",
            )
            .await?;
        let mut write = db
            .prepare(
                "UPDATE tasks SET cid=?,group_key=?,search_text=?,identity=?,cleanup=? WHERE id=?",
            )
            .await?;
        loop {
            let mut rows = read.query((cursor.as_str(),)).await?;
            let mut batch = Vec::new();
            while let Some(row) = rows.next().await? {
                let task = decode(&row.get::<String>(1)?)?;
                if task.id != row.get::<String>(0)? {
                    return Err(Error::Invalid("任务标识无效".into()));
                }
                batch.push(task);
            }
            drop(rows);
            if batch.is_empty() {
                break;
            }
            for task in batch {
                write
                    .execute((
                        task.plan.page.cid.as_str(),
                        task.group_key(),
                        search_text(&task),
                        task.plan.identity(),
                        i64::from(task.phase == Phase::Completed && !task.publications.is_empty()),
                        task.id.as_str(),
                    ))
                    .await?;
                cursor = task.id;
            }
        }
        drop(read);
        drop(write);
        for sql in [
            "CREATE INDEX tasks_cid ON tasks(cid, phase)",
            "CREATE INDEX tasks_group ON tasks(group_key, phase)",
            "CREATE INDEX tasks_phase ON tasks(phase,created_at,id)",
            "CREATE INDEX tasks_order ON tasks(created_at,id,phase)",
            "CREATE INDEX tasks_cleanup ON tasks(cleanup,id)",
            "CREATE INDEX claims_owner ON output_claims(task_id)",
            "INSERT INTO schema_version(version) VALUES (2)",
        ] {
            db.execute(sql, ()).await?;
        }
        Ok(())
    }

    pub async fn live(&self) -> Result<Vec<Task>> {
        let mut rows = self
            .connection
            .query(
                "SELECT payload FROM tasks WHERE phase IN ('queued','downloading','pausing','paused','failed','canceled')",
                (),
            )
            .await?;
        let mut tasks = Vec::new();
        while let Some(row) = rows.next().await? {
            tasks.push(decode(&row.get::<String>(0)?)?);
        }
        Ok(tasks)
    }

    pub async fn task(&self, id: &str) -> Result<Task> {
        let mut rows = self
            .connection
            .query(
                "SELECT payload FROM tasks WHERE id=? AND phase!='deleted'",
                (id,),
            )
            .await?;
        let row = rows
            .next()
            .await?
            .ok_or_else(|| Error::Invalid("任务不存在".into()))?;
        let task = decode(&row.get::<String>(0)?)?;
        if task.id != id {
            return Err(Error::Invalid("任务标识无效".into()));
        }
        Ok(task)
    }

    pub async fn task_page(
        &self,
        query: &str,
        phase: &str,
        oldest: bool,
        offset: u32,
        limit: u32,
    ) -> Result<(Vec<Task>, u32)> {
        let mut cond = "phase!='deleted'".to_owned();
        let mut args = Vec::new();
        if !matches!(phase, "" | "all") {
            cond.push_str(" AND phase=?");
            args.push(phase.to_owned());
        }
        if !query.trim().is_empty() {
            cond.push_str(" AND instr(search_text,?)>0");
            args.push(query.trim().to_lowercase());
        }
        let mut count = self
            .connection
            .query(
                format!("SELECT count(*) FROM tasks WHERE {cond}"),
                args.clone(),
            )
            .await?;
        let total = count
            .next()
            .await?
            .map(|r| r.get::<i64>(0))
            .transpose()?
            .unwrap_or(0);
        drop(count);
        let dir = if oldest { "ASC" } else { "DESC" };
        let limit = limit.clamp(1, 200);
        let statement = format!(
            "SELECT payload FROM tasks WHERE {cond} \
             ORDER BY created_at {dir},id {dir} LIMIT {limit} OFFSET {offset}"
        );
        let mut rows = self.connection.query(statement, args).await?;
        let mut tasks = Vec::new();
        while let Some(row) = rows.next().await? {
            tasks.push(decode(&row.get::<String>(0)?)?);
        }
        Ok((tasks, total as u32))
    }

    pub async fn group_ids(&self, group: &str) -> Result<Vec<String>> {
        let mut rows = self.connection
            .query(
                "SELECT id FROM tasks WHERE group_key=? AND phase!='deleted' ORDER BY created_at,id",
                (group,),
            )
            .await?;
        let mut ids = Vec::new();
        while let Some(row) = rows.next().await? {
            ids.push(row.get::<String>(0)?);
        }
        Ok(ids)
    }

    pub async fn group_counts(&self, groups: &[String]) -> Result<HashMap<String, (u32, u32)>> {
        let mut counts = HashMap::new();
        for chunk in groups.chunks(200) {
            let statement = format!(
                "SELECT group_key,count(*),sum(CASE WHEN phase='completed' THEN 1 ELSE 0 END) \
                 FROM tasks WHERE group_key IN ({}) AND phase!='deleted' GROUP BY group_key",
                placeholders(chunk.len())
            );
            let mut rows = self.connection.query(statement, chunk.to_vec()).await?;
            while let Some(row) = rows.next().await? {
                counts.insert(
                    row.get::<String>(0)?,
                    (row.get::<i64>(1)? as u32, row.get::<i64>(2)? as u32),
                );
            }
        }
        Ok(counts)
    }

    pub async fn existing_tasks(&self, cids: &[String]) -> Result<Vec<Task>> {
        let mut tasks = Vec::new();
        let mut keys = cids.to_vec();
        keys.sort_unstable();
        keys.dedup();
        for chunk in keys.chunks(200) {
            let mut rows = self
                .connection
                .query(
                    format!(
                        "SELECT payload FROM tasks WHERE cid IN ({}) AND phase!='deleted'",
                        placeholders(chunk.len())
                    ),
                    chunk.to_vec(),
                )
                .await?;
            while let Some(row) = rows.next().await? {
                tasks.push(decode(&row.get::<String>(0)?)?);
            }
        }
        Ok(tasks)
    }

    pub async fn phase_counts(&self) -> Result<BTreeMap<String, u32>> {
        let mut rows = self
            .connection
            .query(
                "SELECT phase,count(*) FROM tasks WHERE phase!='deleted' GROUP BY phase",
                (),
            )
            .await?;
        let mut counts = BTreeMap::new();
        while let Some(row) = rows.next().await? {
            counts.insert(row.get::<String>(0)?, row.get::<i64>(1)? as u32);
        }
        Ok(counts)
    }

    pub async fn cleanup_batch(&self, after: &str) -> Result<Vec<Task>> {
        let mut rows = self
            .connection
            .query(
                "SELECT payload,id FROM tasks WHERE cleanup=1 AND phase='completed' \
                 AND id>? ORDER BY id LIMIT 32",
                (after,),
            )
            .await?;
        let mut tasks = Vec::new();
        while let Some(row) = rows.next().await? {
            let task = decode(&row.get::<String>(0)?)?;
            if task.id != row.get::<String>(1)? || task.phase != Phase::Completed {
                return Err(Error::Invalid("任务标识无效".into()));
            }
            tasks.push(task);
        }
        Ok(tasks)
    }

    pub async fn clear_cleanup(&self, ids: &[&str]) -> Result<()> {
        if ids.is_empty() {
            return Ok(());
        }
        self.connection
            .execute(
                format!(
                    "UPDATE tasks SET cleanup=0 WHERE cleanup=1 AND id IN ({})",
                    placeholders(ids.len())
                ),
                ids.to_vec(),
            )
            .await?;
        Ok(())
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
        self.connection.execute("INSERT INTO tasks(id,identity,phase,version,created_at,payload,cid,group_key,search_text) VALUES (?,?,?,?,?,?,?,?,?)",
            (task.id.clone(), task.plan.identity(), task.phase.as_str(), task.version as i64, task.created_at as i64, serde_json::to_string(task)?,
            task.plan.page.cid.as_str(),task.group_key(),search_text(task))).await?;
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
                "UPDATE tasks SET phase=?,version=?,payload=?,cleanup=? WHERE id=? AND version=?",
                (
                    committed.phase.as_str(),
                    committed.version as i64,
                    serde_json::to_string(&committed)?,
                    i64::from(committed.phase == Phase::Completed),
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
