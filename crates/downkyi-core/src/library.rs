//! Read-only Bilibili library endpoints. Never forward a supplied URL or its query to the API.
use crate::{
    Error, Result,
    bilibili::{Bilibili, share_link, string},
};
use serde_json::Value;
use std::collections::HashSet;

const SIZE: usize = 20;

pub struct Item {
    pub address: String,
    pub title: String,
    pub author: String,
    pub detail: String,
    pub count: u32,
    pub progress: i32,
    pub duration: u32,
}

pub struct Page {
    pub title: String,
    pub items: Vec<Item>,
    pub next: String,
}

fn number(text: &str) -> Option<u64> {
    text.bytes()
        .all(|v| v.is_ascii_digit())
        .then(|| text.parse::<u64>().ok())
        .flatten()
        .filter(|v| *v > 0 && *v <= i64::MAX as u64)
}

fn id(text: &str) -> Result<String> {
    number(text)
        .map(|v| v.to_string())
        .ok_or_else(|| Error::Invalid("无效的空间或收藏夹编号".into()))
}

pub fn target(input: &str) -> Result<Option<(&'static str, String)>> {
    let Some(url) = share_link(input)? else {
        return Ok(None);
    };
    let path = url.path().trim_matches('/');
    match url.host_str() {
        Some("space.bilibili.com") => {
            let (uid, section) = path.split_once('/').unwrap_or((path, ""));
            let uid = id(uid)?;
            match section {
                "" | "video" | "upload/video" => Ok(Some(("space", uid))),
                "favlist" => {
                    let mut ids = url.query_pairs().filter(|(k, _)| k == "fid");
                    let folder = ids
                        .next()
                        .ok_or_else(|| Error::Invalid("请打开具体的收藏夹后再复制链接".into()))?;
                    if ids.next().is_some() {
                        return Err(Error::Invalid("无效的空间或收藏夹编号".into()));
                    }
                    Ok(Some(("folder", id(&folder.1)?)))
                }
                _ => Ok(None),
            }
        }
        Some("www.bilibili.com" | "bilibili.com" | "m.bilibili.com") => {
            let folder = [
                "list/ml",
                "medialist/play/ml",
                "medialist/detail/ml",
                "playlist/ml",
                "favlist/ml",
            ]
            .into_iter()
            .find_map(|p| path.strip_prefix(p));
            folder.map(|v| Ok(("folder", id(v)?))).transpose()
        }
        _ => Ok(None),
    }
}

fn numeric(v: &Value, key: &str) -> Option<u64> {
    number(&string(v, key))
}
fn video(bv: &str, aid: Option<u64>) -> Option<String> {
    if bv.len() == 12 && bv.starts_with("BV") && bv.bytes().all(|b| b.is_ascii_alphanumeric()) {
        Some(bv.to_owned())
    } else {
        aid.map(|a| format!("av{a}"))
    }
}

fn item(kind: &str, v: &Value) -> Option<Item> {
    let title = string(v, "title");
    if title.trim().is_empty() {
        return None;
    }
    let mut row = Item {
        title,
        author: String::new(),
        detail: String::new(),
        address: String::new(),
        count: 0,
        progress: 0,
        duration: v["duration"]
            .as_u64()
            .and_then(|v| v.try_into().ok())
            .unwrap_or(0),
    };
    row.address = match kind {
        "favorites" | "collected" => {
            row.count = v["media_count"]
                .as_u64()
                .and_then(|v| v.try_into().ok())
                .unwrap_or_default();
            row.author = string(&v["upper"], "name");
            numeric(v, "id")?.to_string()
        }
        "folder" => {
            row.author = string(&v["upper"], "name");
            if v["attr"].as_u64().unwrap_or(0) != 0
                || title_unavailable(&row.title)
                || v["type"].as_u64().is_some_and(|t| t != 2)
            {
                return None;
            }
            video(&string(v, "bvid"), numeric(v, "id"))?
        }
        "later" | "space" => {
            row.author = if kind == "later" {
                string(&v["owner"], "name")
            } else {
                string(v, "author")
            };
            video(&string(v, "bvid"), numeric(v, "aid"))?
        }
        "history" => {
            let h = &v["history"];
            row.author = string(v, "author_name");
            row.progress = v["progress"]
                .as_i64()
                .and_then(|n| n.try_into().ok())
                .unwrap_or(0);
            row.detail = string(h, "part");
            match h["business"].as_str()? {
                "pgc" => format!("ep{}", numeric(h, "epid")?),
                "archive" => {
                    let address = video(&string(h, "bvid"), numeric(h, "oid"))?;
                    if let Some(p) = numeric(h, "page") {
                        format!("https://www.bilibili.com/video/{address}?p={p}")
                    } else {
                        address
                    }
                }
                _ => return None,
            }
        }
        "anime" | "series" => {
            row.detail = string(&v["new_ep"], "index_show");
            row.author = string(v, "progress");
            format!("ss{}", numeric(v, "season_id")?)
        }
        _ => return None,
    };
    Some(row)
}

