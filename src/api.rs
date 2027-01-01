use crate::models::*;
use crate::util::{human_size, normalize_input};
use md5::{Digest, Md5};
use reqwest::blocking::{Client, Response};
use reqwest::header::{
    HeaderMap, HeaderValue, ACCEPT, ACCEPT_ENCODING, ACCEPT_LANGUAGE, COOKIE, REFERER, USER_AGENT,
};
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use url::Url;

pub const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
pub const DEFAULT_REFERER: &str = "https://www.bilibili.com/";

const API_VIEW: &str = "https://api.bilibili.com/x/web-interface/view";
const API_NAV: &str = "https://api.bilibili.com/x/web-interface/nav";
const API_WBI_PLAYURL: &str = "https://api.bilibili.com/x/player/wbi/playurl";
const API_PGC_SEASON: &str = "https://api.bilibili.com/pgc/view/web/season";
const API_PGC_PLAYURL: &str = "https://api.bilibili.com/pgc/player/web/v2/playurl";
const API_QR_GENERATE: &str = "https://passport.bilibili.com/x/passport-login/web/qrcode/generate";
const API_QR_POLL: &str = "https://passport.bilibili.com/x/passport-login/web/qrcode/poll";

const WBI_MIXIN_TABLE: [usize; 64] = [
    46, 47, 18, 2, 53, 8, 23, 32, 15, 50, 10, 31, 58, 3, 45, 35, 27, 43, 5, 49, 33, 9, 42, 19,
    29, 28, 14, 39, 12, 38, 41, 13, 37, 48, 7, 16, 24, 55, 40, 61, 26, 17, 0, 1, 60, 51, 30, 4,
    22, 25, 54, 21, 56, 59, 6, 63, 57, 62, 11, 36, 20, 34, 44, 52,
];

pub fn make_http_client() -> Result<Client, String> {
    Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(40))
        .user_agent(UA)
        .build()
        .map_err(|e| format!("初始化网络客户端失败：{e}"))
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn network_error(context: &str, err: &reqwest::Error) -> String {
    if err.is_timeout() {
        format!("{context}超时，请检查网络后重试。")
    } else if err.is_connect() {
        format!("{context}失败，请检查网络连接。")
    } else {
        format!("{context}失败：{err}")
    }
}

pub fn cookie_string(cookies: &[Cookie]) -> Option<String> {
    let mut map: BTreeMap<&str, &str> = BTreeMap::new();
    for c in cookies {
        if c.name.is_empty()
            || c.value.is_empty()
            || c.name.contains(['\r', '\n', ';'])
            || c.value.contains(['\r', '\n'])
        {
            continue;
        }
        map.insert(c.name.as_str(), c.value.as_str());
    }
    if map.is_empty() {
        None
    } else {
        Some(
            map.iter()
                .map(|(k, v)| format!("{k}={v}"))
                .collect::<Vec<_>>()
                .join("; "),
        )
    }
}

fn has_sessdata(cookies: &[Cookie]) -> bool {
    cookies
        .iter()
        .any(|c| c.name == "SESSDATA" && !c.value.is_empty())
}

fn base_headers(referer: &str) -> HeaderMap {
    let mut h = HeaderMap::new();
    h.insert(USER_AGENT, HeaderValue::from_static(UA));
    h.insert(
        REFERER,
        HeaderValue::from_str(referer).unwrap_or_else(|_| HeaderValue::from_static(DEFAULT_REFERER)),
    );
    h.insert(
        ACCEPT,
        HeaderValue::from_static("application/json, text/plain, */*"),
    );
    h.insert(
        ACCEPT_LANGUAGE,
        HeaderValue::from_static("zh-CN,zh;q=0.9,en;q=0.6"),
    );
    h.insert(ACCEPT_ENCODING, HeaderValue::from_static("identity"));
    h
}

fn headers_with_cookies(referer: &str, cookies: &[Cookie]) -> Result<HeaderMap, String> {
    let mut headers = base_headers(referer);
    if let Some(cookie) = cookie_string(cookies) {
        let value = HeaderValue::from_str(&cookie)
            .map_err(|_| "登录信息格式异常，请重新登录。".to_string())?;
        headers.insert(COOKIE, value);
    }
    Ok(headers)
}

pub fn merge_cookie(cookies: &mut Vec<Cookie>, new_cookie: Cookie) {
    if let Some(existing) = cookies.iter_mut().find(|c| {
        c.name == new_cookie.name
            && c.domain.eq_ignore_ascii_case(&new_cookie.domain)
            && c.path == new_cookie.path
    }) {
        *existing = new_cookie;
    } else {
        cookies.push(new_cookie);
    }
}

pub fn parse_set_cookie_header(header: &str, default_domain: &str) -> Option<Cookie> {
    let mut segments = header.split(';');
    let first = segments.next()?.trim();
    let (name, value) = first.split_once('=')?;
    let name = name.trim();
    if name.is_empty() {
        return None;
    }
    let mut domain = default_domain.to_string();
    let mut path = "/".to_string();
    let mut secure = false;
    for attr in segments {
        let attr = attr.trim();
        if attr.is_empty() {
            continue;
        }
        let lower = attr.to_ascii_lowercase();
        if let Some(rest) = lower.strip_prefix("domain=") {
            let original_domain = &attr[attr.len() - rest.len()..];
            if !original_domain.is_empty() {
                domain = original_domain.to_string();
            }
        } else if lower.starts_with("path=") {
            let p = attr[5..].trim();
            if !p.is_empty() {
                path = p.to_string();
            }
        } else if lower == "secure" {
            secure = true;
        }
    }
    Some(Cookie {
        name: name.to_string(),
        value: value.trim().to_string(),
        domain,
        path,
        secure,
    })
}

fn capture_set_cookies(response: &Response, default_domain: &str, jar: &mut Vec<Cookie>) {
    for value in response.headers().get_all("set-cookie").iter() {
        if let Ok(text) = value.to_str() {
            if let Some(cookie) = parse_set_cookie_header(text, default_domain) {
                if cookie.domain.trim_start_matches('.').to_ascii_lowercase().ends_with("bilibili.com") {
                    merge_cookie(jar, cookie);
                }
            }
        }
    }
}

