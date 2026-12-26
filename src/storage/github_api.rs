use std::time::Duration;

use serde::Deserialize;
use serde_json::json;
use ureq::Agent;

use super::error::StorageError;

pub const DEFAULT_GITHUB_OAUTH_CLIENT_ID: Option<&str> = option_env!("NOTEPAD_GITHUB_CLIENT_ID");

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceCodePrompt {
    pub device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    pub expires_in_secs: u64,
    pub interval_secs: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DeviceTokenPoll {
    Pending,
    SlowDown,
    AccessToken(String),
    Expired,
    AccessDenied,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitHubUser {
    pub login: String,
    pub name: Option<String>,
    pub email: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RepoInfo {
    pub full_name: String,
    pub clone_url: String,
    pub created: bool,
}

/// SDK-style boundary for GitHub OAuth Device Flow and one-time private repo setup.
pub trait GitHubClient: Send + Sync {
    fn start_device_flow(&self, client_id: &str) -> Result<DeviceCodePrompt, StorageError>;
    fn poll_device_token(
        &self,
        client_id: &str,
        device_code: &str,
    ) -> Result<DeviceTokenPoll, StorageError>;
    fn get_authenticated_user(&self, token: &str) -> Result<GitHubUser, StorageError>;
    fn ensure_private_repo(
        &self,
        token: &str,
        owner: &str,
        repo_name: &str,
    ) -> Result<RepoInfo, StorageError>;
}

#[derive(Clone, Debug)]
pub struct UreqGitHubClient {
    agent: Agent,
}

impl Default for UreqGitHubClient {
    fn default() -> Self {
        Self::new()
    }
}

impl UreqGitHubClient {
    pub fn new() -> Self {
        let cfg = Agent::config_builder()
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(15)))
            .build();
        Self { agent: cfg.into() }
    }
}

#[derive(Deserialize)]
struct DeviceCodeResponse {
    device_code: String,
    user_code: String,
    verification_uri: String,
    expires_in: u64,
    interval: Option<u64>,
}

#[derive(Deserialize)]
struct DeviceTokenResponse {
    access_token: Option<String>,
    error: Option<String>,
    error_description: Option<String>,
}

#[derive(Deserialize)]
struct UserResponse {
    login: String,
    name: Option<String>,
    email: Option<String>,
}

#[derive(Deserialize)]
struct RepoResponse {
    full_name: String,
    clone_url: String,
    private: bool,
}

#[derive(Deserialize)]
struct ApiErrorResponse {
    message: Option<String>,
}

fn map_ureq_err(err: ureq::Error) -> StorageError {
    StorageError::Sync(format!("GitHub HTTP error: {err}"))
}

fn read_api_error_message(resp: &mut ureq::http::Response<ureq::Body>) -> String {
    let status = resp.status().as_u16();
    if let Ok(parsed) = resp.body_mut().read_json::<ApiErrorResponse>()
        && let Some(msg) = parsed.message
    {
        return format!("HTTP {status}: {msg}");
    }
    format!("HTTP {status}")
}

impl GitHubClient for UreqGitHubClient {
    fn start_device_flow(&self, client_id: &str) -> Result<DeviceCodePrompt, StorageError> {
        let mut resp = self
            .agent
            .post("https://github.com/login/device/code")
            .header("Accept", "application/json")
            .header("User-Agent", "markdown-notepad")
            .send_form([("client_id", client_id), ("scope", "repo")])
            .map_err(map_ureq_err)?;

        if !resp.status().is_success() {
            return Err(StorageError::Sync(format!(
                "device flow start failed: {}",
                read_api_error_message(&mut resp)
            )));
        }

        let payload: DeviceCodeResponse = resp.body_mut().read_json().map_err(map_ureq_err)?;
        Ok(DeviceCodePrompt {
            device_code: payload.device_code,
            user_code: payload.user_code,
            verification_uri: payload.verification_uri,
            expires_in_secs: payload.expires_in,
            interval_secs: payload.interval.unwrap_or(5),
        })
    }

    fn poll_device_token(
        &self,
        client_id: &str,
        device_code: &str,
    ) -> Result<DeviceTokenPoll, StorageError> {
        let mut resp = self
            .agent
            .post("https://github.com/login/oauth/access_token")
            .header("Accept", "application/json")
            .header("User-Agent", "markdown-notepad")
            .send_form([
                ("client_id", client_id),
                ("device_code", device_code),
                ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
            ])
            .map_err(map_ureq_err)?;

        if !resp.status().is_success() {
            return Err(StorageError::Sync(format!(
                "device token poll failed: {}",
                read_api_error_message(&mut resp)
            )));
        }

        let payload: DeviceTokenResponse = resp.body_mut().read_json().map_err(map_ureq_err)?;
        if let Some(token) = payload.access_token {
            return Ok(DeviceTokenPoll::AccessToken(token));
        }

        match payload.error.as_deref() {
            Some("authorization_pending") => Ok(DeviceTokenPoll::Pending),
            Some("slow_down") => Ok(DeviceTokenPoll::SlowDown),
            Some("expired_token") => Ok(DeviceTokenPoll::Expired),
            Some("access_denied") => Ok(DeviceTokenPoll::AccessDenied),
            Some(other) => {
                let detail = payload.error_description.unwrap_or_default();
                Err(StorageError::Sync(format!("OAuth error {other}: {detail}")))
            }
            None => Err(StorageError::Sync("unexpected empty OAuth token response".to_owned())),
        }
    }

    fn get_authenticated_user(&self, token: &str) -> Result<GitHubUser, StorageError> {
        let mut resp = self
            .agent
            .get("https://api.github.com/user")
            .header("Authorization", format!("Bearer {token}"))
            .header("Accept", "application/vnd.github+json")
            .header("User-Agent", "markdown-notepad")
            .call()
            .map_err(map_ureq_err)?;

        if !resp.status().is_success() {
            return Err(StorageError::Sync(format!(
                "GitHub auth check failed: {}",
                read_api_error_message(&mut resp)
            )));
        }

        let user: UserResponse = resp.body_mut().read_json().map_err(map_ureq_err)?;
        Ok(GitHubUser {
            login: user.login,
            name: user.name,
            email: user.email,
        })
    }

    fn ensure_private_repo(
        &self,
        token: &str,
        owner: &str,
        repo_name: &str,
    ) -> Result<RepoInfo, StorageError> {
        let get_url = format!("https://api.github.com/repos/{owner}/{repo_name}");
        let mut resp = self
            .agent
            .get(&get_url)
            .header("Authorization", format!("Bearer {token}"))
            .header("Accept", "application/vnd.github+json")
            .header("User-Agent", "markdown-notepad")
            .call()
            .map_err(map_ureq_err)?;

        let status = resp.status().as_u16();
        if status == 200 {
            let repo: RepoResponse = resp.body_mut().read_json().map_err(map_ureq_err)?;
            if !repo.private {
                return Err(StorageError::Sync(format!(
                    "repository `{}` already exists as PUBLIC; refusing to sync private notes to a public repo",
                    repo.full_name
                )));
            }
            return Ok(RepoInfo {
                full_name: repo.full_name,
                clone_url: repo.clone_url,
                created: false,
            });
        }
        if status != 404 {
            return Err(StorageError::Sync(format!(
                "repo lookup failed: {}",
                read_api_error_message(&mut resp)
            )));
        }

        let mut create_resp = self
            .agent
            .post("https://api.github.com/user/repos")
            .header("Authorization", format!("Bearer {token}"))
            .header("Accept", "application/vnd.github+json")
            .header("User-Agent", "markdown-notepad")
            .send_json(json!({
                "name": repo_name,
                "private": true,
                "auto_init": false,
                "description": "Private Markdown Notepad sync repository"
            }))
            .map_err(map_ureq_err)?;

        if !create_resp.status().is_success() {
            return Err(StorageError::Sync(format!(
                "private repo creation failed: {}",
                read_api_error_message(&mut create_resp)
            )));
        }

        let repo: RepoResponse = create_resp.body_mut().read_json().map_err(map_ureq_err)?;
        Ok(RepoInfo {
            full_name: repo.full_name,
            clone_url: repo.clone_url,
            created: true,
        })
    }
}