fn title_unavailable(title: &str) -> bool {
    matches!(title, "已失效视频" | "视频已失效")
}

// History paginates by three fields, including the business of the last item.
// Never derive the next cursor from the filtered rows (articles and live streams are skipped).
fn history_cursor(s: &str) -> Result<(&str, &str, &str)> {
    if s.is_empty() {
        return Ok(("0", "0", ""));
    }
    let parts = s.split(':').collect::<Vec<_>>();
    match parts.as_slice() {
        [max, time, kind]
            if max.parse::<u64>().is_ok()
                && number(time).is_some()
                && kind.len() <= 32
                && kind
                    .bytes()
                    .all(|v| v.is_ascii_alphanumeric() || v == b'-' || v == b'_') =>
        {
            Ok((max, time, kind))
        }
        _ => Err(Error::Invalid("列表已变化，请刷新".into())),
    }
}

impl Bilibili {
    pub async fn library_page(
        &self,
        kind: &str,
        target: &str,
        mid: &str,
        cursor: &str,
    ) -> Result<Page> {
        let page = if cursor.is_empty() || kind == "history" {
            1
        } else {
            cursor
                .parse::<usize>()
                .ok()
                .filter(|n| (1..=100000).contains(n))
                .ok_or_else(|| Error::Invalid("列表已变化，请刷新".into()))?
        };
        let mut args = vec![("pn", page.to_string()), ("ps", SIZE.to_string())];
        let path = match kind {
            "favorites" | "collected" => {
                args.push(("up_mid", id(mid)?));
                if kind == "favorites" {
                    "/x/v3/fav/folder/created/list"
                } else {
                    "/x/v3/fav/folder/collected/list"
                }
            }
            "folder" => {
                args.extend([("media_id", id(target)?), ("platform", "web".into())]);
                "/x/v3/fav/resource/list"
            }
            "space" => {
                args.extend([
                    ("mid", id(target)?),
                    ("order", "pubdate".into()),
                    ("tid", "0".into()),
                    ("keyword", String::new()),
                ]);
                "/x/space/wbi/arc/search"
            }
            "later" => {
                args.clear();
                "/x/v2/history/toview"
            }
            "history" => {
                let (max, time, business) = history_cursor(cursor)?;
                args = vec![
                    ("max", max.into()),
                    ("view_at", time.into()),
                    ("business", business.into()),
                    ("ps", SIZE.to_string()),
                ];
                "/x/web-interface/history/cursor"
            }
            "anime" | "series" => {
                args.extend([
                    ("vmid", id(mid)?),
                    ("type", if kind == "anime" { "1" } else { "2" }.into()),
                ]);
                "/x/space/bangumi/follow/list"
            }
            _ => return Err(Error::Invalid("不支持此 Bilibili 页面".into())),
        };
        let data = self
            .api(path, &args, kind == "space")
            .await
            .map_err(|error| {
                let restricted = match &error {
                    Error::Network(e) => e
                        .status()
                        .is_some_and(|s| matches!(s.as_u16(), 403 | 412 | 429)),
                    Error::Api {
                        code: -352 | -412 | -799 | -509,
                        ..
                    } => true,
                    _ => false,
                };
                if restricted {
                    Error::Invalid("Bilibili 暂时限制了访问，请稍后重试".into())
                } else {
                    error
                }
            })?;
        parse_page(kind, &data, page, cursor)
    }
}

fn parse_page(kind: &str, data: &Value, page: usize, cursor: &str) -> Result<Page> {
    let (list, total, title) = match kind {
        "space" => (
            &data["list"]["vlist"],
            &data["page"]["count"],
            String::new(),
        ),
        "folder" => (
            &data["medias"],
            &data["info"]["media_count"],
            string(&data["info"], "title"),
        ),
        "anime" | "series" => (&data["list"], &data["total"], String::new()),
        _ => (&data["list"], &data["count"], String::new()),
    };
    let raw = match list {
        Value::Array(values) => values.as_slice(),
        Value::Null
            if total == 0
                || data.get("list").is_some_and(Value::is_null)
                || (kind == "folder" && data.get("medias").is_some()) =>
        {
            &[]
        }
        _ => return Err(Error::Protocol("内容列表格式不正确".into())),
    };
    let next = if kind == "later" || raw.is_empty() {
        String::new()
    } else if kind == "history" {
        let c = &data["cursor"];
        let token = format!(
            "{}:{}:{}",
            string(c, "max"),
            string(c, "view_at"),
            string(c, "business")
        );
        if token != cursor && history_cursor(&token).is_ok() && c["max"] != 0 {
            token
        } else {
            String::new()
        }
    } else if data["has_more"].as_bool().unwrap_or_else(|| {
        total
            .as_u64()
            .map_or(raw.len() >= SIZE, |t| t > (page * SIZE) as u64)
    }) {
        (page + 1).to_string()
    } else {
        String::new()
    };
    let mut seen = HashSet::new();
    let items = raw
        .iter()
        .filter_map(|v| item(kind, v))
        .filter(|v| seen.insert(v.address.clone()))
        .collect();
    Ok(Page { title, items, next })
}