#[derive(Deserialize)]
struct NavEnvelope {
    code: i64,
    #[serde(default)]
    message: String,
    #[serde(default)]
    data: Option<Value>,
}

fn fetch_user_with_client(client: &Client, cookies: &[Cookie]) -> Result<Option<UserInfo>, String> {
    let headers = headers_with_cookies(DEFAULT_REFERER, cookies)?;
    let response = client
        .get(API_NAV)
        .headers(headers)
        .send()
        .map_err(|e| network_error("读取账号信息", &e))?;
    let status = response.status();
    let text = response
        .text()
        .map_err(|e| network_error("读取账号信息", &e))?;
    if !status.is_success() {
        return Err(format!("读取账号信息失败（HTTP {}）。", status.as_u16()));
    }
    let env: NavEnvelope =
        serde_json::from_str(&text).map_err(|_| "B 站返回了无法解析的账号信息。".to_string())?;
    if env.code != 0 && env.code != -101 {
        return Err(api_error("读取账号信息失败", env.code, &env.message));
    }
    let Some(data) = env.data else {
        return Ok(None);
    };
    if !data.get("isLogin").and_then(Value::as_bool).unwrap_or(false) {
        return Ok(None);
    }
    let uname = data
        .get("uname")
        .and_then(Value::as_str)
        .unwrap_or("B 站用户")
        .to_string();
    let mid = data.get("mid").and_then(Value::as_u64).unwrap_or(0);
    let level = data
        .pointer("/level_info/current_level")
        .and_then(Value::as_u64)
        .unwrap_or(0) as u32;
    let vip_status = data.get("vipStatus").and_then(Value::as_i64).unwrap_or(0);
    let vip = vip_status == 1;
    let vip_label = data
        .pointer("/vip_label/text")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| if vip { "大会员".to_string() } else { "普通用户".to_string() });
    Ok(Some(UserInfo {
        uname,
        mid,
        level,
        vip,
        vip_label,
    }))
}

fn api_error(prefix: &str, code: i64, message: &str) -> String {
    let detail = match code {
        -101 => "未登录或登录已失效，请重新扫码登录。".to_string(),
        -10403 => "该视频需要大会员权限，请登录有相应权限的账号。".to_string(),
        -404 => "视频不存在或已被删除。".to_string(),
        -403 | -10401 => "无权访问该视频（可能受地区或版权限制）。".to_string(),
        62002 => "稿件不可见（可能已下架或仅自己可见）。".to_string(),
        62004 => "稿件正在审核中。".to_string(),
        -509 | -412 => "请求过于频繁，请稍后重试。".to_string(),
        _ => {
            if message.trim().is_empty() {
                format!("B 站接口返回错误（代码 {code}）。")
            } else {
                format!("{}（代码 {code}）", message.trim())
            }
        }
    };
    if prefix.is_empty() {
        detail
    } else {
        format!("{prefix}：{detail}")
    }
}

#[derive(Deserialize)]
struct ViewEnvelope {
    code: i64,
    #[serde(default)]
    message: String,
    #[serde(default)]
    data: Option<ViewData>,
}

#[derive(Deserialize)]
struct ViewData {
    #[serde(default)]
    bvid: String,
    #[serde(default)]
    aid: u64,
    #[serde(default)]
    title: String,
    #[serde(default)]
    pic: Option<String>,
    #[serde(default)]
    duration: f64,
    #[serde(default)]
    owner: Option<ViewOwner>,
    #[serde(default)]
    pages: Vec<ViewPage>,
    #[serde(default)]
    cid: Option<u64>,
    #[serde(default)]
    redirect_url: Option<String>,
}

#[derive(Deserialize)]
struct ViewOwner {
    #[serde(default)]
    name: String,
}

#[derive(Deserialize)]
struct ViewPage {
    #[serde(default)]
    page: usize,
    #[serde(default)]
    cid: u64,
    #[serde(default)]
    part: String,
    #[serde(default)]
    duration: f64,
}

#[derive(Deserialize)]
struct PgcEnvelope {
    code: i64,
    #[serde(default)]
    message: String,
    #[serde(default)]
    result: Option<PgcSeason>,
}

#[derive(Deserialize)]
struct PgcSeason {
    #[serde(default)]
    title: String,
    #[serde(default)]
    cover: Option<String>,
    #[serde(default)]
    episodes: Vec<PgcEpisode>,
    #[serde(default)]
    section: Option<Vec<PgcSection>>,
    #[serde(default)]
    up_info: Option<PgcUpInfo>,
}

#[derive(Deserialize)]
struct PgcSection {
    #[serde(default)]
    episodes: Vec<PgcEpisode>,
}

#[derive(Deserialize)]
struct PgcUpInfo {
    #[serde(default)]
    uname: String,
}

#[derive(Deserialize, Clone)]
struct PgcEpisode {
    #[serde(default)]
    id: Option<u64>,
    #[serde(default)]
    ep_id: Option<u64>,
    #[serde(default)]
    cid: u64,
    #[serde(default)]
    bvid: Option<String>,
    #[serde(default)]
    aid: Option<u64>,
    #[serde(default)]
    title: String,
    #[serde(default)]
    long_title: String,
    #[serde(default)]
    duration: Option<f64>,
    #[serde(default)]
    cover: Option<String>,
}

impl PgcEpisode {
    fn episode_id(&self) -> Option<u64> {
        self.id.or(self.ep_id)
    }
}

#[derive(Deserialize, Debug, Clone, Default)]
struct VideoInfoRaw {
    #[serde(default)]
    quality: i64,
    #[serde(default)]
    timelength: f64,
    #[serde(default)]
    accept_quality: Option<Vec<i64>>,
    #[serde(default)]
    accept_description: Option<Vec<String>>,
    #[serde(default)]
    dash: Option<DashRaw>,
    #[serde(default, rename = "isPreview")]
    is_preview: Option<bool>,
}

