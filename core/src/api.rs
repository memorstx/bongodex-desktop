//! The complete list of requests that the app makes to bongodex.com.

use crate::{game::GameState, usage::Day};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::time::Duration;

#[derive(Debug, PartialEq)]
pub enum ApiError {
    /// The link was removed from the website.
    NotLinked,
    Busy,
    Unavailable,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Installation<'a> {
    pub installation_id: &'a str,
    pub platform: &'static str,
    pub app_version: &'static str,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Registration {
    pub beta: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkStart {
    pub device_code: String,
    pub user_code: String,
    pub expires_in_seconds: u64,
    pub poll_seconds: u64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", tag = "status")]
pub enum LinkPoll {
    Pending,
    Expired,
    Linked { token: String, name: Option<String> },
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncDay<'a> {
    pub day: &'a str,
    #[serde(flatten)]
    pub usage: &'a Day,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncRequest<'a> {
    pub app_version: &'static str,
    pub days: Vec<SyncDay<'a>>,
    pub state: Option<&'a GameState>,
    pub error_code: Option<&'static str>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct EquippedItem {
    pub name: String,
    pub icon: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct SyncResponse {
    pub accepted: Vec<String>,
    pub config: SyncConfig,
    #[serde(default)]
    pub equipped: Vec<EquippedItem>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncConfig {
    pub paused: bool,
    pub every_minutes: u32,
}

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const PLATFORM: &str = if cfg!(target_os = "macos") { "macos" } else { "windows" };

pub struct Api {
    agent: ureq::Agent,
    origin: String,
}

impl Api {
    pub fn new(origin: impl Into<String>) -> Self {
        let config = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(20)))
            .user_agent(format!("bongodex-desktop/{APP_VERSION}"))
            .http_status_as_error(false)
            .build();
        Self { agent: config.into(), origin: origin.into() }
    }

    pub fn origin(&self) -> &str {
        &self.origin
    }

    fn post<T: DeserializeOwned>(&self, path: &str, token: Option<&str>, body: impl Serialize) -> Result<T, ApiError> {
        let mut request = self.agent.post(format!("{}/api/desktop/{path}", self.origin));
        if let Some(token) = token {
            request = request.header("Authorization", format!("Bearer {token}"));
        }
        let mut response = request.send_json(body).map_err(|_| ApiError::Unavailable)?;
        match response.status().as_u16() {
            200 => response.body_mut().read_json().map_err(|_| ApiError::Unavailable),
            401 => Err(ApiError::NotLinked),
            429 => Err(ApiError::Busy),
            _ => Err(ApiError::Unavailable),
        }
    }

    pub fn register(&self, installation: Installation) -> Result<Registration, ApiError> {
        self.post("installations", None, installation)
    }

    pub fn start_link(&self, installation: Installation) -> Result<LinkStart, ApiError> {
        self.post("link/start", None, installation)
    }

    pub fn poll_link(&self, device_code: &str) -> Result<LinkPoll, ApiError> {
        self.post("link/poll", None, serde_json::json!({ "deviceCode": device_code }))
    }

    pub fn sync(&self, token: &str, request: &SyncRequest) -> Result<SyncResponse, ApiError> {
        self.post("sync", Some(token), request)
    }

    pub fn unlink(&self, token: &str, delete_data: bool) -> Result<(), ApiError> {
        self.post::<serde_json::Value>("unlink", Some(token), serde_json::json!({ "deleteData": delete_data })).map(drop)
    }
}
