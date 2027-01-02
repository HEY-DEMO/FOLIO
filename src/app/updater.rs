use std::path::{Path, PathBuf};
use std::process::Command;
#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn reg_command() -> Command {
    let mut cmd = Command::new("reg");
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

use folio_core::updates::{
    DownloadedUpdate, UpdateError, UpdateInfo, UpdatePlatform, check_for_update, download_update,
};

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
const STARTUP_RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
const STARTUP_RUN_VALUE: &str = "FOLIO";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdateStatus {
    Idle,
    Checking,
    UpToDate,
    Downloading(String),
    ReadyToInstall(String),
    Installing(String),
    Error(String),
}

impl UpdateStatus {
    pub fn text(&self) -> String {
        match self {
            Self::Idle => "FOLIO checks GitHub Releases for a newer version.".to_owned(),
            Self::Checking => "Checking for updates...".to_owned(),
            Self::UpToDate => format!("FOLIO v{CURRENT_VERSION} is up to date."),
            Self::Downloading(version) => format!("Downloading FOLIO v{version}..."),
            Self::ReadyToInstall(version) => format!(
                "FOLIO v{version} is ready. It installs when FOLIO is unlocked and all notes are saved."
            ),
            Self::Installing(version) => format!("Installing FOLIO v{version}..."),
            Self::Error(message) => format!("Update failed: {message}"),
        }
    }

    pub fn is_busy(&self) -> bool {
        matches!(
            self,
            Self::Checking | Self::Downloading(_) | Self::Installing(_)
        )
    }
}

pub fn update_cache_dir() -> PathBuf {
    std::env::temp_dir().join("folio-updates")
}

pub fn check_windows_update(current_version: &str) -> Result<Option<UpdateInfo>, UpdateError> {
    check_for_update(current_version, UpdatePlatform::Windows)
}

pub fn download_windows_update(info: &UpdateInfo) -> Result<DownloadedUpdate, UpdateError> {
    download_update(info, &update_cache_dir())
}

pub fn startup_run_value(exe_path: &Path) -> String {
    format!("\"{}\"", exe_path.display())
}

pub fn current_exe_path() -> Option<PathBuf> {
    std::env::current_exe().ok()
}

pub fn launch_windows_installer(installer: &Path) -> Result<(), String> {
    Command::new(installer)
        .args([
            "/SILENT",
            "/SUPPRESSMSGBOXES",
            "/NORESTART",
            "/CLOSEAPPLICATIONS",
        ])
        .spawn()
        .map(|_| ())
        .map_err(|err| format!("Could not start the update installer: {err}"))
}

pub fn apply_startup_launch(enabled: bool, exe_path: &Path) -> Result<(), String> {
    apply_startup_launch_for_platform(enabled, exe_path, cfg!(windows))
}

fn apply_startup_launch_for_platform(
    enabled: bool,
    exe_path: &Path,
    supported: bool,
) -> Result<(), String> {
    if !supported {
        return Err("Launch on startup is only supported on Windows.".to_owned());
    }
    if enabled {
        let value = startup_run_value(exe_path);
        let status = reg_command()
            .args([
                "add",
                STARTUP_RUN_KEY,
                "/v",
                STARTUP_RUN_VALUE,
                "/t",
                "REG_SZ",
                "/d",
                &value,
                "/f",
            ])
            .status()
            .map_err(|err| format!("Could not write the Windows startup entry: {err}"))?;
        if !status.success() {
            return Err(format!(
                "Windows rejected the startup entry (exit code {status})."
            ));
        }
        Ok(())
    } else {
        let existing = reg_command()
            .args(["query", STARTUP_RUN_KEY, "/v", STARTUP_RUN_VALUE])
            .output()
            .map_err(|err| format!("Could not read the Windows startup entry: {err}"))?;
        if !existing.status.success() {
            return Ok(());
        }
        let status = reg_command()
            .args(["delete", STARTUP_RUN_KEY, "/v", STARTUP_RUN_VALUE, "/f"])
            .status()
            .map_err(|err| format!("Could not remove the Windows startup entry: {err}"))?;
        if !status.success() {
            return Err(format!(
                "Windows rejected the startup entry removal (exit code {status})."
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn update_status_texts_cover_idle_through_error() {
        assert!(UpdateStatus::Idle.text().contains("GitHub Releases"));
        assert_eq!(UpdateStatus::Checking.text(), "Checking for updates...");
        assert!(UpdateStatus::UpToDate.text().contains(CURRENT_VERSION));
        assert_eq!(
            UpdateStatus::Downloading("2.3.0".to_owned()).text(),
            "Downloading FOLIO v2.3.0..."
        );
        assert!(UpdateStatus::ReadyToInstall("2.3.0".to_owned()).text().contains("2.3.0"));
        assert!(UpdateStatus::Installing("2.3.0".to_owned()).text().contains("Installing"));
        assert!(UpdateStatus::Error("offline".to_owned()).text().contains("offline"));
        assert!(UpdateStatus::Checking.is_busy());
        assert!(!UpdateStatus::UpToDate.is_busy());
    }

    #[test]
    fn startup_run_value_quotes_executable_path() {
        assert_eq!(
            startup_run_value(Path::new(r"C:\Program Files\FOLIO\folio.exe")),
            r#""C:\Program Files\FOLIO\folio.exe""#
        );
    }

    #[test]
    fn startup_launch_reports_unsupported_platforms() {
        let err = apply_startup_launch_for_platform(false, Path::new("folio.exe"), false)
            .unwrap_err();
        assert!(err.contains("Windows"));
    }
}