#[derive(Deserialize, Debug, Clone, Default)]
struct DashRaw {
    #[serde(default)]
    video: Option<Vec<DashStreamRaw>>,
    #[serde(default)]
    audio: Option<Vec<DashStreamRaw>>,
}

#[derive(Deserialize, Debug, Clone, Default)]
struct DashStreamRaw {
    #[serde(default)]
    id: i64,
    #[serde(default, rename = "baseUrl")]
    base_url_camel: Option<String>,
    #[serde(default)]
    base_url: Option<String>,
    #[serde(default, rename = "backupUrl")]
    backup_url_camel: Option<Vec<String>>,
    #[serde(default)]
    backup_url: Option<Vec<String>>,
    #[serde(default)]
    bandwidth: u64,
    #[serde(default)]
    codecs: String,
    #[serde(default)]
    codecid: u32,
    #[serde(default)]
    width: u32,
    #[serde(default)]
    height: u32,
    #[serde(default)]
    size: Option<u64>,
}

#[derive(Deserialize)]
struct PlayEnvelope {
    code: i64,
    #[serde(default)]
    message: String,
    #[serde(default)]
    data: Option<VideoInfoRaw>,
}

#[derive(Deserialize)]
struct PgcPlayEnvelope {
    code: i64,
    #[serde(default)]
    message: String,
    #[serde(default)]
    result: Option<PgcPlayResult>,
}

#[derive(Deserialize)]
struct PgcPlayResult {
    #[serde(default)]
    video_info: Option<VideoInfoRaw>,
}

