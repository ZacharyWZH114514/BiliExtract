use serde::{Deserialize, Serialize};

fn default_cookie_domain() -> String {
    ".bilibili.com".to_string()
}

fn default_cookie_path() -> String {
    "/".to_string()
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Cookie {
    pub name: String,
    pub value: String,
    #[serde(default = "default_cookie_domain")]
    pub domain: String,
    #[serde(default = "default_cookie_path")]
    pub path: String,
    #[serde(default)]
    pub secure: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
pub struct UserInfo {
    #[serde(default)]
    pub uname: String,
    #[serde(default)]
    pub mid: u64,
    #[serde(default)]
    pub level: u32,
    #[serde(default)]
    pub vip: bool,
    #[serde(default)]
    pub vip_label: String,
}

impl UserInfo {
    pub fn is_vip(&self) -> bool {
        self.vip
    }
}

#[derive(Clone, Debug)]
pub struct PageItem {
    /// 1-based index used in filenames and UI.
    pub index: usize,
    pub title: String,
    pub cid: u64,
    pub bvid: Option<String>,
    pub aid: Option<u64>,
    pub ep_id: Option<u64>,
    pub duration_secs: f64,
}

impl PageItem {
    pub fn is_pgc(&self) -> bool {
        self.ep_id.is_some()
    }

    pub fn id_label(&self) -> String {
        if let Some(bvid) = &self.bvid {
            if !bvid.is_empty() {
                return bvid.clone();
            }
        }
        if let Some(ep) = self.ep_id {
            return format!("ep{ep}");
        }
        if let Some(aid) = self.aid {
            return format!("av{aid}");
        }
        format!("cid{}", self.cid)
    }
}

#[derive(Clone, Debug)]
pub struct ParsedMedia {
    pub source_url: String,
    pub title: String,
    pub uploader: String,
    pub cover_url: Option<String>,
    pub duration_secs: f64,
    pub pages: Vec<PageItem>,
}

#[derive(Clone, Debug, Default)]
pub struct StreamInfo {
    pub id: i64,
    pub urls: Vec<String>,
    pub bandwidth: u64,
    pub codecs: String,
    pub codecid: u32,
    pub width: u32,
    pub height: u32,
    pub size: Option<u64>,
}

impl StreamInfo {
    pub fn codec_name(&self) -> &'static str {
        let c = self.codecs.to_ascii_lowercase();
        if c.starts_with("avc1") || c.starts_with("avc3") || c == "h264" {
            "H.264"
        } else if c.starts_with("hev1") || c.starts_with("hvc1") || c == "hevc" {
            "HEVC"
        } else if c.starts_with("av01") || c.starts_with("av1") {
            "AV1"
        } else if c.starts_with("vp09") || c.starts_with("vp9") {
            "VP9"
        } else {
            match self.codecid {
                7 => "H.264",
                12 => "HEVC",
                13 => "AV1",
                _ => "视频",
            }
        }
    }

    pub fn codec_rank(&self) -> u8 {
        match self.codec_name() {
            "H.264" => 3,
            "HEVC" => 2,
            "AV1" => 1,
            "VP9" => 0,
            _ => 0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct QualityOption {
    pub label: String,
    pub video_idx: usize,
    pub audio_idx: Option<usize>,
    pub height: u32,
    pub codec: String,
    pub bandwidth_kbps: u64,
}

#[derive(Clone, Debug, Default)]
pub struct PlayFormats {
    pub videos: Vec<StreamInfo>,
    pub audios: Vec<StreamInfo>,
    pub options: Vec<QualityOption>,
    pub duration_secs: Option<f64>,
    pub warning: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Settings {
    #[serde(default)]
    pub output_dir: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct HistoryItem {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub quality: String,
    #[serde(default)]
    pub size_bytes: u64,
    #[serde(default)]
    pub timestamp: i64,
}
