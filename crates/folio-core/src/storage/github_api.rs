use std::time::Duration;

use serde::Deserialize;
use serde_json::json;
use ureq::Agent;

use super::error::StorageError;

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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RepoSummary {
    pub name: String,
    pub full_name: String,
    pub clone_url: String,
    pub private: bool,
}

/// SDK-style boundary for GitHub PAT authentication, repo discovery, and private repo creation.
pub trait GitHubClient: Send + Sync {
    fn get_authenticated_user(&self, token: &str) -> Result<GitHubUser, StorageError>;
    fn list_owner_private_repos(&self, token: &str) -> Result<Vec<RepoSummary>, StorageError>;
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
struct UserResponse {
    login: String,
    name: Option<String>,
    email: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
struct RepoPermissions {
    #[serde(default)]
    pull: Option<bool>,
    #[serde(default)]
    push: Option<bool>,
}

#[derive(Deserialize)]
struct RepoResponse {
    name: Option<String>,
    full_name: String,
    clone_url: String,
    private: bool,
    #[serde(default)]
    permissions: Option<RepoPermissions>,
}

fn verify_repo_write_access(full_name: &str, permissions: Option<&RepoPermissions>) -> Result<(), StorageError> {
    if let Some(perms) = permissions
        && (perms.push == Some(false) || perms.pull == Some(false))
    {
        return Err(StorageError::Sync(format!(
            "PAT can see private repo `{full_name}`, but lacks Git read/write access (pull={}, push={}). Update the token on GitHub to include Repository 'Contents: Read and write' for `{full_name}` (or use a Classic PAT with `repo` scope).",
            perms.pull.unwrap_or(false),
            perms.push.unwrap_or(false),
        )));
    }
    Ok(())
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

/// Formats actionable guidance when GitHub rejects private repo creation (`403`/`422`).
pub fn format_repo_creation_error(
    repo_name: &str,
    api_err: &str,
    accessible_private: &[RepoSummary],
) -> String {
    if api_err.starts_with("HTTP 422") {
        return format!(
            "Repository `{repo_name}` already exists on GitHub, but this PAT does not have access to it ({api_err}). Update the Fine-Grained PAT repository access to include `{repo_name}` or use a Classic PAT with `repo` scope."
        );
    }
    if accessible_private.is_empty() {
        return format!(
            "Could not create private repo `{repo_name}` ({api_err}). Fine-Grained PATs need Account 'Administration: Read & write' + 'All repositories' to create repos, or you can use a Classic PAT (`repo` scope), or create `{repo_name}` privately on GitHub and grant Contents: Read & write."
        );
    }
    let names: Vec<&str> = accessible_private
        .iter()
        .take(5)
        .map(|r| r.name.as_str())
        .collect();
    format!(
        "Repo `{repo_name}` was not found in your PAT scope and repo creation failed ({api_err}). Accessible private repos: {}. Select one of those or grant repo creation permission.",
        names.join(", ")
    )
}

impl GitHubClient for UreqGitHubClient {
    fn get_authenticated_user(&self, token: &str) -> Result<GitHubUser, StorageError> {
        let mut resp = self
            .agent
            .get("https://api.github.com/user")
            .header("Authorization", format!("Bearer {token}"))
            .header("Accept", "application/vnd.github+json")
            .header("User-Agent", "folio")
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

    fn list_owner_private_repos(&self, token: &str) -> Result<Vec<RepoSummary>, StorageError> {
        let mut resp = self
            .agent
            .get("https://api.github.com/user/repos?affiliation=owner&visibility=private&sort=updated&per_page=100")
            .header("Authorization", format!("Bearer {token}"))
            .header("Accept", "application/vnd.github+json")
            .header("User-Agent", "folio")
            .call()
            .map_err(map_ureq_err)?;

        if !resp.status().is_success() {
            return Err(StorageError::Sync(format!(
                "Failed to list repositories: {}",
                read_api_error_message(&mut resp)
            )));
        }

        let repos: Vec<RepoResponse> = resp.body_mut().read_json().map_err(map_ureq_err)?;
        Ok(repos
            .into_iter()
            .filter(|r| r.private)
            .map(|r| {
                let fallback_name = r
                    .full_name
                    .rsplit('/')
                    .next()
                    .unwrap_or(&r.full_name)
                    .to_owned();
                RepoSummary {
                    name: r.name.unwrap_or(fallback_name),
                    full_name: r.full_name,
                    clone_url: r.clone_url,
                    private: r.private,
                }
            })
            .collect())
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
            .header("User-Agent", "folio")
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
            verify_repo_write_access(&repo.full_name, repo.permissions.as_ref())?;
            return Ok(RepoInfo {
                full_name: repo.full_name,
                clone_url: repo.clone_url,
                created: false,
            });
        }

        // Also check owned private repos list in case GET /repos returned 403/404 for a scoped token
        let accessible = self.list_owner_private_repos(token).unwrap_or_default();
        if let Some(existing) = accessible
            .iter()
            .find(|r| r.name.eq_ignore_ascii_case(repo_name))
        {
            return Ok(RepoInfo {
                full_name: existing.full_name.clone(),
                clone_url: existing.clone_url.clone(),
                created: false,
            });
        }

        if status != 404 {
            let err_msg = read_api_error_message(&mut resp);
            return Err(StorageError::Sync(format_repo_creation_error(
                repo_name,
                &err_msg,
                &accessible,
            )));
        }

        let mut create_resp = self
            .agent
            .post("https://api.github.com/user/repos")
            .header("Authorization", format!("Bearer {token}"))
            .header("Accept", "application/vnd.github+json")
            .header("User-Agent", "folio")
            .send_json(json!({
                "name": repo_name,
                "private": true,
                "auto_init": false,
                "description": "Private FOLIO sync repository"
            }))
            .map_err(map_ureq_err)?;

        if !create_resp.status().is_success() {
            let api_err = read_api_error_message(&mut create_resp);
            return Err(StorageError::Sync(format_repo_creation_error(
                repo_name,
                &api_err,
                &accessible,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_clear_error_when_pat_cannot_create_and_has_existing_repos() {
        let accessible = vec![RepoSummary {
            name: "my-private-notes".to_owned(),
            full_name: "alice/my-private-notes".to_owned(),
            clone_url: "https://github.com/alice/my-private-notes.git".to_owned(),
            private: true,
        }];
        let msg = format_repo_creation_error(
            "folio-notes",
            "HTTP 403: Resource not accessible by personal access token",
            &accessible,
        );
        assert!(msg.contains("my-private-notes"));
        assert!(msg.contains("403"));
    }

    #[test]
    fn rejects_repo_without_push_permission_with_actionable_guidance() {
        let perms = RepoPermissions {
            pull: Some(true),
            push: Some(false),
        };
        let err = verify_repo_write_access("alice/folio-notes", Some(&perms)).unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("alice/folio-notes"));
        assert!(msg.contains("Contents: Read and write"));
        assert!(msg.contains("repo"));
    }
}