fn clean_text(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn normalize_image_url(url: Option<&str>) -> Option<String> {
    let url = url?.trim();
    if url.is_empty() {
        return None;
    }
    if let Some(rest) = url.strip_prefix("//") {
        Some(format!("https://{rest}"))
    } else if let Some(rest) = url.strip_prefix("http://") {
        Some(format!("https://{rest}"))
    } else {
        Some(url.to_string())
    }
}

fn parse_episode_id_from_url(url: &str) -> Option<u64> {
    let parsed = Url::parse(url).ok()?;
    let segment = parsed.path().strip_prefix("/bangumi/play/")?;
    let id = segment.strip_prefix("ep")?;
    id.trim_matches('/').parse::<u64>().ok()
}

fn parse_bvid_segment(segment: &str) -> Option<String> {
    let seg = segment.trim_matches('/');
    if seg.len() < 12 || !seg[..2].eq_ignore_ascii_case("bv") {
        return None;
    }
    let candidate = &seg[..12];
    if !candidate[2..].chars().all(|c| c.is_ascii_alphanumeric()) {
        return None;
    }
    Some(format!("BV{}", &candidate[2..]))
}

fn join_title(title: &str, long_title: &str) -> String {
    let a = clean_text(title);
    let b = clean_text(long_title);
    if a.is_empty() {
        b
    } else if b.is_empty() || a == b || a.contains(&b) {
        a
    } else if b.contains(&a) {
        b
    } else {
        format!("{a} {b}")
    }
}

fn episode_list(season: &PgcSeason) -> Vec<&PgcEpisode> {
    let mut episodes: Vec<&PgcEpisode> = season.episodes.iter().collect();
    if let Some(sections) = &season.section {
        for section in sections {
            episodes.extend(section.episodes.iter());
        }
    }
    episodes
}

pub struct ApiClient {
    client: Client,
    cookies: Vec<Cookie>,
}

impl ApiClient {
    pub fn new(cookies: &[Cookie]) -> Result<Self, String> {
        Ok(Self {
            client: make_http_client()?,
            cookies: cookies.to_vec(),
        })
    }

    fn get_json(
        &self,
        url: &str,
        params: &[(String, String)],
        referer: &str,
    ) -> Result<Value, String> {
        let headers = headers_with_cookies(referer, &self.cookies)?;
        let mut req = self.client.get(url).headers(headers);
        if !params.is_empty() {
            req = req.query(params);
        }
        let response = req
            .send()
            .map_err(|e| network_error("请求 B 站接口", &e))?;
        let status = response.status();
        let text = response
            .text()
            .map_err(|e| network_error("读取 B 站响应", &e))?;
        if !status.is_success() {
            return Err(format!("B 站接口返回 HTTP {}。", status.as_u16()));
        }
        serde_json::from_str::<Value>(&text)
            .map_err(|_| "B 站返回了无法解析的数据，请稍后重试。".to_string())
    }

    pub fn fetch_user(&self) -> Result<Option<UserInfo>, String> {
        fetch_user_with_client(&self.client, &self.cookies)
    }

    fn wbi_key(&self) -> Result<String, String> {
        let value = self.get_json(API_NAV, &[], DEFAULT_REFERER)?;
        let img_url = value
            .pointer("/data/wbi_img/img_url")
            .and_then(Value::as_str)
            .ok_or_else(|| "无法获取 B 站 WBI 签名密钥，请稍后重试。".to_string())?;
        let sub_url = value
            .pointer("/data/wbi_img/sub_url")
            .and_then(Value::as_str)
            .ok_or_else(|| "无法获取 B 站 WBI 签名密钥，请稍后重试。".to_string())?;
        let img_key = img_url
            .rsplit('/')
            .next()
            .unwrap_or("")
            .split('.')
            .next()
            .unwrap_or("");
        let sub_key = sub_url
            .rsplit('/')
            .next()
            .unwrap_or("")
            .split('.')
            .next()
            .unwrap_or("");
        let lookup = format!("{img_key}{sub_key}");
        let mut key = String::new();
        for idx in WBI_MIXIN_TABLE {
            key.push(lookup.chars().nth(idx).unwrap_or('0'));
        }
        Ok(key.chars().take(32).collect())
    }

    fn signed_query(&self, params: &[(String, String)]) -> Result<String, String> {
        let key = self.wbi_key()?;
        let mut map: BTreeMap<String, String> = BTreeMap::new();
        for (k, v) in params {
            let filtered: String = v.chars().filter(|c| !"!'()*".contains(*c)).collect();
            map.insert(k.clone(), filtered);
        }
        map.insert("wts".to_string(), now_secs().to_string());
        let mut serializer = url::form_urlencoded::Serializer::new(String::new());
        for (k, v) in &map {
            serializer.append_pair(k, v);
        }
        let query = serializer.finish();
        let mut hasher = Md5::new();
        hasher.update(query.as_bytes());
        hasher.update(key.as_bytes());
        let rid = format!("{:x}", hasher.finalize());
        Ok(format!("{query}&w_rid={rid}"))
    }

    fn ugc_playinfo(&self, bvid: &str, cid: u64) -> Result<VideoInfoRaw, String> {
        let mut params: Vec<(String, String)> = vec![
            ("bvid".into(), bvid.to_string()),
            ("cid".into(), cid.to_string()),
            ("fnval".into(), "4048".into()),
            ("fnver".into(), "0".into()),
            ("fourk".into(), "1".into()),
            ("qn".into(), "127".into()),
        ];
        if !has_sessdata(&self.cookies) {
            params.push(("try_look".into(), "1".into()));
        }
        let query = self.signed_query(&params)?;
        let url = format!("{API_WBI_PLAYURL}?{query}");
        let value = self.get_json(&url, &[], DEFAULT_REFERER)?;
        let env: PlayEnvelope = serde_json::from_value(value)
            .map_err(|_| "B 站播放接口返回了无法解析的数据。".to_string())?;
        if env.code != 0 {
            return Err(api_error("获取播放信息失败", env.code, &env.message));
        }
        env.data
            .ok_or_else(|| "播放接口没有返回视频流信息。".to_string())
    }

    fn pgc_playinfo(&self, ep_id: u64) -> Result<VideoInfoRaw, String> {
        let url = format!("{API_PGC_PLAYURL}?fnval=12240&ep_id={ep_id}");
        let referer = format!("https://www.bilibili.com/bangumi/play/ep{ep_id}");
        let value = self.get_json(&url, &[], &referer)?;
        let env: PgcPlayEnvelope = serde_json::from_value(value)
            .map_err(|_| "番剧播放接口返回了无法解析的数据。".to_string())?;
        if env.code != 0 {
            return Err(api_error("获取番剧播放信息失败", env.code, &env.message));
        }
        env.result
            .and_then(|r| r.video_info)
            .ok_or_else(|| "番剧播放接口没有返回视频流信息。".to_string())
    }

    pub fn resolve(&self, raw_input: &str) -> Result<ParsedMedia, String> {
        let normalized = normalize_input(raw_input)?;
        let mut url = Url::parse(&normalized).map_err(|_| "链接格式不正确。".to_string())?;
        let host = url.host_str().unwrap_or("").to_ascii_lowercase();
        if host == "b23.tv" || host.ends_with(".b23.tv") {
            let headers = base_headers(DEFAULT_REFERER);
            let response = self
                .client
                .get(url.clone())
                .headers(headers)
                .send()
                .map_err(|e| network_error("解析短链", &e))?;
            let status = response.status();
            if !status.is_success() && !status.is_redirection() {
                return Err(format!("解析 b23.tv 短链失败（HTTP {}）。", status.as_u16()));
            }
            url = response.url().clone();
        }
        let host = url.host_str().unwrap_or("").to_ascii_lowercase();
        if !(host == "bilibili.com" || host.ends_with(".bilibili.com")) {
            return Err("短链没有跳转到 B 站视频页面。".to_string());
        }
        let path = url.path().to_string();
        if let Some(rest) = path.strip_prefix("/video/") {
            if let Some(bvid) = parse_bvid_segment(rest) {
                return self.resolve_video(Some(&bvid), None, &normalized);
            }
            if rest.len() > 2 && rest[..2].eq_ignore_ascii_case("av") {
                let digits: String = rest[2..].chars().take_while(|c| c.is_ascii_digit()).collect();
                if let Ok(aid) = digits.parse::<u64>() {
                    return self.resolve_video(None, Some(aid), &normalized);
                }
            }
            return Err("无法从链接中识别 BV 号或 av 号。".to_string());
        }
        if let Some(rest) = path.strip_prefix("/bangumi/play/") {
            let rest = rest.trim_matches('/');
            if let Some(digits) = rest.strip_prefix("ep") {
                let digits: String = digits.chars().take_while(|c| c.is_ascii_digit()).collect();
                if let Ok(ep_id) = digits.parse::<u64>() {
                    return self.resolve_pgc_ep(ep_id, &normalized);
                }
            }
            if let Some(digits) = rest.strip_prefix("ss") {
                let digits: String = digits.chars().take_while(|c| c.is_ascii_digit()).collect();
                if let Ok(season_id) = digits.parse::<u64>() {
                    return self.resolve_pgc_season(season_id, &normalized);
                }
            }
            return Err("无法从链接中识别番剧 ep 或 ss 编号。".to_string());
        }
        Err("不支持的 B 站链接类型，请使用视频（/video/BV…）、番剧（/bangumi/play/ep… 或 ss…）或 b23.tv 短链。".to_string())
    }

    fn resolve_video(
        &self,
        bvid: Option<&str>,
        aid: Option<u64>,
        original_url: &str,
    ) -> Result<ParsedMedia, String> {
        let params: Vec<(String, String)> = if let Some(bvid) = bvid {
            vec![("bvid".into(), bvid.to_string())]
        } else if let Some(aid) = aid {
            vec![("aid".into(), aid.to_string())]
        } else {
            return Err("缺少视频编号。".to_string());
        };
        let value = self.get_json(API_VIEW, &params, DEFAULT_REFERER)?;
        let env: ViewEnvelope = serde_json::from_value(value)
            .map_err(|_| "视频信息接口返回了无法解析的数据。".to_string())?;
        if env.code != 0 {
            return Err(api_error("获取视频信息失败", env.code, &env.message));
        }
        let data = env
            .data
            .ok_or_else(|| "没有获取到视频信息，请检查链接是否有效。".to_string())?;
        let title = clean_text(&data.title);
        let title = if title.is_empty() {
            data.bvid.clone()
        } else {
            title
        };
        let uploader = data
            .owner
            .as_ref()
            .map(|o| clean_text(&o.name))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "未知 UP 主".to_string());
        let cover_url = normalize_image_url(data.pic.as_deref());

        if let Some(redirect_url) = data.redirect_url.as_deref() {
            if let Some(ep_id) = parse_episode_id_from_url(redirect_url) {
                let cid = data
                    .cid
                    .or_else(|| data.pages.first().map(|p| p.cid))
                    .unwrap_or(0);
                let page = PageItem {
                    index: 1,
                    title: title.clone(),
                    cid,
                    bvid: Some(data.bvid.clone()),
                    aid: if data.aid > 0 { Some(data.aid) } else { None },
                    ep_id: Some(ep_id),
                    duration_secs: data.duration,
                };
                return Ok(ParsedMedia {
                    source_url: original_url.to_string(),
                    title,
                    uploader,
                    cover_url,
                    duration_secs: data.duration,
                    pages: vec![page],
                });
            }
        }

        let mut pages = Vec::new();
        if !data.pages.is_empty() {
            for (i, p) in data.pages.iter().enumerate() {
                let idx = if p.page > 0 { p.page } else { i + 1 };
                let part = clean_text(&p.part);
                pages.push(PageItem {
                    index: idx,
                    title: if part.is_empty() { format!("P{idx}") } else { part },
                    cid: p.cid,
                    bvid: Some(data.bvid.clone()),
                    aid: if data.aid > 0 { Some(data.aid) } else { None },
                    ep_id: None,
                    duration_secs: p.duration,
                });
            }
        } else if let Some(cid) = data.cid {
            pages.push(PageItem {
                index: 1,
                title: title.clone(),
                cid,
                bvid: Some(data.bvid.clone()),
                aid: if data.aid > 0 { Some(data.aid) } else { None },
                ep_id: None,
                duration_secs: data.duration,
            });
        }
        if pages.is_empty() {
            return Err("该视频没有可用的分 P。".to_string());
        }
        Ok(ParsedMedia {
            source_url: original_url.to_string(),
            title,
            uploader,
            cover_url,
            duration_secs: data.duration,
            pages,
        })
    }

    fn season_title_and_uploader(season: &PgcSeason) -> (String, String, Option<String>) {
        let title = clean_text(&season.title);
        let uploader = season
            .up_info
            .as_ref()
            .map(|u| clean_text(&u.uname))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "哔哩哔哩番剧".to_string());
        let cover = normalize_image_url(season.cover.as_deref());
        (title, uploader, cover)
    }

    fn resolve_pgc_ep(&self, ep_id: u64, original_url: &str) -> Result<ParsedMedia, String> {
        let params = vec![("ep_id".to_string(), ep_id.to_string())];
        let value = self.get_json(API_PGC_SEASON, &params, DEFAULT_REFERER)?;
        let env: PgcEnvelope = serde_json::from_value(value)
            .map_err(|_| "番剧信息接口返回了无法解析的数据。".to_string())?;
        if env.code != 0 {
            return Err(api_error("获取番剧信息失败", env.code, &env.message));
        }
        let season = env
            .result
            .ok_or_else(|| "没有获取到番剧信息，可能受地区限制。".to_string())?;
        let episodes = episode_list(&season);
        let ep = episodes
            .iter()
            .find(|e| e.episode_id() == Some(ep_id))
            .ok_or_else(|| "没有找到对应的番剧剧集。".to_string())?;
        let (season_title, uploader, season_cover) = Self::season_title_and_uploader(&season);
        let ep_title = join_title(&ep.title, &ep.long_title);
        let title = if season_title.is_empty() {
            ep_title.clone()
        } else if ep_title.is_empty() {
            season_title.clone()
        } else {
            format!("{season_title} {ep_title}")
        };
        let duration = ep.duration.unwrap_or(0.0) / 1000.0;
        let page = PageItem {
            index: 1,
            title: if ep_title.is_empty() { title.clone() } else { ep_title },
            cid: ep.cid,
            bvid: ep.bvid.clone(),
            aid: ep.aid,
            ep_id: Some(ep_id),
            duration_secs: duration,
        };
        Ok(ParsedMedia {
            source_url: original_url.to_string(),
            title,
            uploader,
            cover_url: normalize_image_url(ep.cover.as_deref()).or(season_cover),
            duration_secs: duration,
            pages: vec![page],
        })
    }

    fn resolve_pgc_season(&self, season_id: u64, original_url: &str) -> Result<ParsedMedia, String> {
        let params = vec![("season_id".to_string(), season_id.to_string())];
        let value = self.get_json(API_PGC_SEASON, &params, DEFAULT_REFERER)?;
        let env: PgcEnvelope = serde_json::from_value(value)
            .map_err(|_| "番剧信息接口返回了无法解析的数据。".to_string())?;
        if env.code != 0 {
            return Err(api_error("获取番剧信息失败", env.code, &env.message));
        }
        let season = env
            .result
            .ok_or_else(|| "没有获取到番剧信息，可能受地区限制。".to_string())?;
        let (title, uploader, cover_url) = Self::season_title_and_uploader(&season);
        let mut pages = Vec::new();
        let mut total_duration = 0.0f64;
        for ep in episode_list(&season) {
            let Some(ep_id) = ep.episode_id() else { continue };
            if ep.cid == 0 {
                continue;
            }
            let duration = ep.duration.unwrap_or(0.0) / 1000.0;
            total_duration += duration;
            pages.push(PageItem {
                index: pages.len() + 1,
                title: join_title(&ep.title, &ep.long_title),
                cid: ep.cid,
                bvid: ep.bvid.clone(),
                aid: ep.aid,
                ep_id: Some(ep_id),
                duration_secs: duration,
            });
        }
        if pages.is_empty() {
            return Err("该番剧没有可下载的剧集。".to_string());
        }
        Ok(ParsedMedia {
            source_url: original_url.to_string(),
            title: if title.is_empty() { "番剧".to_string() } else { title },
            uploader,
            cover_url,
            duration_secs: total_duration,
            pages,
        })
    }

    pub fn fetch_qualities(&self, page: &PageItem) -> Result<PlayFormats, String> {
        let raw = if let Some(ep_id) = page.ep_id {
            self.pgc_playinfo(ep_id)?
        } else {
            let bvid = page
                .bvid
                .as_deref()
                .ok_or_else(|| "缺少 BV 号，无法获取画质。".to_string())?;
            self.ugc_playinfo(bvid, page.cid)?
        };
        raw_to_play_formats(raw)
    }
}

