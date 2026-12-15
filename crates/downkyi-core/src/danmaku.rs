//! Bilibili's protobuf fields follow the upstream dm.proto contract.
use crate::{Error, Result, bilibili::Bilibili};
use prost::Message;

#[derive(Clone, PartialEq, Message)]
struct WebView {
    #[prost(message, optional, tag = "4")]
    segment: Option<SegmentConfig>,
}
#[derive(Clone, PartialEq, Message)]
struct SegmentConfig {
    #[prost(int64, tag = "2")]
    total: i64,
}
#[derive(Clone, PartialEq, Message)]
struct Segment {
    #[prost(message, repeated, tag = "1")]
    comments: Vec<Comment>,
}
#[derive(Clone, PartialEq, Message)]
pub struct Comment {
    #[prost(int64, tag = "1")]
    pub id: i64,
    #[prost(int32, tag = "2")]
    pub progress: i32,
    #[prost(int32, tag = "3")]
    pub mode: i32,
    #[prost(int32, tag = "4")]
    pub size: i32,
    #[prost(uint32, tag = "5")]
    pub color: u32,
    #[prost(string, tag = "6")]
    pub sender: String,
    #[prost(string, tag = "7")]
    pub text: String,
    #[prost(int64, tag = "8")]
    pub created: i64,
    #[prost(int32, tag = "11")]
    pub pool: i32,
}
pub async fn fetch(client: &Bilibili, cid: &str) -> Result<Vec<Comment>> {
    let bytes = client
        .binary(
            "/x/v2/dm/web/view",
            &[("type", "1".into()), ("oid", cid.into())],
        )
        .await?;
    let view = WebView::decode(bytes.as_slice())
        .map_err(|_| Error::Protocol("弹幕元数据格式不正确".into()))?;
    let total = view
        .segment
        .map(|s| s.total)
        .filter(|n| (0..=4096).contains(n))
        .ok_or_else(|| Error::Protocol("弹幕元数据缺少有效分段数量".into()))?;
    let mut comments = Vec::new();
    let mut decoded_size = 0;
    for segment in 1..=total {
        let bytes = client
            .binary(
                "/x/v2/dm/web/seg.so",
                &[
                    ("type", "1".into()),
                    ("oid", cid.into()),
                    ("segment_index", segment.to_string()),
                ],
            )
            .await?;
        decoded_size += bytes.len();
        if decoded_size > 64 * 1024 * 1024 {
            return Err(Error::Protocol("弹幕数据过大".into()));
        }
        let bucket = Segment::decode(bytes.as_slice())
            .map_err(|_| Error::Protocol("弹幕分段格式不正确".into()))?;
        // Empty buckets do not end the stream: every declared segment is fetched.
        if comments.len() + bucket.comments.len() > 500_000 {
            return Err(Error::Protocol("弹幕数量过多".into()));
        }
        comments.extend(bucket.comments);
    }
    comments.sort_by_key(|c| c.progress);
    Ok(comments)
}
fn xml_valid(text: &str) -> bool {
    text.chars().all(|c| matches!(c,'\t'|'\n'|'\r'|'\u{20}'..='\u{d7ff}'|'\u{e000}'..='\u{fffd}'|'\u{10000}'..='\u{10ffff}'))
}
fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}
pub fn xml(comments: &[Comment], cancel: &tokio_util::sync::CancellationToken) -> Result<String> {
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<i>\n");
    for c in comments {
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        if out.len() > 128 * 1024 * 1024 {
            return Err(Error::Protocol("弹幕输出过大".into()));
        }
        if !xml_valid(&c.text) || !xml_valid(&c.sender) {
            continue;
        }
        out.push_str(&format!(
            "<d p=\"{:.3},{},{},{},{},{},{},{}\">{}</d>\n",
            c.progress.max(0) as f64 / 1000.0,
            c.mode,
            c.size,
            c.color,
            c.created,
            c.pool,
            xml_escape(&c.sender),
            c.id,
            xml_escape(&c.text)
        ));
    }
    out.push_str("</i>\n");
    Ok(out)
}
fn timestamp(ms: i64) -> String {
    let cs = ms.max(0) / 10;
    format!(
        "{}:{:02}:{:02}.{:02}",
        cs / 360000,
        (cs / 6000) % 60,
        (cs / 100) % 60,
        cs % 100
    )
}
pub fn ass(comments: &[Comment], cancel: &tokio_util::sync::CancellationToken) -> Result<String> {
    let mut out = String::from(
        "[Script Info]\nScriptType: v4.00+\nPlayResX: 1920\nPlayResY: 1080\nWrapStyle: 2\n\n[V4+ Styles]\nFormat: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\nStyle: Default,sans-serif,40,&H00FFFFFF,&H00FFFFFF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,1,0,7,0,0,0,1\n\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n",
    );
    let mut lanes = [0i64; 24];
    for c in comments {
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        if out.len() > 128 * 1024 * 1024 {
            return Err(Error::Protocol("弹幕输出过大".into()));
        }
        if !(1..=6).contains(&c.mode) || c.progress < 0 {
            continue;
        }
        let start = c.progress as i64;
        let lane = lanes
            .iter()
            .position(|end| *end <= start)
            .unwrap_or_else(|| lanes.iter().enumerate().min_by_key(|(_, n)| **n).unwrap().0);
        lanes[lane] = start + 1200;
        let y = 16 + lane * 42;
        let width = (c.text.chars().count() * 40).min(4000);
        let position = match c.mode {
            4 => format!("\\an2\\pos(960,{})", 1060 - lane * 42),
            5 => format!("\\an8\\pos(960,{y})"),
            6 => format!("\\move(-{width},{y},1920,{y})"),
            _ => format!("\\move(1920,{y},-{width},{y})"),
        };
        let color = format!(
            "{:02X}{:02X}{:02X}",
            c.color & 255,
            (c.color >> 8) & 255,
            (c.color >> 16) & 255
        );
        let text = c
            .text
            .replace('\\', "\\\\")
            .replace('{', "\\{")
            .replace('}', "\\}")
            .replace('\n', "\\N")
            .replace('\r', "");
        out.push_str(&format!(
            "Dialogue: 0,{},{},Default,,0,0,0,,{{{}\\c&H{}&}}{}\n",
            timestamp(start),
            timestamp(start + 8000),
            position,
            color,
            text
        ));
    }
    Ok(out)
}
