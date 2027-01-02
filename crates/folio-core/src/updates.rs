use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use aws_lc_rs::digest::{Context as Sha256Context, SHA256, digest};
use serde::Deserialize;
use thiserror::Error;
use ureq::Agent;

pub const UPDATE_REPO_OWNER: &str = "HEY-DEMO";
pub const UPDATE_REPO_NAME: &str = "FOLIO";
pub const UPDATE_RELEASES_URL: &str =
    "https://api.github.com/repos/HEY-DEMO/FOLIO/releases/latest";
pub const CHECKSUM_ASSET_NAME: &str = "SHA256SUMS.txt";
const WINDOWS_SETUP_SUFFIX: &str = "-windows-x86_64-setup.exe";
const ANDROID_APK_SUFFIX: &str = "-android-universal.apk";
const MAX_METADATA_BYTES: u64 = 4 * 1024 * 1024;
const MAX_ASSET_BYTES: u64 = 512 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdatePlatform {
    Windows,
    Android,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateInfo {
    pub version: String,
    pub tag: String,
    pub asset_name: String,
    pub asset_url: String,
    pub checksum_url: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DownloadedUpdate {
    pub path: PathBuf,
    pub version: String,
    pub asset_name: String,
}

#[derive(Debug, Error)]
pub enum UpdateError {
    #[error("update check failed: {0}")]
    Http(String),
    #[error("could not read update metadata: {0}")]
    Parse(String),
    #[error("invalid version string: {0}")]
    InvalidVersion(String),
    #[error("release v{version} does not include {asset_name}")]
    MissingAsset { version: String, asset_name: String },
    #[error("release v{version} does not include {CHECKSUM_ASSET_NAME}")]
    MissingChecksum { version: String },
    #[error("checksum list has no valid SHA-256 entry for {asset_name}")]
    MissingChecksumEntry { asset_name: String },
    #[error("update download failed for {asset_name}")]
    ChecksumMismatch { asset_name: String },
    #[error("update I/O error: {0}")]
    Io(#[from] std::io::Error),
}

#[derive(Deserialize)]
struct ReleaseResponse {
    tag_name: String,
    #[serde(default)]
    assets: Vec<ReleaseAsset>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
}

#[derive(Deserialize)]
struct ReleaseAsset {
    name: String,
    browser_download_url: String,
}

fn metadata_agent() -> Agent {
    Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(30)))
        .build()
        .into()
}

fn download_agent() -> Agent {
    Agent::config_builder()
        .http_status_as_error(false)
        .timeout_per_read(Some(Duration::from_secs(30)))
        .timeout_global(Some(Duration::from_secs(600)))
        .build()
        .into()
}

pub fn normalize_version(version: &str) -> &str {
    version.trim().strip_prefix('v').unwrap_or(version.trim())
}

pub fn parse_semver(version: &str) -> Option<(u64, u64, u64)> {
    let normalized = normalize_version(version);
    let core = normalized.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

pub fn is_newer_version(current: &str, latest: &str) -> Result<bool, UpdateError> {
    let current_parsed = parse_semver(current)
        .ok_or_else(|| UpdateError::InvalidVersion(current.to_owned()))?;
    let latest_parsed = parse_semver(latest)
        .ok_or_else(|| UpdateError::InvalidVersion(latest.to_owned()))?;
    Ok(latest_parsed > current_parsed)
}

pub fn asset_name_for(platform: UpdatePlatform, version: &str) -> String {
    let normalized = normalize_version(version);
    let suffix = match platform {
        UpdatePlatform::Windows => WINDOWS_SETUP_SUFFIX,
        UpdatePlatform::Android => ANDROID_APK_SUFFIX,
    };
    format!("folio-v{normalized}{suffix}")
}

pub fn checksum_for_asset(checksums_text: &str, asset_name: &str) -> Option<String> {
    for line in checksums_text.lines() {
        let mut parts = line.split_whitespace();
        let hash = parts.next()?;
        let name = parts.next()?.trim_start_matches('*');
        if name == asset_name && hash.len() == 64 && hash.chars().all(|c| c.is_ascii_hexdigit()) {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

fn encode_sha256_hex(digest_bytes: &[u8]) -> String {
    let mut out = String::with_capacity(64);
    for byte in digest_bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let d = digest(&SHA256, bytes);
    encode_sha256_hex(d.as_ref())
}

fn read_response_bytes(resp: &mut ureq::http::Response<ureq::Body>, url: &str) -> Result<Vec<u8>, UpdateError> {
    if !resp.status().is_success() {
        return Err(UpdateError::Http(format!("{url} returned HTTP {}", resp.status().as_u16())));
    }
    let mut bytes = Vec::new();
    resp.body_mut()
        .with_config()
        .limit(MAX_METADATA_BYTES)
        .reader()
        .read_to_end(&mut bytes)
        .map_err(|err| UpdateError::Http(format!("{url}: {err}")))?;
    Ok(bytes)
}

fn stream_asset_with_sha256(
    resp: &mut ureq::http::Response<ureq::Body>,
    url: &str,
    part_path: &Path,
) -> Result<String, UpdateError> {
    if !resp.status().is_success() {
        return Err(UpdateError::Http(format!("{url} returned HTTP {}", resp.status().as_u16())));
    }
    let mut reader = resp.body_mut().with_config().limit(MAX_ASSET_BYTES).reader();
    let mut file = fs::File::create(part_path)?;
    let mut hasher = Sha256Context::new(&SHA256);
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(err) => {
                drop(file);
                let _ = fs::remove_file(part_path);
                return Err(UpdateError::Http(format!("{url}: {err}")));
            }
        };
        if let Err(err) = file.write_all(&buf[..n]) {
            drop(file);
            let _ = fs::remove_file(part_path);
            return Err(UpdateError::Io(err));
        }
        hasher.update(&buf[..n]);
    }
    file.flush()?;
    Ok(encode_sha256_hex(hasher.finish().as_ref()))
}

pub fn check_for_update(
    current_version: &str,
    platform: UpdatePlatform,
) -> Result<Option<UpdateInfo>, UpdateError> {
    check_for_update_at(current_version, platform, UPDATE_RELEASES_URL)
}

pub fn check_for_update_at(
    current_version: &str,
    platform: UpdatePlatform,
    releases_url: &str,
) -> Result<Option<UpdateInfo>, UpdateError> {
    let agent = metadata_agent();
    let mut resp = agent
        .get(releases_url)
        .header("Accept", "application/vnd.github+json")
        .header("User-Agent", "folio-updater")
        .call()
        .map_err(|err| UpdateError::Http(err.to_string()))?;
    let bytes = read_response_bytes(&mut resp, releases_url)?;
    let release: ReleaseResponse =
        serde_json::from_slice(&bytes).map_err(|err| UpdateError::Parse(err.to_string()))?;
    if release.draft || release.prerelease {
        return Ok(None);
    }
    let version = normalize_version(&release.tag_name).to_owned();
    if !is_newer_version(current_version, &version)? {
        return Ok(None);
    }
    let asset_name = asset_name_for(platform, &version);
    let Some(asset) = release.assets.iter().find(|a| a.name == asset_name) else {
        return Err(UpdateError::MissingAsset {
            version,
            asset_name,
        });
    };
    let checksum_url = release
        .assets
        .iter()
        .find(|a| a.name == CHECKSUM_ASSET_NAME)
        .map(|a| a.browser_download_url.clone());
    Ok(Some(UpdateInfo {
        version,
        tag: release.tag_name,
        asset_name,
        asset_url: asset.browser_download_url.clone(),
        checksum_url,
    }))
}

pub fn download_update(
    info: &UpdateInfo,
    dest_dir: &Path,
) -> Result<DownloadedUpdate, UpdateError> {
    let checksum_url = info
        .checksum_url
        .as_deref()
        .ok_or_else(|| UpdateError::MissingChecksum {
            version: info.version.clone(),
        })?;
    fs::create_dir_all(dest_dir)?;
    let meta_agent = metadata_agent();

    let mut checksum_resp = meta_agent
        .get(checksum_url)
        .header("User-Agent", "folio-updater")
        .call()
        .map_err(|err| UpdateError::Http(err.to_string()))?;
    let checksum_bytes = read_response_bytes(&mut checksum_resp, checksum_url)?;
    let checksum_text = String::from_utf8_lossy(&checksum_bytes);
    let expected = checksum_for_asset(&checksum_text, &info.asset_name).ok_or_else(|| {
        UpdateError::MissingChecksumEntry {
            asset_name: info.asset_name.clone(),
        }
    })?;

    let path = dest_dir.join(&info.asset_name);
    let part_path = dest_dir.join(format!("{}.part", info.asset_name));
    let dl_agent = download_agent();
    let mut asset_resp = dl_agent
        .get(&info.asset_url)
        .header("User-Agent", "folio-updater")
        .call()
        .map_err(|err| UpdateError::Http(err.to_string()))?;
    let actual = stream_asset_with_sha256(&mut asset_resp, &info.asset_url, &part_path)?;
    if actual != expected {
        let _ = fs::remove_file(&part_path);
        return Err(UpdateError::ChecksumMismatch {
            asset_name: info.asset_name.clone(),
        });
    }

    if path.exists() {
        let _ = fs::remove_file(&path);
    }
    fs::rename(&part_path, &path)?;
    Ok(DownloadedUpdate {
        path,
        version: info.version.clone(),
        asset_name: info.asset_name.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::net::TcpListener;
    use std::sync::Arc;
    use std::thread;

    fn mock_server(routes: HashMap<String, (u16, Vec<u8>)>, expected_requests: usize) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let routes = Arc::new(routes);
        thread::spawn(move || {
            for _ in 0..expected_requests {
                let Ok((mut stream, _)) = listener.accept() else {
                    break;
                };
                let mut buf = [0u8; 4096];
                let n = stream.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);
                let path = req
                    .lines()
                    .next()
                    .and_then(|line| line.split_whitespace().nth(1))
                    .unwrap_or("/")
                    .to_owned();
                let (status, body) = routes
                    .get(&path)
                    .cloned()
                    .unwrap_or((404, b"not found".to_vec()));
                let reason = if status == 200 { "OK" } else { "Not Found" };
                let header = format!(
                    "HTTP/1.1 {status} {reason}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(header.as_bytes());
                let _ = stream.write_all(&body);
            }
        });
        format!("http://{addr}")
    }

    fn release_json(tag: &str, assets: &[(&str, &str)]) -> Vec<u8> {
        let assets_json: Vec<serde_json::Value> = assets
            .iter()
            .map(|(name, url)| {
                serde_json::json!({
                    "name": name,
                    "browser_download_url": url,
                })
            })
            .collect();
        serde_json::to_vec(&serde_json::json!({
            "tag_name": tag,
            "draft": false,
            "prerelease": false,
            "assets": assets_json,
        }))
        .unwrap()
    }

    #[test]
    fn version_comparison_handles_major_minor_patch_and_v_prefix() {
        assert!(is_newer_version("2.0.0", "v2.0.1").unwrap());
        assert!(is_newer_version("v2.9.9", "v2.10.0").unwrap());
        assert!(is_newer_version("2.0.0", "3.0.0").unwrap());
        assert!(!is_newer_version("2.0.0", "v2.0.0").unwrap());
        assert!(!is_newer_version("2.1.0", "v2.0.9").unwrap());
        assert!(is_newer_version("2.0.0", "2.0.0").is_ok());
        assert!(is_newer_version("not-a-version", "v2.0.0").is_err());
    }

    #[test]
    fn asset_names_match_release_pipeline() {
        assert_eq!(
            asset_name_for(UpdatePlatform::Windows, "v2.3.0"),
            "folio-v2.3.0-windows-x86_64-setup.exe"
        );
        assert_eq!(
            asset_name_for(UpdatePlatform::Android, "2.3.0"),
            "folio-v2.3.0-android-universal.apk"
        );
    }

    #[test]
    fn check_for_update_selects_platform_asset_from_latest_release() {
        let base = mock_server(
            HashMap::from([(
                "/latest".to_owned(),
                (
                    200,
                    release_json(
                        "v2.3.0",
                        &[
                            (
                                "folio-v2.3.0-windows-x86_64-setup.exe",
                                "https://example.test/setup.exe",
                            ),
                            (
                                "folio-v2.3.0-android-universal.apk",
                                "https://example.test/app.apk",
                            ),
                            ("SHA256SUMS.txt", "https://example.test/SHA256SUMS.txt"),
                        ],
                    ),
                ),
            )]),
            1,
        );
        let url = format!("{base}/latest");
        let win = check_for_update_at("2.0.0", UpdatePlatform::Windows, &url)
            .unwrap()
            .unwrap();
        assert_eq!(win.version, "2.3.0");
        assert_eq!(win.tag, "v2.3.0");
        assert_eq!(win.asset_name, "folio-v2.3.0-windows-x86_64-setup.exe");
        assert_eq!(win.asset_url, "https://example.test/setup.exe");
        assert_eq!(win.checksum_url.as_deref(), Some("https://example.test/SHA256SUMS.txt"));
    }

    #[test]
    fn check_for_update_selects_android_asset_and_returns_none_when_current() {
        let base = mock_server(
            HashMap::from([(
                "/latest".to_owned(),
                (
                    200,
                    release_json(
                        "v2.3.0",
                        &[(
                            "folio-v2.3.0-android-universal.apk",
                            "https://example.test/app.apk",
                        )],
                    ),
                ),
            )]),
            1,
        );
        let url = format!("{base}/latest");
        let info = check_for_update_at("2.0.0", UpdatePlatform::Android, &url)
            .unwrap()
            .unwrap();
        assert_eq!(info.asset_name, "folio-v2.3.0-android-universal.apk");
        assert!(info.checksum_url.is_none());

        let base = mock_server(
            HashMap::from([(
                "/latest".to_owned(),
                (200, release_json("v2.0.0", &[])),
            )]),
            1,
        );
        let url = format!("{base}/latest");
        assert!(
            check_for_update_at("2.0.0", UpdatePlatform::Windows, &url)
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn check_for_update_reports_missing_platform_asset() {
        let base = mock_server(
            HashMap::from([(
                "/latest".to_owned(),
                (
                    200,
                    release_json(
                        "v2.3.0",
                        &[(
                            "folio-v2.3.0-android-universal.apk",
                            "https://example.test/app.apk",
                        )],
                    ),
                ),
            )]),
            1,
        );
        let url = format!("{base}/latest");
        let err = check_for_update_at("2.0.0", UpdatePlatform::Windows, &url).unwrap_err();
        assert!(matches!(err, UpdateError::MissingAsset { .. }));
    }

    #[test]
    fn download_update_verifies_sha256_and_writes_asset() {
        let installer = b"new-installer-bytes".to_vec();
        let hash = sha256_hex(&installer);
        let checksums = format!(
            "{hash}  folio-v2.3.0-windows-x86_64-setup.exe\n"
        );
        let base = mock_server(
            HashMap::from([
                (
                    "/setup.exe".to_owned(),
                    (200, installer.clone()),
                ),
                (
                    "/SHA256SUMS.txt".to_owned(),
                    (200, checksums.into_bytes()),
                ),
            ]),
            2,
        );
        let info = UpdateInfo {
            version: "2.3.0".to_owned(),
            tag: "v2.3.0".to_owned(),
            asset_name: "folio-v2.3.0-windows-x86_64-setup.exe".to_owned(),
            asset_url: format!("{base}/setup.exe"),
            checksum_url: Some(format!("{base}/SHA256SUMS.txt")),
        };
        let dir = tempfile::tempdir().unwrap();
        let downloaded = download_update(&info, dir.path()).unwrap();
        assert_eq!(downloaded.path, dir.path().join(&info.asset_name));
        assert_eq!(fs::read(&downloaded.path).unwrap(), installer);
    }

    #[test]
    fn download_update_rejects_checksum_mismatch() {
        let base = mock_server(
            HashMap::from([
                ("/setup.exe".to_owned(), (200, b"tampered".to_vec())),
                (
                    "/SHA256SUMS.txt".to_owned(),
                    (
                        200,
                        format!("{}  folio-v2.3.0-windows-x86_64-setup.exe\n", "0".repeat(64))
                            .into_bytes(),
                    ),
                ),
            ]),
            2,
        );
        let info = UpdateInfo {
            version: "2.3.0".to_owned(),
            tag: "v2.3.0".to_owned(),
            asset_name: "folio-v2.3.0-windows-x86_64-setup.exe".to_owned(),
            asset_url: format!("{base}/setup.exe"),
            checksum_url: Some(format!("{base}/SHA256SUMS.txt")),
        };
        let dir = tempfile::tempdir().unwrap();
        let err = download_update(&info, dir.path()).unwrap_err();
        assert!(matches!(err, UpdateError::ChecksumMismatch { .. }));
        assert!(!dir.path().join(&info.asset_name).exists());
    }

    #[test]
    fn checksum_parser_accepts_binary_marker_and_ignores_other_files() {
        let hash = "a".repeat(64);
        let text = format!("{hash} *folio-v2.3.0-android-universal.apk\n{hash}  other.apk\n");
        assert_eq!(
            checksum_for_asset(&text, "folio-v2.3.0-android-universal.apk"),
            Some(hash)
        );
        assert_eq!(checksum_for_asset(&text, "missing.apk"), None);
    }

    #[test]
    fn download_update_streams_assets_larger_than_10mb_and_verifies_sha256() {
        let big_apk = vec![0x5Au8; 11 * 1024 * 1024 + 137];
        let hash = sha256_hex(&big_apk);
        let checksums = format!("{hash}  folio-v2.3.0-android-universal.apk\n");
        let base = mock_server(
            HashMap::from([
                ("/app.apk".to_owned(), (200, big_apk)),
                ("/SHA256SUMS.txt".to_owned(), (200, checksums.into_bytes())),
            ]),
            2,
        );
        let info = UpdateInfo {
            version: "2.3.0".to_owned(),
            tag: "v2.3.0".to_owned(),
            asset_name: "folio-v2.3.0-android-universal.apk".to_owned(),
            asset_url: format!("{base}/app.apk"),
            checksum_url: Some(format!("{base}/SHA256SUMS.txt")),
        };
        let dir = tempfile::tempdir().unwrap();
        let downloaded = download_update(&info, dir.path()).unwrap();
        assert_eq!(
            fs::metadata(&downloaded.path).unwrap().len(),
            11 * 1024 * 1024 + 137
        );
        assert!(!dir.path().join("folio-v2.3.0-android-universal.apk.part").exists());
    }
}