fn convert_stream(raw: DashStreamRaw) -> Option<StreamInfo> {
    let mut urls: Vec<String> = Vec::new();
    if let Some(u) = raw.base_url_camel.or(raw.base_url) {
        let u = u.trim();
        if !u.is_empty() {
            urls.push(u.to_string());
        }
    }
    if let Some(backup) = raw.backup_url_camel.or(raw.backup_url) {
        for u in backup {
            let u = u.trim();
            if !u.is_empty() && !urls.iter().any(|existing| existing == u) {
                urls.push(u.to_string());
            }
        }
    }
    if urls.is_empty() {
        return None;
    }
    Some(StreamInfo {
        id: raw.id,
        urls,
        bandwidth: raw.bandwidth,
        codecs: raw.codecs,
        codecid: raw.codecid,
        width: raw.width,
        height: raw.height,
        size: raw.size,
    })
}

fn format_bitrate(bps: u64) -> String {
    if bps >= 1_000_000 {
        format!("{:.2} Mbps", bps as f64 / 1_000_000.0)
    } else if bps >= 1_000 {
        format!("{} kbps", bps / 1000)
    } else {
        format!("{bps} bps")
    }
}

fn resolution_label(height: u32) -> String {
    if height >= 4320 {
        "8K".to_string()
    } else if height >= 2160 {
        "4K".to_string()
    } else if height > 0 {
        format!("{height}P")
    } else {
        "视频".to_string()
    }
}

