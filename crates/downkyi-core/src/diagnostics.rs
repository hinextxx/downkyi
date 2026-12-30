//! Session-only event log. No free-form text from files, users, responses or errors.
use crate::{
    Error, Result,
    model::{Phase, Settings, now_ms},
};
use serde::Serialize;
use serde_json::json;
use std::{
    collections::{BTreeMap, VecDeque},
    io::Write,
    path::{Path, PathBuf},
    sync::Mutex,
};

#[derive(Serialize)]
struct Event {
    at_ms: u64,
    operation: &'static str,
    outcome: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    code: Option<i64>,
}

#[derive(Default)]
pub(crate) struct Diagnostics(Mutex<VecDeque<Event>>);

impl Diagnostics {
    pub fn observe<T>(&self, operation: &'static str, result: Result<T>) -> Result<T> {
        self.record(operation, result.as_ref().err());
        result
    }

    pub fn record(&self, operation: &'static str, error: Option<&Error>) {
        let (outcome, code) = match error {
            None => ("ok", None),
            Some(Error::Cancelled) => ("cancelled", None),
            Some(Error::Network(e)) => ("network", e.status().map(|s| i64::from(s.as_u16()))),
            Some(Error::Io(e)) => ("io", e.raw_os_error().map(i64::from)),
            Some(Error::Api { code, .. }) => ("api", Some(*code)),
            Some(Error::Database(_)) => ("database", None),
            Some(Error::Media(_)) => ("media", None),
            Some(Error::Json(_)) => ("json", None),
            Some(Error::ResumeRejected) => ("resource_changed", None),
            Some(Error::Conflict(_)) => ("conflict", None),
            Some(Error::Invalid(_)) => ("invalid", None),
            Some(Error::Protocol(_)) => ("protocol", None),
        };
        let mut rows = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if rows.len() >= 200 {
            rows.pop_front();
        }
        rows.push_back(Event {
            at_ms: now_ms(),
            operation,
            outcome,
            code,
        });
    }

    pub fn report(
        &self,
        settings: &Settings,
        phases: impl Iterator<Item = Phase>,
    ) -> serde_json::Value {
        let mut tasks = BTreeMap::new();
        for phase in phases.filter(|p| *p != Phase::Deleted) {
            *tasks.entry(phase.as_str()).or_insert(0u32) += 1;
        }
        let events = self.0.lock().unwrap_or_else(|e| e.into_inner());
        json!({
            "version":env!("CARGO_PKG_VERSION"), "os":std::env::consts::OS, "arch":std::env::consts::ARCH,
            "exported_ms":now_ms(),"tasks":tasks, "events": *events,
            "transfer":{"parallel":settings.max_downloads,"connections":settings.connections,
                "global_kib":settings.global_limit,"task_kib":settings.task_limit}
        })
    }
}

pub(crate) fn save(folder: &Path, data: serde_json::Value) -> Result<PathBuf> {
    let mut temp = tempfile::NamedTempFile::new_in(folder)?;
    serde_json::to_writer_pretty(&mut temp, &data)?;
    temp.flush()?;
    let path = folder.join(format!("DownKyi-diagnostics-{}.json", now_ms()));
    temp.persist_noclobber(&path).map_err(|e| e.error)?;
    Ok(path)
}
