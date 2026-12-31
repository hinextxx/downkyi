use crate::{
    Error, Result,
    model::*,
    network::{Clients, Route},
};
use md5::{Digest, Md5};
use regex::Regex;
use reqwest::cookie::{CookieStore, Jar};
use reqwest::{Client, Response};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::BTreeMap, sync::Arc, time::Duration};
use tokio::sync::{Mutex, RwLock};
use url::Url;

const MIXIN: [usize; 64] = [
    46, 47, 18, 2, 53, 8, 23, 32, 15, 50, 10, 31, 58, 3, 45, 35, 27, 43, 5, 49, 33, 9, 42, 19, 29,
    28, 14, 39, 12, 38, 41, 13, 37, 48, 7, 16, 24, 55, 40, 61, 26, 17, 0, 1, 60, 51, 30, 4, 22, 25,
    54, 21, 56, 59, 6, 63, 57, 62, 11, 36, 20, 34, 44, 52,
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContentRef {
    Video(String),
    Archive(String),
    Episode(String),
    Season(String),
    CourseEpisode(String),
    CourseSeason(String),
}

pub(crate) fn share_link(input: &str) -> Result<Option<Url>> {
    if input.len() > 8192 {
        return Err(Error::Invalid("链接过长".into()));
    }
    let re = Regex::new(r"(?i)https?://[^\s<>]+").unwrap();
    let mut matches = re.find_iter(input);
    let Some(raw) = matches.next() else {
        return Ok(None);
    };
    if matches.next().is_some() {
        return Err(Error::Invalid("请一次输入一个链接".into()));
    }
    let mut url = Url::parse(
        raw.as_str()
            .trim_end_matches(['。', '，', '）', '】', ')', ',']),
    )
    .map_err(|_| Error::Invalid("链接格式不正确".into()))?;
    if !url.username().is_empty() || url.password().is_some() || url.port().is_some() {
        return Err(Error::Invalid("链接包含不支持的用户信息或端口".into()));
    }
    url.set_scheme("https")
        .map_err(|_| Error::Invalid("链接格式不正确".into()))?;
    Ok(Some(url))
}

fn shared_part(url: &Url) -> Result<Option<usize>> {
    let mut parts = url
        .query_pairs()
        .filter(|(key, _)| key.eq_ignore_ascii_case("p"));
    let Some((_, value)) = parts.next() else {
        return Ok(None);
    };
    if parts.next().is_some() || !value.bytes().all(|b| b.is_ascii_digit()) {
        return Err(Error::Invalid("链接包含重复或无效的分 P 参数".into()));
    }
    let index = value
        .parse::<i32>()
        .ok()
        .filter(|n| *n > 0)
        .ok_or_else(|| Error::Invalid("分 P 参数必须是正整数".into()))?;
    Ok(Some(index as usize - 1))
}

pub fn parse_ref(input: &str) -> Result<ContentRef> {
    let url = share_link(input)?;
    let (text, course) = if let Some(ref url) = url {
        if !is_bilibili(url) {
            return Err(Error::Invalid("请输入 Bilibili 内容链接".into()));
        }
        let path = url.path().trim_end_matches('/');
        let path = path
            .strip_prefix("/zh-Hans")
            .or_else(|| path.strip_prefix("/zh-Hant"))
            .or_else(|| path.starts_with("/s/video/").then(|| &path[2..]))
            .unwrap_or(path);
        if path.starts_with("/video/") {
            shared_part(url)?;
        }
        let id = ["/video/", "/bangumi/play/", "/cheese/play/"]
            .into_iter()
            .find_map(|prefix| path.strip_prefix(prefix))
            .ok_or_else(|| Error::Invalid("不支持此 Bilibili 页面".into()))?;
        (id, path.starts_with("/cheese/"))
    } else {
        (input.trim(), false)
    };
    if Regex::new(r"^BV[0-9A-Za-z]{10}$").unwrap().is_match(text) {
        return Ok(ContentRef::Video(text.to_string()));
    }
    if let Some(c) = Regex::new(r"^(av|ep|ss)([1-9][0-9]{0,18})$")
        .unwrap()
        .captures(text)
    {
        let id = c[2].to_string();
        return Ok(match (&c[1], course) {
            ("av", _) => ContentRef::Archive(id),
            ("ep", true) => ContentRef::CourseEpisode(id),
            ("ep", false) => ContentRef::Episode(id),
            (_, true) => ContentRef::CourseSeason(id),
            _ => ContentRef::Season(id),
        });
    }
    Err(Error::Invalid(
        "支持 BV / av 号、视频、番剧和课程链接".into(),
    ))
}

pub fn is_bilibili(url: &Url) -> bool {
    url.scheme() == "https"
        && url
            .host_str()
            .is_some_and(|h| h == "bilibili.com" || h.ends_with(".bilibili.com"))
}

pub fn sign_wbi(
    mut params: BTreeMap<String, String>,
    image: &str,
    sub: &str,
    timestamp: u64,
) -> Result<String> {
    if [image, sub]
        .iter()
        .any(|s| s.len() != 32 || !s.bytes().all(|b| b.is_ascii_alphanumeric()))
    {
        return Err(Error::Protocol("WBI 密钥格式不正确".into()));
    }
    let origin = format!("{image}{sub}").into_bytes();
    let key: String = MIXIN[..32].iter().map(|&i| origin[i] as char).collect();
    params.insert("wts".into(), timestamp.to_string());
    let mut form = url::form_urlencoded::Serializer::new(String::new());
    for (key, value) in params {
        form.append_pair(
            &key,
            &value
                .chars()
                .filter(|c| !"!'()*".contains(*c))
                .collect::<String>(),
        );
    }
    let query = form.finish();
    let digest = format!("{:x}", Md5::digest(format!("{query}{key}")));
    Ok(format!("{query}&w_rid={digest}"))
}

#[derive(Clone)]
pub struct Bilibili {
    clients: Arc<std::sync::RwLock<Clients>>,
    cookie: Arc<RwLock<String>>,
    keys: Arc<Mutex<Option<(String, String)>>>,
    qr_sessions: Arc<Mutex<BTreeMap<String, LoginSession>>>,
}
#[derive(Clone)]
struct LoginSession {
    client: Client,
    jar: Arc<Jar>,
}

impl LoginSession {
    async fn follow_callback(&self, raw: &str) -> Result<()> {
        let mut url = Url::parse(raw).map_err(|_| Error::Protocol("登录回调地址不正确".into()))?;
        let mut remaining = 5;
        loop {
            if url.scheme() != "https"
                || url.port().is_some()
                || !url.username().is_empty()
                || url.password().is_some()
            {
                return Err(Error::Protocol("登录回调不是可信 HTTPS 地址".into()));
            }
            // The web login can end at the games SSO landing URL, either directly
            // or via Location. Never request it or copy credentials from its query.
            if url.host_str() == Some("passport.biligame.com")
                && matches!(
                    url.path(),
                    "/x/passport-login/web/crossDomain" | "/crossDomain"
                )
            {
                return Ok(());
            }
            if !is_bilibili(&url) {
                return Err(Error::Protocol("登录回调不是可信 HTTPS 地址".into()));
            }
            if remaining == 0 {
                return Err(Error::Protocol("登录回调跳转过多".into()));
            }
            remaining -= 1;
            let response = self
                .client
                .get(url.clone())
                .send()
                .await?
                .error_for_status()?;
            if !response.status().is_redirection() {
                return Ok(());
            }
            let location = response
                .headers()
                .get(reqwest::header::LOCATION)
                .and_then(|v| v.to_str().ok())
                .ok_or_else(|| Error::Protocol("登录跳转缺少地址".into()))?;
            url = url
                .join(location)
                .map_err(|_| Error::Protocol("登录跳转地址不正确".into()))?;
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub logged_in: bool,
    pub name: String,
    pub avatar: String,
    pub mid: String,
    #[serde(default)]
    pub persistence: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QrLogin {
    pub key: String,
    pub url: String,
}
#[derive(Debug, Clone)]
pub struct Stream {
    pub audio_codec: String,
    pub id: u32,
    pub codec: u32,
    pub urls: Vec<String>,
    pub size: u64,
}
#[derive(Debug, Clone)]
pub struct Playback {
    pub video: Vec<Stream>,
    pub audio: Vec<Stream>,
    pub durl: Vec<Stream>,
    pub quality: u32,
    pub qualities: Vec<Quality>,
    advertised: Vec<u32>,
}
#[derive(Debug, Clone)]
pub struct Subtitle {
    pub ai: bool,
    pub language: String,
    pub label: String,
    pub url: String,
}

impl Subtitle {
    fn locale(&self) -> String {
        let lang = self
            .language
            .strip_prefix("ai-")
            .unwrap_or(&self.language)
            .to_lowercase();
        match lang.as_str() {
            "zh" | "zh-cn" | "zh-hans" | "zh-sg" => "zh-Hans".into(),
            "zh-tw" | "zh-hk" | "zh-hant" | "zh-mo" => "zh-Hant".into(),
            _ => lang.split('-').next().unwrap_or("").into(),
        }
    }
}

/// Keep all tracks by default. A preferred type falls back within the same language only.
pub fn select_subtitles(mut tracks: Vec<Subtitle>, selection: &ContentSelection) -> Vec<Subtitle> {
    if selection.subtitle_language != "all" {
        tracks.retain(|t| t.locale() == selection.subtitle_language);
    }
    if selection.subtitle_type != "all" {
        let ai = selection.subtitle_type == "ai";
        let preferred: std::collections::HashSet<_> = tracks
            .iter()
            .filter(|t| t.ai == ai)
            .map(Subtitle::locale)
            .collect();
        tracks.retain(|t| t.ai == ai || !preferred.contains(&t.locale()));
    }
    tracks
}

pub(crate) fn string(value: &Value, key: &str) -> String {
    match &value[key] {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}
fn number(value: &Value, key: &str) -> u64 {
    value[key].as_u64().unwrap_or_default()
}
pub(crate) fn secure_resource_url(raw: &str) -> Result<String> {
    let raw = if raw.starts_with("//") {
        format!("https:{raw}")
    } else {
        raw.into()
    };
    let mut url = Url::parse(&raw).map_err(|_| Error::Protocol("资源地址不正确".into()))?;
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() {
        return Err(Error::Protocol("资源地址必须使用 HTTPS".into()));
    }
    // Older API responses still contain http CDN URLs. Upgrade before any request.
    url.set_scheme("https")
        .map_err(|_| Error::Protocol("资源地址不正确".into()))?;
    Ok(url.into())
}
fn required_data(value: Value) -> Result<Value> {
    let code = value["code"]
        .as_i64()
        .ok_or_else(|| Error::Protocol("响应缺少 code".into()))?;
    if code != 0 {
        return Err(Error::Api {
            code,
            message: value["message"].as_str().unwrap_or("请求失败").into(),
        });
    }
    value
        .get("data")
        .or_else(|| value.get("result"))
        .filter(|v| !v.is_null())
        .cloned()
        .ok_or_else(|| Error::Protocol("响应缺少有效内容".into()))
}

impl Bilibili {
    pub fn new(cookie: String) -> Result<Self> {
        Self::with_route(cookie, &Route::default())
    }
    pub(crate) fn with_route(cookie: String, route: &Route) -> Result<Self> {
        Ok(Self {
            clients: Arc::new(std::sync::RwLock::new(Clients::new(route)?)),
            cookie: Arc::new(RwLock::new(cookie)),
            keys: Arc::new(Mutex::new(None)),
            qr_sessions: Arc::new(Mutex::new(BTreeMap::new())),
        })
    }
    async fn response(&self, url: &str, cookie: &str) -> Result<Response> {
        let parsed = Url::parse(url).map_err(|_| Error::Invalid("请求地址不正确".into()))?;
        if !is_bilibili(&parsed) {
            return Err(Error::Invalid("拒绝向非 Bilibili 地址发送账号凭据".into()));
        }
        let mut request = self
            .api_client()
            .get(parsed)
            .header("Referer", "https://www.bilibili.com/");
        if !cookie.is_empty() {
            request = request.header("Cookie", cookie);
        }
        Ok(request.send().await?.error_for_status()?)
    }
    pub async fn api(&self, path: &str, params: &[(&str, String)], signed: bool) -> Result<Value> {
        let query = if signed {
            let mut keys = self.keys.lock().await;
            if keys.is_none() {
                let cookie = self.cookie.read().await.clone();
                let nav: Value = self
                    .response("https://api.bilibili.com/x/web-interface/nav", &cookie)
                    .await?
                    .json()
                    .await?;
                let code = nav["code"].as_i64().unwrap_or(i64::MIN);
                if code != 0 && code != -101 {
                    return Err(Error::Api {
                        code,
                        message: "无法取得 WBI 密钥".into(),
                    });
                }
                let key = |field: &str| -> Result<String> {
                    let raw = nav["data"]["wbi_img"][field]
                        .as_str()
                        .ok_or_else(|| Error::Protocol("缺少 WBI 密钥".into()))?;
                    let url =
                        Url::parse(raw).map_err(|_| Error::Protocol("WBI 地址不正确".into()))?;
                    let name = url
                        .path_segments()
                        .and_then(|mut p| p.next_back())
                        .unwrap_or("");
                    Ok(name.split('.').next().unwrap_or("").to_owned())
                };
                *keys = Some((key("img_url")?, key("sub_url")?));
            }
            let (image, sub) = keys.as_ref().unwrap();
            sign_wbi(
                params
                    .iter()
                    .map(|(k, v)| (k.to_string(), v.clone()))
                    .collect(),
                image,
                sub,
                now_ms() / 1000,
            )?
        } else {
            url::form_urlencoded::Serializer::new(String::new())
                .extend_pairs(params.iter().map(|(k, v)| (*k, v.as_str())))
                .finish()
        };
        let cookie = self.cookie.read().await.clone();
        let value: Value = self
            .response(&format!("https://api.bilibili.com{path}?{query}"), &cookie)
            .await?
            .json()
            .await?;
        if signed && value["code"].as_i64() == Some(-403) {
            *self.keys.lock().await = None;
        }
        required_data(value)
    }
    pub async fn session(&self) -> Result<Session> {
        let cookie = self.cookie.read().await.clone();
        if cookie.is_empty() {
            return Ok(Session::default());
        }
        self.validate_cookie(&cookie).await
    }
    async fn validate_cookie(&self, cookie: &str) -> Result<Session> {
        let data = required_data(
            self.response("https://api.bilibili.com/x/web-interface/nav", cookie)
                .await?
                .json()
                .await?,
        )?;
        if data["isLogin"] != true {
            return Err(Error::Invalid("Cookie 未通过登录验证".into()));
        }
        if data["mid"].as_u64().filter(|n| *n > 0).is_none() {
            return Err(Error::Protocol("登录响应缺少账号身份".into()));
        }
        Ok(Session {
            logged_in: true,
            name: string(&data, "uname"),
            avatar: string(&data, "face"),
            mid: string(&data, "mid"),
            persistence: String::new(),
        })
    }
    pub async fn verify_cookie(&self, cookie: &str) -> Result<Session> {
        if cookie.contains(['\n', '\r']) {
            return Err(Error::Invalid("请粘贴 Cookie header 的值".into()));
        }
        self.validate_cookie(
            cookie
                .trim()
                .strip_prefix("Cookie:")
                .unwrap_or(cookie)
                .trim(),
        )
        .await
    }
    pub async fn set_cookie(&self, cookie: String) {
        *self.cookie.write().await = cookie;
    }
    pub async fn cancel_qr(&self) {
        self.qr_sessions.lock().await.clear();
    }
    pub async fn begin_qr(&self) -> Result<QrLogin> {
        let jar = Arc::new(Jar::default());
        let route = self.clients.read().unwrap().route.clone();
        let client = route.api()?.cookie_provider(jar.clone()).build()?;
        let response = client
            .get("https://passport.bilibili.com/x/passport-login/web/qrcode/generate")
            .send()
            .await?
            .error_for_status()?;
        let data = required_data(response.json().await?)?;
        let key = string(&data, "qrcode_key");
        let url = string(&data, "url");
        if key.is_empty() || url.is_empty() {
            return Err(Error::Protocol("二维码响应不完整".into()));
        }
        let mut sessions = self.qr_sessions.lock().await;
        sessions.clear();
        sessions.insert(key.clone(), LoginSession { client, jar });
        Ok(QrLogin { key, url })
    }
    pub(crate) async fn poll_qr(&self, key: &str) -> Result<(u32, Option<String>)> {
        let session = self
            .qr_sessions
            .lock()
            .await
            .get(key)
            .cloned()
            .ok_or_else(|| Error::Invalid("二维码会话已结束，请重新生成".into()))?;
        let url = Url::parse_with_params(
            "https://passport.bilibili.com/x/passport-login/web/qrcode/poll",
            [("qrcode_key", key)],
        )
        .map_err(|_| Error::Invalid("二维码标识不正确".into()))?;
        let response = session.client.get(url).send().await?.error_for_status()?;
        let data = required_data(response.json().await?)?;
        let code = data["code"]
            .as_u64()
            .and_then(|code| u32::try_from(code).ok())
            .ok_or_else(|| Error::Protocol("二维码状态缺失".into()))?;
        if code != 0 {
            if code == 86038 {
                self.qr_sessions.lock().await.remove(key);
            }
            return Ok((code, None));
        }
        self.qr_sessions.lock().await.remove(key);
        if let Some(raw) = data["url"].as_str().filter(|s| !s.is_empty()) {
            session.follow_callback(raw).await?;
        }
        // Use only cookies scoped to the API. Engine::commit_login verifies them
        // against /nav once before saving or replacing the current account.
        let nav = Url::parse("https://api.bilibili.com/x/web-interface/nav").unwrap();
        let cookie = session
            .jar
            .cookies(&nav)
            .and_then(|value| value.to_str().ok().map(str::to_owned))
            .ok_or_else(|| Error::Invalid("登录未返回可验证的 Cookie".into()))?;
        Ok((0, Some(cookie)))
    }

    pub async fn expand_link(&self, input: &str) -> Result<String> {
        let mut input = input.trim().to_owned();
        if let Some(short) = share_link(&input)?
            && short.host_str() == Some("b23.tv")
        {
            let part = shared_part(&short)?;
            let id = short.path().trim_matches('/');
            let mut dest = if matches!(
                parse_ref(id),
                Ok(ContentRef::Video(_) | ContentRef::Archive(_))
            ) {
                Url::parse(&format!("https://www.bilibili.com/video/{id}")).unwrap()
            } else {
                let response = self.api_client().get(short).send().await?;
                let location = response
                    .headers()
                    .get("location")
                    .and_then(|v| v.to_str().ok())
                    .ok_or_else(|| Error::Protocol("短链接没有返回跳转地址".into()))?;
                share_link(location)?.ok_or_else(|| Error::Protocol("短链接跳转地址无效".into()))?
            };
            if let Some(part) = part {
                match shared_part(&dest)? {
                    Some(other) if other != part => {
                        return Err(Error::Invalid("短链接中的分 P 参数不一致".into()));
                    }
                    None => {
                        dest.query_pairs_mut()
                            .append_pair("p", &(part + 1).to_string());
                    }
                    _ => {}
                }
            }
            input = dest.to_string();
        }
        Ok(input)
    }

    pub async fn resolve(&self, input: &str) -> Result<Content> {
        let input = self.expand_link(input).await?;
        let reference = parse_ref(&input)?;
        let (path, key, id, kind, signed) = match reference {
            ContentRef::Video(id) => ("/x/web-interface/wbi/view", "bvid", id, "video", true),
            ContentRef::Archive(id) => ("/x/web-interface/wbi/view", "aid", id, "video", true),
            ContentRef::Episode(id) => ("/pgc/view/web/season", "ep_id", id, "bangumi", false),
            ContentRef::Season(id) => ("/pgc/view/web/season", "season_id", id, "bangumi", false),
            ContentRef::CourseEpisode(id) => {
                ("/pugv/view/web/season", "ep_id", id, "cheese", false)
            }
            ContentRef::CourseSeason(id) => {
                ("/pugv/view/web/season", "season_id", id, "cheese", false)
            }
        };
        let data = self.api(path, &[(key, id.clone())], signed).await?;
        let mut content = content_from_response(&data, kind)?;
        if key == "ep_id" {
            let page = content
                .pages
                .iter()
                .find(|page| page.episode_id == id)
                .ok_or_else(|| Error::Invalid("链接指定的剧集不可用".into()))?;
            content.preferred_cid = page.cid.clone();
        } else if kind == "video"
            && let Some(url) = share_link(&input)?
            && let Some(part) = shared_part(&url)?
        {
            let p = data["pages"]
                .get(part)
                .filter(|p| {
                    content
                        .pages
                        .iter()
                        .any(|page| page.cid == string(p, "cid"))
                })
                .ok_or_else(|| Error::Invalid("链接指定的分 P 不存在".into()))?;
            content.preferred_cid = string(p, "cid");
        }
        Ok(content)
    }

    pub async fn playback(&self, page: &ContentPage, quality: u32) -> Result<Playback> {
        let mut params = vec![
            ("cid", page.cid.clone()),
            ("qn", quality.to_string()),
            ("fnval", "4048".into()),
            ("fourk", "1".into()),
        ];
        let (path, signed) = match page.kind.as_str() {
            "bangumi" => {
                params.push(("ep_id", page.episode_id.clone()));
                ("/pgc/player/web/v2/playurl", false)
            }
            "cheese" => {
                params.push(("ep_id", page.episode_id.clone()));
                ("/pugv/player/web/playurl", false)
            }
            _ => {
                if page.bvid.is_empty() {
                    params.push(("avid", page.aid.clone()));
                } else {
                    params.push(("bvid", page.bvid.clone()));
                }
                ("/x/player/wbi/playurl", true)
            }
        };
        let data = self.api(path, &params, signed).await?;
        let data = if page.kind == "bangumi" {
            data.get("video_info")
                .ok_or_else(|| Error::Protocol("番剧播放响应缺少 video_info".into()))?
        } else {
            &data
        };
        playback_from_response(data)
    }

    // A high-qn response may skip Large View or individual SDR levels. Never
    // present an advertised tier until an actual stream confirms its codec.
    pub async fn discover(&self, page: &ContentPage) -> Result<Playback> {
        let mut primary = self.playback(page, 127).await?;
        for id in [80, 112, 116, 120, 122, 100] {
            if primary.qualities.iter().any(|q| q.id == id)
                || !(primary.advertised.contains(&id)
                    || (id == 122
                        && !primary.video.is_empty()
                        && primary.qualities.iter().all(|q| q.id < 122)))
            {
                continue;
            }
            let Ok(other) = self.playback(page, id).await else {
                continue;
            };
            primary
                .qualities
                .extend(other.qualities.into_iter().filter(|q| q.id == id));
            primary.audio.extend(other.audio);
        }
        sort_qualities(&mut primary.qualities);
        primary.qualities.dedup_by_key(|q| (q.id, q.codec));
        Ok(primary)
    }

    // Keep the selected video response intact. Some SDR requests omit the
    // preferred audio, especially 122, even when another qn returns it.
    pub async fn selected(
        &self,
        page: &ContentPage,
        qn: u32,
        audio: Option<u32>,
    ) -> Result<Playback> {
        let qn = if qn == 0 { 127 } else { qn };
        let mut selected = self.playback(page, qn).await?;
        if let Some(wanted) = audio
            && selected.durl.is_empty()
        {
            for probe in [127, 80, 112, 116, 120] {
                if probe == qn || (probe != 127 && (probe >= qn || qn > 122 || qn == 100)) {
                    continue;
                }
                if selected.audio.iter().any(|s| {
                    if wanted == 0 {
                        s.audio_codec == "flac"
                    } else {
                        s.id == wanted
                    }
                }) {
                    break;
                }
                if probe != 127
                    && wanted == 0
                    && selected
                        .audio
                        .iter()
                        .any(|s| s.id == 30280 || s.id == 30250)
                {
                    break;
                }
                if let Ok(extra) = self.playback(page, probe).await {
                    for track in extra.audio {
                        if !selected
                            .audio
                            .iter()
                            .any(|s| s.id == track.id && s.audio_codec == track.audio_codec)
                        {
                            selected.audio.push(track);
                        }
                    }
                }
            }
        }
        Ok(selected)
    }

    pub(crate) async fn player(&self, page: &ContentPage) -> Result<Value> {
        self.api(
            "/x/player/wbi/v2",
            &[
                ("aid", page.aid.clone()),
                ("bvid", page.bvid.clone()),
                ("cid", page.cid.clone()),
            ],
            true,
        )
        .await
    }

    pub async fn subtitles(&self, page: &ContentPage) -> Result<Vec<Subtitle>> {
        let data = self.player(page).await?;
        let Some(items) = data["subtitle"]["subtitles"].as_array() else {
            return Ok(Vec::new());
        };
        items
            .iter()
            .map(|item| {
                let raw = string(item, "subtitle_url");
                let url = secure_resource_url(&raw)?;
                let language = string(item, "lan");
                Ok(Subtitle {
                    ai: number(item, "type") == 1
                        || item
                            .get("ai_type")
                            .and_then(Value::as_u64)
                            .unwrap_or_default()
                            > 0
                        || language.starts_with("ai-"),
                    language,
                    label: string(item, "lan_doc"),
                    url,
                })
            })
            .collect()
    }

    pub async fn public_json(&self, url: &str) -> Result<Value> {
        let url = Url::parse(url).map_err(|_| Error::Invalid("资源地址不正确".into()))?;
        if url.scheme() != "https" {
            return Err(Error::Invalid("资源必须使用 HTTPS".into()));
        }
        // CDN resources never inherit the API client's credentials.
        let response = self
            .api_client()
            .get(url)
            .send()
            .await?
            .error_for_status()?;
        Ok(serde_json::from_slice(
            &bounded_bytes(response, 16 * 1024 * 1024).await?,
        )?)
    }
    pub async fn binary(&self, path: &str, params: &[(&str, String)]) -> Result<Vec<u8>> {
        let url = Url::parse_with_params(
            &format!("https://api.bilibili.com{path}"),
            params.iter().map(|(k, v)| (*k, v.as_str())),
        )
        .map_err(|_| Error::Invalid("接口地址不正确".into()))?;
        let cookie = self.cookie.read().await.clone();
        let read = || async {
            let response = self.response(url.as_str(), &cookie).await?;
            bounded_bytes(response, 32 * 1024 * 1024).await
        };
        match read().await {
            Err(Error::Network(error))
                if error.is_timeout() || error.is_connect() || error.is_body() =>
            {
                read().await
            }
            other => other,
        }
    }
    pub(crate) fn replace_clients(&self, clients: Clients) {
        *self.clients.write().unwrap() = clients;
    }
    fn api_client(&self) -> Client {
        self.clients.read().unwrap().api.clone()
    }
    pub fn transfer_client(&self) -> Client {
        self.clients.read().unwrap().media.clone()
    }
}

fn release_date(timestamp: u64) -> String {
    i64::try_from(timestamp)
        .ok()
        .filter(|t| *t > 0)
        .and_then(chrono::DateTime::from_timestamp_secs)
        .and_then(|dt| dt.checked_add_signed(chrono::Duration::hours(8)))
        .map(|dt| dt.date_naive().to_string())
        .unwrap_or_default()
}

pub fn content_from_response(data: &Value, kind: &str) -> Result<Content> {
    let mut title = string(data, "title");
    if title.trim().is_empty() {
        title = ["bvid", "aid", "season_id"]
            .iter()
            .map(|k| string(data, k))
            .find(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "未命名".into());
    }
    let cover = string(data, if kind == "video" { "pic" } else { "cover" });
    let cover = if cover.is_empty() {
        cover
    } else {
        secure_resource_url(&cover)?
    };
    let author = [
        string(&data["owner"], "name"),
        string(&data["up_info"], "uname"),
    ]
    .into_iter()
    .find(|v| !v.is_empty())
    .unwrap_or_default();
    let description = [
        string(data, "desc"),
        string(data, "evaluate"),
        string(data, "brief"),
    ]
    .into_iter()
    .find(|v| !v.is_empty())
    .unwrap_or_default();
    let interactive = kind == "video" && number(&data["rights"], "is_stein_gate") == 1;
    if kind == "video"
        && !interactive
        && let Some(sections) = data["ugc_season"]["sections"].as_array()
    {
        let season = &data["ugc_season"];
        let label = string(season, "title");
        let label = if label.is_empty() {
            title.clone()
        } else {
            label
        };
        let mut seen = std::collections::HashSet::new();
        let mut entries = Vec::new();
        for section in sections {
            for ep in section["episodes"].as_array().into_iter().flatten() {
                let pick = |key: &str| {
                    [ep, &ep["arc"], &ep["page"]]
                        .iter()
                        .map(|source| string(source, key))
                        .find(|id| !id.is_empty() && id != "0")
                        .unwrap_or_default()
                };
                let aid = pick("aid");
                let bvid = pick("bvid");
                if aid.is_empty() && bvid.is_empty() {
                    continue;
                }
                let pic = pick("pic");
                let pic = if pic.is_empty() {
                    cover.clone()
                } else {
                    secure_resource_url(&pic)?
                };
                let pages = ep["pages"]
                    .as_array()
                    .filter(|p| !p.is_empty())
                    .map(Vec::as_slice)
                    .unwrap_or_else(|| std::slice::from_ref(ep));
                for page in pages {
                    let mut cid = string(page, "cid");
                    if cid.is_empty() {
                        cid = pick("cid");
                    }
                    if cid.is_empty() || cid == "0" || !seen.insert(cid.clone()) {
                        continue;
                    }
                    let mut name = pick("title");
                    if pages.len() > 1 && !string(page, "part").is_empty() {
                        name.push_str(&format!(" {}", string(page, "part")));
                    }
                    entries.push(ContentPage {
                        cid,
                        aid: aid.clone(),
                        bvid: bvid.clone(),
                        episode_id: String::new(),
                        kind: kind.into(),
                        index: entries.len() as u32 + 1,
                        title: name,
                        content_title: label.clone(),
                        total_episodes: 0,
                        duration: page["duration"]
                            .as_u64()
                            .unwrap_or_else(|| pick("duration").parse().unwrap_or_default()),
                        cover: pic.clone(),
                        author: [
                            string(&ep["arc"]["author"], "name"),
                            string(&ep["arc"]["owner"], "name"),
                        ]
                        .into_iter()
                        .find(|v| !v.is_empty())
                        .unwrap_or_else(|| author.clone()),
                        published: release_date(pick("pubdate").parse().unwrap_or_default()),
                        description: pick("desc").chars().take(4096).collect(),
                    });
                }
            }
        }
        let count = entries.len() as u32;
        if count > 1
            && entries.iter().any(|p| {
                p.cid == string(data, "cid")
                    || (!p.bvid.is_empty() && p.bvid == string(data, "bvid"))
            })
        {
            for p in &mut entries {
                p.total_episodes = count;
            }
            return Ok(Content {
                preferred_cid: entries
                    .iter()
                    .find(|e| e.cid == string(data, "cid"))
                    .or_else(|| entries.iter().find(|e| e.bvid == string(data, "bvid")))
                    .map(|e| e.cid.clone())
                    .unwrap_or_default(),
                title: label,
                cover,
                description: string(season, "intro"),
                pages: entries,
            });
        }
    }
    let items = data[if kind == "video" { "pages" } else { "episodes" }]
        .as_array()
        .ok_or_else(|| Error::Protocol("内容响应缺少分集列表".into()))?;
    let mut pages = Vec::new();
    for (index, item) in items.iter().enumerate() {
        let cid = string(item, "cid");
        if cid.is_empty() || cid == "0" || (interactive && cid != string(data, "cid")) {
            continue;
        }
        let mut page_title = string(
            item,
            if kind == "video" {
                "part"
            } else {
                "long_title"
            },
        );
        if page_title.is_empty() {
            page_title = string(item, "title");
        }
        if page_title.is_empty() {
            page_title = title.clone();
        }
        pages.push(ContentPage {
            cid,
            aid: if kind == "video" {
                string(data, "aid")
            } else {
                string(item, "aid")
            },
            bvid: if kind == "video" {
                string(data, "bvid")
            } else {
                string(item, "bvid")
            },
            episode_id: if kind == "video" {
                String::new()
            } else {
                string(item, "id")
            },
            kind: if interactive { "interactive" } else { kind }.into(),
            index: if interactive { 1 } else { index as u32 + 1 },
            title: page_title,
            content_title: title.clone(),
            author: author.clone(),
            description: description.chars().take(4096).collect(),
            published: release_date(if kind == "video" {
                number(data, "pubdate")
            } else {
                number(item, "pub_time").max(number(item, "pubdate"))
            }),
            total_episodes: if interactive { 1 } else { items.len() as u32 },
            duration: number(item, "duration") / if kind == "video" { 1 } else { 1000 },
            cover: if item["cover"].is_string() && !string(item, "cover").is_empty() {
                secure_resource_url(&string(item, "cover"))?
            } else {
                cover.clone()
            },
        });
    }
    if title.is_empty() || pages.is_empty() {
        return Err(Error::Protocol("内容响应缺少标题或有效分集".into()));
    }
    Ok(Content {
        preferred_cid: String::new(),
        title,
        cover,
        description,
        pages,
    })
}

pub fn playback_from_response(data: &Value) -> Result<Playback> {
    if data["is_preview"].as_bool() == Some(true) || data["is_preview"].as_u64() == Some(1) {
        return Err(Error::Invalid(
            "当前账号只能观看预览，无法下载完整内容".into(),
        ));
    }
    fn protected(v: &Value) -> bool {
        [
            "is_drm",
            "isDrm",
            "drm",
            "drm_type",
            "drmType",
            "widevine_pssh",
            "widevinePssh",
            "pssh",
        ]
        .iter()
        .any(|key| match &v[*key] {
            Value::Bool(b) => *b,
            Value::Number(n) => n.as_u64() != Some(0),
            Value::String(s) => !matches!(s.as_str(), "" | "0" | "false" | "none"),
            _ => false,
        })
    }
    let drm = || Error::Invalid("此内容受 DRM 保护，无法下载受保护的媒体轨道".into());
    if protected(data) || protected(&data["dash"]) {
        return Err(drm());
    }
    fn streams(values: Option<&Vec<Value>>) -> Result<Vec<Stream>> {
        values
            .into_iter()
            .flatten()
            .filter_map(|v| {
                if protected(v) {
                    return None;
                }
                let primary = v["baseUrl"]
                    .as_str()
                    .or_else(|| v["base_url"].as_str())
                    .or_else(|| v["url"].as_str())?;
                let mut urls = vec![primary.to_owned()];
                if let Some(backup) = v["backupUrl"]
                    .as_array()
                    .or_else(|| v["backup_url"].as_array())
                {
                    urls.extend(backup.iter().filter_map(|u| u.as_str().map(str::to_owned)));
                }
                let urls = urls
                    .iter()
                    .map(|url| secure_resource_url(url))
                    .collect::<Result<Vec<_>>>();
                let codecs = string(v, "codecs").to_ascii_lowercase();
                let audio_codec = if codecs.contains("flac") || number(v, "id") == 30251 {
                    "flac"
                } else if codecs.contains("ec-3")
                    || codecs.contains("eac3")
                    || number(v, "id") == 30250
                {
                    "eac3"
                } else {
                    "aac"
                };
                Some(urls.map(|urls| Stream {
                    audio_codec: audio_codec.into(),
                    id: number(v, "id") as u32,
                    codec: number(v, "codecid") as u32,
                    urls,
                    size: number(v, "size"),
                }))
            })
            .collect()
    }
    let video = streams(data["dash"]["video"].as_array())?;
    let mut audio = streams(data["dash"]["audio"].as_array())?;
    audio.extend(streams(data["dash"]["dolby"]["audio"].as_array())?);
    if let Some(flac) = data["dash"]["flac"]["audio"].as_object() {
        audio.extend(streams(Some(&vec![Value::Object(flac.clone())]))?);
    }
    let durl = streams(data["durl"].as_array())?;
    for (items, missing) in [
        (&data["dash"]["video"], video.is_empty()),
        (&data["dash"]["audio"], audio.is_empty()),
        (&data["durl"], true),
    ] {
        if missing
            && items
                .as_array()
                .is_some_and(|list| list.iter().any(protected))
        {
            return Err(drm());
        }
    }
    let quality = number(data, "quality") as u32;
    let quality_name = |id: u32| -> String {
        if id == 122 {
            return "大视界 4K · SDR 增强".into();
        }
        if id == 100 {
            return "智能修复".into();
        }
        if let Some(formats) = data["support_formats"].as_array()
            && let Some(format) = formats.iter().find(|f| number(f, "quality") as u32 == id)
        {
            let label = string(format, "new_description");
            if !label.is_empty() {
                return label;
            }
        }
        match id {
            127 => "8K",
            126 => "杜比视界",
            125 => "HDR",
            120 => "4K",
            116 => "1080P 60帧",
            112 => "1080P 高码率",
            80 => "1080P",
            74 => "720P 60帧",
            64 => "720P",
            32 => "480P",
            16 => "360P",
            _ => "其他画质",
        }
        .into()
    };
    let mut qualities: Vec<Quality> = video
        .iter()
        .map(|s| Quality {
            id: s.id,
            label: quality_name(s.id),
            codec: s.codec,
            codec_label: match s.codec {
                7 => "AVC",
                12 => "HEVC",
                13 => "AV1",
                _ => "视频",
            }
            .into(),
        })
        .collect();
    if video.is_empty() && !durl.is_empty() {
        qualities.push(Quality {
            id: quality,
            label: quality_name(quality),
            codec: 0,
            codec_label: "DURL".into(),
        });
    }
    sort_qualities(&mut qualities);
    qualities.dedup_by_key(|q| (q.id, q.codec));
    if video.is_empty() && audio.is_empty() && durl.is_empty() {
        return Err(Error::Protocol("未找到可下载的媒体流".into()));
    }
    Ok(Playback {
        video,
        audio,
        durl,
        quality,
        qualities,
        advertised: data["accept_quality"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_u64)
            .chain(
                data["support_formats"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|f| number(f, "quality")),
            )
            .filter_map(|id| u32::try_from(id).ok())
            .collect(),
    })
}

fn sort_qualities(items: &mut [Quality]) {
    items.sort_by_key(|q| (q.id == 100, std::cmp::Reverse(q.id), q.codec));
}

impl Playback {
    pub fn fallback(&self, requested: u32) -> Option<&Quality> {
        self.qualities.iter().find(|q| {
            if requested == 100 {
                return q.id == 100;
            }
            q.id != 100 && (requested > 122 || !matches!(q.id, 125 | 126))
        })
    }
}

pub(crate) async fn bounded_bytes(mut response: Response, limit: usize) -> Result<Vec<u8>> {
    let oversized = || Error::Protocol("资源响应过大".into());
    if response
        .content_length()
        .is_some_and(|size| size > limit as u64)
    {
        return Err(oversized());
    }
    let mut data = Vec::new();
    while let Some(chunk) = tokio::time::timeout(Duration::from_secs(20), response.chunk())
        .await
        .map_err(|_| Error::Protocol("资源读取超时".into()))??
    {
        if chunk.len() > limit - data.len() {
            return Err(oversized());
        }
        data.extend_from_slice(&chunk);
    }
    Ok(data)
}
