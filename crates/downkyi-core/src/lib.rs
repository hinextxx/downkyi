//! Headless protocol, durable tasks and media execution for DownKyi.
mod artifacts;
pub mod bilibili;
mod credentials;
pub mod danmaku;
mod diagnostics;
pub mod engine;
mod interactive;
pub mod library;
pub mod media;
pub mod model;
pub mod naming;
pub mod network;
pub mod pacing;
pub mod storage;
pub mod transfer;
pub mod video_id;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum Error {
    #[error("{0}")]
    Invalid(String),
    #[error("{0}")]
    Conflict(String),
    #[error("Bilibili 返回错误 {code}：{message}")]
    Api { code: i64, message: String },
    #[error("{0}")]
    Protocol(String),
    #[error("操作已取消")]
    Cancelled,
    #[error("资源已变化，无法安全续传")]
    ResumeRejected,
    #[error("网络请求失败：{0}")]
    Network(#[source] reqwest::Error),
    #[error("文件操作失败：{0}")]
    Io(#[from] std::io::Error),
    #[error("数据库操作失败：{0}")]
    Database(#[from] turso::Error),
    #[error("数据格式错误：{0}")]
    Json(#[from] serde_json::Error),
    #[error("媒体处理失败：{0}")]
    Media(String),
}

impl Error {
    pub fn download_feedback(&self) -> String {
        let advice = match self {
            Error::Network(_) => "请检查网络连接后重试。",
            Error::Io(_) => "请检查保存目录的权限和可用空间。",
            Error::Media(reason) if reason.contains("内置") => return self.to_string(),
            Error::Media(_) => "请检查剩余空间，重试后仍失败可改选其他编码。",
            Error::ResumeRejected => "请重试以重新获取媒体资源。",
            Error::Api { code: -101, .. } => "请重新登录 Bilibili。",
            _ => return self.to_string(),
        };
        format!("{self}。{advice}")
    }
}

impl From<reqwest::Error> for Error {
    fn from(error: reqwest::Error) -> Self {
        Self::Network(error.without_url())
    }
}

pub type Result<T> = std::result::Result<T, Error>;