fn quality_label(video: &StreamInfo, estimated_total: Option<u64>) -> String {
    let mut parts = vec![resolution_label(video.height)];
    if video.id == 125 {
        parts.push("HDR10".to_string());
    } else if video.id == 126 {
        parts.push("杜比视界".to_string());
    }
    parts.push(video.codec_name().to_string());
    parts.push(format_bitrate(video.bandwidth));
    if let Some(size) = estimated_total {
        parts.push(format!("约 {}", human_size(size)));
    }
    parts.join(" · ")
}

fn raw_to_play_formats(raw: VideoInfoRaw) -> Result<PlayFormats, String> {
    let dash = raw.dash.unwrap_or_default();
    let mut videos: Vec<StreamInfo> = dash
        .video
        .unwrap_or_default()
        .into_iter()
        .filter_map(convert_stream)
        .collect();
    let mut audios: Vec<StreamInfo> = dash
        .audio
        .unwrap_or_default()
        .into_iter()
        .filter_map(convert_stream)
        .collect();
    videos.sort_by(|a, b| b.bandwidth.cmp(&a.bandwidth));
    audios.sort_by(|a, b| b.bandwidth.cmp(&a.bandwidth));
    if videos.is_empty() {
        return Err("没有获取到可用的视频流。该视频可能需要登录、需要大会员，或受地区/版权限制。".to_string());
    }
    let duration = if raw.timelength > 0.0 {
        Some(raw.timelength / 1000.0)
    } else {
        None
    };
    let audio_idx = if audios.is_empty() { None } else { Some(0) };
    let audio = audio_idx.and_then(|i| audios.get(i));
    let mut options = Vec::new();
    for (i, video) in videos.iter().enumerate() {
        let estimated = match (video.size, audio.and_then(|a| a.size)) {
            (Some(vs), Some(asize)) => Some(vs.saturating_add(asize)),
            (Some(vs), None) => Some(vs),
            _ => duration.map(|d| {
                (((video.bandwidth + audio.map(|a| a.bandwidth).unwrap_or(0)) as f64) * d / 8.0)
                    as u64
            }),
        };
        options.push(QualityOption {
            label: quality_label(video, estimated),
            video_idx: i,
            audio_idx,
            height: video.height,
            codec: video.codec_name().to_string(),
            bandwidth_kbps: video.bandwidth / 1000,
        });
    }
    options.sort_by(|a, b| {
        b.height
            .cmp(&a.height)
            .then_with(|| {
                videos[b.video_idx]
                    .codec_rank()
                    .cmp(&videos[a.video_idx].codec_rank())
            })
            .then_with(|| b.bandwidth_kbps.cmp(&a.bandwidth_kbps))
    });
    let warning = if raw.is_preview == Some(true) {
        Some("当前只有预告/试看片段，完整内容可能需要大会员。".to_string())
    } else if raw
        .accept_quality
        .as_ref()
        .zip(raw.accept_description.as_ref())
        .map(|(q, d)| !q.is_empty() && !d.is_empty())
        .unwrap_or(false)
        && options.iter().all(|o| o.height > 0 && o.height <= 480)
    {
        Some("未登录时通常最高只有 480P；登录后可获得账号权限内的更高画质。".to_string())
    } else {
        None
    };
    Ok(PlayFormats {
        videos,
        audios,
        options,
        duration_secs: duration,
        warning,
    })
}

