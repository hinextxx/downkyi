//! Relative output names. Expand metadata only after splitting the user-supplied path.
use crate::{
    Error, Result, artifacts,
    model::{ContentPage, safe_filename},
};
use std::path::{Path, PathBuf};
use tokio::fs;

fn invalid() -> Error {
    Error::Invalid("命名模板无效，请检查字段和目录层级".into())
}

pub fn render(
    template: &str,
    group: bool,
    page: &ContentPage,
    quality: u32,
    codec: u32,
) -> Result<Vec<String>> {
    let template = template.trim();
    if template.is_empty() {
        let mut parts = Vec::new();
        if group && page.kind != "interactive" {
            parts.push(safe_filename(page.content_name()));
        }
        parts.push(page.file_stem());
        return Ok(parts);
    }
    if template.len() > 512
        || template.matches('/').count() > 5
        || template
            .chars()
            .any(|c| c.is_control() || "<>:\"\\|?*".contains(c))
    {
        return Err(invalid());
    }
    let number = page.number();
    let resolution = match quality {
        0 => "-",
        16 => "360P",
        32 => "480P",
        64 => "720P",
        74 => "720P60",
        80 => "1080P",
        100 => "AI",
        112 => "1080P+",
        116 => "1080P60",
        120 => "4K",
        122 => "4K SDR+",
        125 => "HDR",
        126 => "Dolby Vision",
        127 => "8K",
        _ => &quality.to_string(),
    };
    let encoding = match codec {
        7 => "AVC",
        12 => "HEVC",
        13 => "AV1",
        0 if quality != 0 => "DURL",
        _ => "-",
    };
    template
        .split('/')
        .map(|part| {
            if part.trim_matches(['.', ' ']).trim().is_empty() {
                return Err(invalid());
            }
            let mut rest = part;
            let mut name = String::new();
            while let Some((prefix, tail)) = rest.split_once('{') {
                if prefix.contains('}') {
                    return Err(invalid());
                }
                let (key, suffix) = tail.split_once('}').ok_or_else(invalid)?;
                let field = match key {
                    "title" | "视频标题" => page.content_name(),
                    "episode" | "分集标题" => &page.title,
                    "index" | "序号" => &number,
                    "author" | "UP主" => &page.author,
                    "date" | "发布时间" => &page.published,
                    "bv" | "BV号" => &page.bvid,
                    "av" | "AV号" => &page.aid,
                    "quality" | "画质" => resolution,
                    "codec" | "编码" => encoding,
                    _ => return Err(invalid()),
                };
                name.push_str(prefix);
                name.push_str(if field.trim().is_empty() { "-" } else { field });
                rest = suffix;
            }
            if rest.contains('}') {
                return Err(invalid());
            }
            name.push_str(rest);
            let name = safe_filename(&name);
            if name.eq_ignore_ascii_case(".downkyi-staging") {
                return Err(invalid());
            }
            Ok(name)
        })
        .collect()
}

pub fn preview(template: &str, group: bool) -> Result<String> {
    let page = ContentPage {
        title: "Islands".into(),
        content_title: "Planet Earth".into(),
        author: "Nature".into(),
        published: "2025-03-18".into(),
        index: 1,
        total_episodes: 12,
        bvid: "BV17x411w7KC".into(),
        aid: "170001".into(),
        ..Default::default()
    };
    Ok(format!(
        "{}.mp4",
        render(template, group, &page, 120, 12)?.join("/")
    ))
}

pub async fn destination(root: &Path, mut parts: Vec<String>) -> Result<(PathBuf, String)> {
    let stem = parts.pop().ok_or_else(invalid)?;
    fs::create_dir_all(root).await?;
    let root = fs::canonicalize(root).await?;
    let mut dir = root.clone();
    for part in parts {
        dir.push(part);
        artifacts::directory(&dir).await?;
        dir = fs::canonicalize(dir).await?;
        if !dir.starts_with(&root) {
            return Err(invalid());
        }
    }
    Ok((dir, stem))
}

pub fn nfo(page: &ContentPage) -> String {
    use std::fmt::Write;
    let episode = page.total_episodes > 1 || !page.episode_id.is_empty();
    let root = if episode { "episodedetails" } else { "movie" };
    let mut xml = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<{root}>\n");
    let mut tag = |name: &str, value: &str| {
        if !value.trim().is_empty() {
            let text = value
                .replace(
                    |c: char| {
                        matches!(c, '\u{fffe}' | '\u{ffff}')
                            || (c.is_control() && !"\t\n\r".contains(c))
                    },
                    "",
                )
                .replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;");
            let _ = writeln!(xml, "  <{name}>{text}</{name}>");
        }
    };
    if episode {
        tag("title", &page.title);
        tag("showtitle", page.content_name());
        tag("episode", &page.index.to_string());
        tag("aired", &page.published);
    } else {
        tag("title", page.content_name());
        tag("premiered", &page.published);
    }
    tag("plot", &page.description);
    tag("studio", &page.author);
    if page.duration > 0 {
        tag("runtime", &page.duration.div_ceil(60).to_string());
    }
    tag(
        "id",
        if page.bvid.is_empty() {
            &page.aid
        } else {
            &page.bvid
        },
    );
    let _ = writeln!(xml, "</{root}>");
    xml
}
