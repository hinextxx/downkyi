//! Fetch the Stein graph once per task. Only numeric CIDs become file names.
mod expression;

use crate::{Error, Result, bilibili::Bilibili, model::ContentPage};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

fn invalid() -> Error {
    Error::Protocol("互动视频的剧情数据不完整或包含暂不支持的玩法".into())
}
fn positive(v: &Value) -> Result<u64> {
    v.as_u64().filter(|n| *n > 0).ok_or_else(invalid)
}
fn text(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}
fn flag(v: &Value) -> bool {
    v == true || v == 1
}
fn list(v: &Value) -> Result<&[Value]> {
    match v {
        Value::Array(items) => Ok(items),
        Value::Null => Ok(&[]),
        _ => Err(invalid()),
    }
}

pub(super) async fn fetch(client: &Bilibili, page: &ContentPage) -> Result<Value> {
    let player = client.player(page).await?;
    let version = positive(&player["interaction"]["graph_version"])?.to_string();
    let mut story = json!({
        "version":version, "nodes":{}, "sidecars":{},"variables":[],
        "panorama":flag(&player["options"]["is_360"]),
        "allowBacktracking":true,"allowProgress":true,
    });
    let initial = page.cid.parse::<u64>().map_err(|_| invalid())?;
    let mut pending = VecDeque::from([(None, initial)]);
    let mut scheduled = BTreeMap::new();
    let mut types = BTreeMap::new();
    while let Some((edge, cid)) = pending.pop_front() {
        let mut params = vec![
            ("bvid", page.bvid.clone()),
            ("graph_version", version.clone()),
        ];
        if let Some(key) = edge {
            params.push(("edge_id", format!("{key}")));
        }
        let data = client.api("/x/stein/edgeinfo_v2", &params, false).await?;
        let id = positive(&data["edge_id"])?;
        if edge.is_some_and(|expected| expected != id) {
            return Err(invalid());
        }
        let mut local = BTreeMap::new();
        for var in list(&data["hidden_vars"])? {
            let name = text(&var["id_v2"]);
            let kind = var["type"].as_i64().ok_or_else(invalid)?;
            if !name.starts_with('$')
                || name.len() < 2
                || !name[1..]
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || c == b'_')
                || !matches!(kind, 1 | 2)
                || var["skip_overwrite"].as_i64().unwrap_or(0) != 0
                || local.insert(name.to_owned(), kind).is_some()
            {
                return Err(invalid());
            }
            if edge.is_none() {
                story["variables"].as_array_mut().unwrap().push(json!({
                    "id":name,"name":text(&var["name"]),"random":kind==2,"shown":flag(&var["is_show"]),
                    "value":var["value"].as_f64().ok_or_else(invalid)?
                }));
            }
        }
        if edge.is_none() {
            scheduled.insert(id, cid);
            story["start"] = json!(id.to_string());
            types = local;
        } else if types != local {
            return Err(invalid());
        }
        if flag(&data["no_tutorial"]) {
            story["allowProgress"] = json!(false);
        }
        if flag(&data["no_tutorial"]) || flag(&data["no_backtracking"]) {
            story["allowBacktracking"] = json!(false);
        }
        let questions = list(&data["edges"]["questions"])?;
        let leaf = match data["is_leaf"].as_i64() {
            Some(0) => false,
            Some(1) => true,
            _ => return Err(invalid()),
        };
        if questions.len() > 1 {
            return Err(invalid());
        }
        let mut node = json!({"title":text(&data["title"]), "media":format!("videos/{cid}.mp4"), "cid":cid.to_string(),
            "type":-1,"duration":-1,"pause":false,"startTimeR":0,"choices":[]});
        if let Some(q) = questions.first() {
            let kind = q["type"].as_i64().ok_or_else(invalid)?;
            let duration = q["duration"].as_i64().ok_or_else(invalid)?;
            let pause = q["pause_video"].as_i64().unwrap_or(0);
            let start = q["start_time_r"].as_i64().unwrap_or(0);
            let choices = list(&q["choices"])?;
            if !(0..=2).contains(&kind)
                || !matches!(pause, 0 | 1)
                || duration == 0
                || duration < -1
                || (kind == 0
                    && (duration != -1
                        || pause != 0
                        || choices.len() != 1
                        || !text(&choices[0]["condition"]).trim().is_empty()))
                || (kind != 0 && pause == 0 && (duration < 1 || start != duration))
                || (duration > 0 && choices.iter().filter(|c| flag(&c["is_default"])).count() != 1)
            {
                return Err(invalid());
            }
            node["type"] = json!(kind);
            node["duration"] = json!(duration);
            node["pause"] = json!(pause == 1);
            node["startTimeR"] = json!(start);
            for c in choices {
                let dest = positive(&c["id"])?;
                let target = positive(&c["cid"])?;
                if flag(&c["is_hidden"]) {
                    return Err(invalid());
                }
                match scheduled.insert(dest, target) {
                    Some(previous) if previous != target => return Err(invalid()),
                    None if scheduled.len() > 2000 => return Err(invalid()),
                    None => pending.push_back((Some(dest), target)),
                    _ => {}
                }
                let position = |key: &str, size: &str| -> Result<Option<f64>> {
                    if kind != 2 {
                        return Ok(None);
                    }
                    let extent = positive(&data["edges"]["dimension"][size])? as f64;
                    let value = c[key]
                        .as_f64()
                        .filter(|n| (0.0..=extent).contains(n))
                        .ok_or_else(invalid)?;
                    Ok(Some(100.0 * value / extent))
                };
                let (condition, actions) =
                    expression::parse(text(&c["condition"]), text(&c["native_action"]), &types)?;
                node["choices"].as_array_mut().unwrap().push(json!({
                    "target":dest.to_string(),"text":text(&c["option"]),"isDefault":flag(&c["is_default"]),
                    "x":position("x","width")?,"y":position("y","height")?,"condition":condition,"actions":actions
                }));
            }
        }
        if leaf != list(&node["choices"])?.is_empty() {
            return Err(invalid());
        }
        story["nodes"][id.to_string()] = node;
    }
    Ok(story)
}

// Validate again when resuming. Media paths and graph IDs never come from a title.
pub(super) fn segments(story: &Value, initial: &str) -> Result<BTreeSet<u64>> {
    let nodes = story["nodes"].as_object().ok_or_else(invalid)?;
    if nodes.len() > 2000 || story["nodes"][text(&story["start"])]["cid"] != initial {
        return Err(invalid());
    }
    let mut cids = BTreeSet::new();
    for node in nodes.values() {
        let cid = text(&node["cid"])
            .parse::<u64>()
            .ok()
            .filter(|n| *n > 0)
            .ok_or_else(invalid)?;
        if node["media"] != format!("videos/{cid}.mp4") {
            return Err(invalid());
        }
        for c in list(&node["choices"])? {
            if !nodes.contains_key(text(&c["target"])) {
                return Err(invalid());
            }
        }
        cids.insert(cid);
    }
    Ok(cids)
}

pub(super) fn html(story: &Value) -> Result<String> {
    // Keep titles, captions and comments in JSON, including literal closing script tags.
    let data = serde_json::to_string(story)?
        .replace('<', "\\u003c")
        .replace('>', "\\u003e")
        .replace('&', "\\u0026")
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029");
    Ok(include_str!("player.html").replacen("__DOWNKYI_STORY__", &data, 1))
}