pub fn parse_cookies_file(path: &std::path::Path) -> Result<Vec<Cookie>, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("读取 Cookie 文件失败：{e}"))?;
    let text = String::from_utf8_lossy(&bytes);
    let trimmed = text.trim_start();
    let mut cookies: Vec<Cookie> = Vec::new();
    if trimmed.starts_with('[') || trimmed.starts_with('{') {
        let value: Value =
            serde_json::from_str(trimmed).map_err(|_| "Cookie 文件不是有效的 JSON。".to_string())?;
        let items = if let Some(arr) = value.as_array() {
            arr.clone()
        } else if let Some(arr) = value.get("cookies").and_then(Value::as_array) {
            arr.clone()
        } else {
            return Err("JSON Cookie 文件中没有找到 cookies 列表。".to_string());
        };
        for item in items {
            let Some(name) = item.get("name").and_then(Value::as_str) else { continue };
            let Some(value) = item.get("value").and_then(Value::as_str) else { continue };
            let domain = item
                .get("domain")
                .and_then(Value::as_str)
                .unwrap_or(".bilibili.com")
                .to_string();
            let path = item
                .get("path")
                .and_then(Value::as_str)
                .unwrap_or("/")
                .to_string();
            let secure = item
                .get("secure")
                .and_then(|v| v.as_bool().or_else(|| v.as_str().map(|s| s.eq_ignore_ascii_case("true"))))
                .unwrap_or(false);
            let cookie = Cookie {
                name: name.trim().to_string(),
                value: value.to_string(),
                domain,
                path,
                secure,
            };
            if cookie.domain.trim_start_matches('.').to_ascii_lowercase().ends_with("bilibili.com") {
                merge_cookie(&mut cookies, cookie);
            }
        }
    } else {
        for raw_line in text.lines() {
            let mut line = raw_line.trim_end_matches('\r');
            if line.trim().is_empty() {
                continue;
            }
            if let Some(rest) = line.strip_prefix("#HttpOnly_") {
                line = rest;
            } else if line.starts_with('#') {
                continue;
            }
            let parts: Vec<&str> = if line.contains('\t') {
                line.split('\t').collect()
            } else {
                line.split_whitespace().collect()
            };
            if parts.len() < 7 {
                continue;
            }
            let domain = parts[0].trim();
            let path = parts[2].trim();
            let secure = parts[3].trim().eq_ignore_ascii_case("true");
            let name = parts[5].trim();
            let value = parts[6].trim();
            if name.is_empty() {
                continue;
            }
            if !domain.trim_start_matches('.').to_ascii_lowercase().ends_with("bilibili.com") {
                continue;
            }
            merge_cookie(
                &mut cookies,
                Cookie {
                    name: name.to_string(),
                    value: value.to_string(),
                    domain: domain.to_string(),
                    path: if path.is_empty() { "/".to_string() } else { path.to_string() },
                    secure,
                },
            );
        }
    }
    if !cookies.iter().any(|c| c.name == "SESSDATA" && !c.value.is_empty()) {
        return Err("Cookie 文件中没有找到 SESSDATA，请确认已登录 B 站后再导出。".to_string());
    }
    Ok(cookies)
}

pub fn validate_cookies(cookies: &[Cookie]) -> Result<UserInfo, String> {
    let api = ApiClient::new(cookies)?;
    match api.fetch_user()? {
        Some(user) => Ok(user),
        None => Err("Cookie 无效或已过期，请重新登录或导出新的 cookies.txt。".to_string()),
    }
}

pub fn fetch_remote_bytes(url: &str, referer: &str, max_bytes: u64) -> Result<Vec<u8>, String> {
    let url = if let Some(rest) = url.strip_prefix("//") {
        format!("https://{rest}")
    } else if let Some(rest) = url.strip_prefix("http://") {
        format!("https://{rest}")
    } else {
        url.to_string()
    };
    let client = make_http_client()?;
    let mut headers = base_headers(referer);
    headers.insert(ACCEPT, HeaderValue::from_static("image/avif,image/webp,image/png,image/jpeg,*/*"));
    let response = client
        .get(&url)
        .headers(headers)
        .send()
        .map_err(|e| network_error("下载封面图片", &e))?;
    if !response.status().is_success() {
        return Err(format!("下载封面图片失败（HTTP {}）。", response.status().as_u16()));
    }
    if let Some(len) = response.content_length() {
        if len > max_bytes {
            return Err("封面图片过大。".to_string());
        }
    }
    let bytes = response
        .bytes()
        .map_err(|e| network_error("下载封面图片", &e))?;
    if bytes.len() as u64 > max_bytes {
        return Err("封面图片过大。".to_string());
    }
    Ok(bytes.to_vec())
}

pub struct QrCodeData {
    pub key: String,
    pub url: String,
}

pub enum QrPoll {
    Waiting,
    Scanned,
    Expired,
    Success { cookies: Vec<Cookie>, user: UserInfo },
    Error(String),
}

#[derive(Clone)]
pub struct QrSession {
    client: Client,
    pub cookies: Vec<Cookie>,
}

impl QrSession {
    pub fn new() -> Result<Self, String> {
        Ok(Self {
            client: make_http_client()?,
            cookies: Vec::new(),
        })
    }

    pub fn refresh_qr(&mut self) -> Result<QrCodeData, String> {
        let response = self
            .client
            .get(API_QR_GENERATE)
            .headers(base_headers(DEFAULT_REFERER))
            .send()
            .map_err(|e| network_error("获取登录二维码", &e))?;
        capture_set_cookies(&response, "passport.bilibili.com", &mut self.cookies);
        let status = response.status();
        let text = response
            .text()
            .map_err(|e| network_error("获取登录二维码", &e))?;
        if !status.is_success() {
            return Err(format!("获取登录二维码失败（HTTP {}）。", status.as_u16()));
        }
        let value: Value =
            serde_json::from_str(&text).map_err(|_| "登录接口返回了无法解析的数据。".to_string())?;
        let code = value.get("code").and_then(Value::as_i64).unwrap_or(-1);
        if code != 0 {
            let message = value.get("message").and_then(Value::as_str).unwrap_or("");
            return Err(api_error("获取登录二维码失败", code, message));
        }
        let key = value
            .pointer("/data/qrcode_key")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let url = value
            .pointer("/data/url")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        if key.is_empty() || url.is_empty() {
            return Err("登录二维码生成失败，请重试。".to_string());
        }
        Ok(QrCodeData { key, url })
    }

