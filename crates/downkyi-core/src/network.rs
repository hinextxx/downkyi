//! Bilibili clients share a route, but never share account cookies with media hosts.
use crate::{Error, Result};
use reqwest::{Client, ClientBuilder, Proxy, redirect::Policy};
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};
use url::Url;

const USER_AGENT: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Route {
    #[default]
    System,
    Direct,
    Custom(String),
}

impl Route {
    pub fn parse(mode: &str, address: &str) -> Result<Self> {
        let invalid = || Error::Invalid("代理地址无效，请检查协议、主机和端口".into());
        match mode {
            "system" => return Ok(Self::System),
            "direct" => return Ok(Self::Direct),
            "custom" => {}
            _ => return Err(invalid()),
        }
        let raw = address.trim();
        let (scheme, rest) = raw.split_once("://").ok_or_else(invalid)?;
        let scheme = scheme.to_ascii_lowercase();
        let authority = rest.strip_suffix('/').unwrap_or(rest);
        let (_, port) = authority.rsplit_once(':').ok_or_else(invalid)?;
        if !matches!(scheme.as_str(), "http" | "https" | "socks5" | "socks5h")
            || authority.is_empty()
            || authority.contains(['/', '@', '?', '#', '\\'])
            || raw.chars().any(|c| c.is_whitespace() || c.is_control())
            || !port.bytes().all(|c| c.is_ascii_digit())
            || port.parse::<u16>().unwrap_or(0) == 0
        {
            return Err(invalid());
        }
        let url = Url::parse(raw).map_err(|_| invalid())?;
        if url.host().is_none() || !url.username().is_empty() || url.password().is_some() {
            return Err(invalid());
        }
        Proxy::all(url).map_err(|_| invalid())?;
        Ok(Self::Custom(raw.into()))
    }

    pub fn fields(&self) -> (&str, &str) {
        match self {
            Self::System => ("system", ""),
            Self::Direct => ("direct", ""),
            Self::Custom(address) => ("custom", address),
        }
    }

    fn builder(&self) -> Result<ClientBuilder> {
        let client = Client::builder()
            .redirect(Policy::none())
            .connect_timeout(Duration::from_secs(15));
        Ok(match self {
            Self::System => client,
            Self::Direct => client.no_proxy(),
            Self::Custom(address) => client.proxy(Proxy::all(address.as_str())?),
        })
    }
    pub(crate) fn api(&self) -> Result<ClientBuilder> {
        Ok(self
            .builder()?
            .user_agent(USER_AGENT)
            .timeout(Duration::from_secs(40)))
    }

    /// Test only the draft route. No session cookies, redirects or arbitrary target URLs.
    pub async fn probe(&self) -> Result<u32> {
        let client = self.api()?.timeout(Duration::from_secs(10)).build()?;
        let start = Instant::now();
        let response = client
            .get("https://api.bilibili.com/x/web-interface/nav")
            .header("Referer", "https://www.bilibili.com/")
            .send()
            .await?
            .error_for_status()?;
        let data = crate::bilibili::bounded_bytes(response, 1024 * 1024).await?;
        let value: serde_json::Value = serde_json::from_slice(&data)?;
        if !matches!(value["code"].as_i64(), Some(0 | -101)) {
            return Err(Error::Protocol("未收到有效的 Bilibili 响应".into()));
        }
        Ok(start.elapsed().as_millis().max(1) as u32)
    }
}

pub(crate) struct Clients {
    pub route: Route,
    pub api: Client,
    pub media: Client,
}

impl Clients {
    pub fn new(route: &Route) -> Result<Self> {
        Ok(Self {
            api: route.api()?.build()?,
            media: route
                .builder()?
                .user_agent("Mozilla/5.0 DownKyiNative/0.1")
                .build()?,
            route: route.clone(),
        })
    }
}