    pub fn poll(&mut self, key: &str) -> QrPoll {
        let request = self
            .client
            .get(API_QR_POLL)
            .query(&[("qrcode_key", key)])
            .headers(base_headers(DEFAULT_REFERER))
            .send();
        let response = match request {
            Ok(r) => r,
            Err(e) => return QrPoll::Error(network_error("检查扫码状态", &e)),
        };
        capture_set_cookies(&response, "passport.bilibili.com", &mut self.cookies);
        let status = response.status();
        let text = match response.text() {
            Ok(t) => t,
            Err(e) => return QrPoll::Error(network_error("检查扫码状态", &e)),
        };
        if !status.is_success() {
            return QrPoll::Error(format!("检查扫码状态失败（HTTP {}）。", status.as_u16()));
        }
        let value: Value = match serde_json::from_str(&text) {
            Ok(v) => v,
            Err(_) => return QrPoll::Error("登录接口返回了无法解析的数据。".to_string()),
        };
        let top_code = value.get("code").and_then(Value::as_i64).unwrap_or(-1);
        if top_code != 0 {
            let message = value.get("message").and_then(Value::as_str).unwrap_or("");
            return QrPoll::Error(api_error("检查扫码状态失败", top_code, message));
        }
        let data_code = value.pointer("/data/code").and_then(Value::as_i64).unwrap_or(-1);
        match data_code {
            0 => {
                if !self.cookies.iter().any(|c| c.name == "SESSDATA" && !c.value.is_empty()) {
                    return QrPoll::Error("登录成功但未获取到会话 Cookie，请重试。".to_string());
                }
                let user = fetch_user_with_client(&self.client, &self.cookies)
                    .ok()
                    .flatten()
                    .unwrap_or_else(|| UserInfo {
                        uname: "B 站用户".to_string(),
                        mid: 0,
                        level: 0,
                        vip: false,
                        vip_label: "已登录".to_string(),
                    });
                QrPoll::Success {
                    cookies: self.cookies.clone(),
                    user,
                }
            }
            86101 => QrPoll::Waiting,
            86090 => QrPoll::Scanned,
            86038 => QrPoll::Expired,
            other => QrPoll::Error(format!("登录状态异常（代码 {other}），请刷新二维码重试。")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_cookie_parsing() {
        let c = parse_set_cookie_header(
            "SESSDATA=abc%2C123; Path=/; Domain=.bilibili.com; HttpOnly; Secure; SameSite=None",
            "passport.bilibili.com",
        )
        .unwrap();
        assert_eq!(c.name, "SESSDATA");
        assert_eq!(c.value, "abc%2C123");
        assert_eq!(c.domain, ".bilibili.com");
        assert_eq!(c.path, "/");
        assert!(c.secure);
    }

    #[test]
    fn cookie_text_parsing() {
        let text = "# Netscape HTTP Cookie File\n.bilibili.com\tTRUE\t/\tTRUE\t0\tSESSDATA\tabc\n.bilibili.com\tTRUE\t/\tFALSE\t0\tbili_jct\tdef\n.example.com\tTRUE\t/\tFALSE\t0\tfoo\tbar\n";
        let path = std::env::temp_dir().join("biliextract_test_cookies.txt");
        std::fs::write(&path, text).unwrap();
        let cookies = parse_cookies_file(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(cookies.len(), 2);
        assert!(cookies.iter().any(|c| c.name == "SESSDATA" && c.value == "abc"));
        assert!(cookies.iter().all(|c| c.name != "foo"));
    }

    #[test]
    fn formats_sorted_h264_first() {
        let raw = VideoInfoRaw {
            timelength: 100_000.0,
            accept_quality: Some(vec![80, 64]),
            accept_description: Some(vec!["1080P".into(), "720P".into()]),
            dash: Some(DashRaw {
                video: Some(vec![
                    DashStreamRaw {
                        id: 80,
                        base_url_camel: Some("https://example.com/hevc.m4s".into()),
                        bandwidth: 1_000_000,
                        codecs: "hev1.1".into(),
                        codecid: 12,
                        height: 1080,
                        ..Default::default()
                    },
                    DashStreamRaw {
                        id: 80,
                        base_url_camel: Some("https://example.com/avc.m4s".into()),
                        bandwidth: 3_000_000,
                        codecs: "avc1.640032".into(),
                        codecid: 7,
                        height: 1080,
                        ..Default::default()
                    },
                    DashStreamRaw {
                        id: 64,
                        base_url_camel: Some("https://example.com/720.m4s".into()),
                        bandwidth: 1_200_000,
                        codecs: "avc1.64001F".into(),
                        codecid: 7,
                        height: 720,
                        ..Default::default()
                    },
                ]),
                audio: Some(vec![DashStreamRaw {
                    id: 30280,
                    base_url_camel: Some("https://example.com/audio.m4a".into()),
                    bandwidth: 200_000,
                    codecs: "mp4a.40.2".into(),
                    ..Default::default()
                }]),
            }),
            ..Default::default()
        };
        let formats = raw_to_play_formats(raw).unwrap();
        assert_eq!(formats.options.len(), 3);
        assert_eq!(formats.options[0].height, 1080);
        assert_eq!(formats.options[0].codec, "H.264");
        assert_eq!(formats.options[1].codec, "HEVC");
        assert_eq!(formats.options[2].height, 720);
        assert!(formats.options[0].audio_idx.is_some());
        assert!(formats.warning.is_none());
    }

    #[test]
    fn bvid_and_ep_parsing() {
        assert_eq!(
            parse_bvid_segment("BV1W94y1Y71j/").as_deref(),
            Some("BV1W94y1Y71j")
        );
        assert_eq!(parse_bvid_segment("av123"), None);
        assert_eq!(
            parse_episode_id_from_url("https://www.bilibili.com/bangumi/play/ep780514"),
            Some(780514)
        );
    }
}
