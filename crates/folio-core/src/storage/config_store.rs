use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::error::StorageError;

pub const DEFAULT_SYNC_REPO_NAME: &str = "folio-notes";
pub const DEFAULT_SYNC_DEBOUNCE_SECS: u64 = 45;
pub const DEFAULT_FAVORITE_CATEGORY: &str = "Default";

fn default_check_updates_on_startup() -> bool {
    true
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FavoriteCategory {
    pub name: String,
    #[serde(default)]
    pub notes: Vec<PathBuf>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuthMode {
    OAuthDeviceFlow,
    PersonalAccessToken,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SyncConfig {
    pub sync_folder: Option<PathBuf>,
    pub repo_name: String,
    pub github_username: Option<String>,
    pub oauth_client_id: Option<String>,
    pub debounce_seconds: u64,
    pub auth_mode: Option<AuthMode>,
}

impl Default for SyncConfig {
    fn default() -> Self {
        Self {
            sync_folder: None,
            repo_name: DEFAULT_SYNC_REPO_NAME.to_owned(),
            github_username: None,
            oauth_client_id: None,
            debounce_seconds: DEFAULT_SYNC_DEBOUNCE_SECS,
            auth_mode: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DailyJournalReminderConfig {
    pub enabled: bool,
    pub hour: u8,
    pub minute: u8,
}

impl Default for DailyJournalReminderConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            hour: 20,
            minute: 0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppLockConfig {
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pin_hash_b64: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pin_salt_b64: Option<String>,
    pub idle_lock_minutes: u32,
    pub allow_biometric: bool,
}

impl Default for AppLockConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            pin_hash_b64: None,
            pin_salt_b64: None,
            idle_lock_minutes: 5,
            allow_biometric: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StoredConfig {
    pub editor_font_family: String,
    pub ui_font_family: String,
    pub editor_font_size: f32,
    pub editor_line_height: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub editor_text_color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub editor_accent_color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_highlight_color: Option<String>,
    pub tab_size: usize,
    pub dark_mode: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub favorites: Vec<PathBuf>,
    pub favorite_categories: Vec<FavoriteCategory>,
    pub daily_reminder: DailyJournalReminderConfig,
    pub app_lock: AppLockConfig,
    pub sync: SyncConfig,
    #[serde(default = "default_check_updates_on_startup")]
    pub check_updates_on_startup: bool,
    #[serde(default)]
    pub startup_prompt_answered: bool,
    #[serde(default)]
    pub launch_on_startup: bool,
}

impl Default for StoredConfig {
    fn default() -> Self {
        Self {
            editor_font_family: if cfg!(target_os = "macos") {
                "Menlo".to_owned()
            } else if cfg!(windows) {
                "Cascadia Mono".to_owned()
            } else {
                "monospace".to_owned()
            },
            ui_font_family: ".SystemUIFont".to_owned(),
            editor_font_size: 15.0,
            editor_line_height: 24.0,
            editor_text_color: None,
            editor_accent_color: None,
            default_highlight_color: None,
            tab_size: 4,
            dark_mode: true,
            favorites: Vec::new(),
            favorite_categories: Vec::new(),
            daily_reminder: DailyJournalReminderConfig::default(),
            app_lock: AppLockConfig::default(),
            sync: SyncConfig::default(),
            check_updates_on_startup: true,
            startup_prompt_answered: false,
            launch_on_startup: false,
        }
    }
}

pub fn load_config_at(path: &Path) -> Result<StoredConfig, StorageError> {
    match std::fs::read_to_string(path) {
        Ok(raw) => {
            let mut cfg: StoredConfig = toml::from_str(&raw).map_err(|err| {
                StorageError::Io(std::io::Error::new(std::io::ErrorKind::InvalidData, err))
            })?;
            if !cfg.favorites.is_empty() {
                let legacy = std::mem::take(&mut cfg.favorites);
                if let Some(default_cat) = cfg
                    .favorite_categories
                    .iter_mut()
                    .find(|c| c.name == DEFAULT_FAVORITE_CATEGORY)
                {
                    for path in legacy {
                        if !default_cat.notes.contains(&path) {
                            default_cat.notes.push(path);
                        }
                    }
                } else {
                    cfg.favorite_categories.insert(
                        0,
                        FavoriteCategory {
                            name: DEFAULT_FAVORITE_CATEGORY.to_owned(),
                            notes: legacy,
                        },
                    );
                }
            }
            Ok(cfg)
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(StoredConfig::default()),
        Err(err) => Err(StorageError::from_io(path, err)),
    }
}

pub fn save_config_at(path: &Path, config: &StoredConfig) -> Result<(), StorageError> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent).map_err(|err| StorageError::from_io(path, err))?;
    }
    let toml_text = toml::to_string_pretty(config)
        .map_err(|err| StorageError::Io(std::io::Error::new(std::io::ErrorKind::InvalidData, err)))?;
    std::fs::write(path, toml_text.as_bytes()).map_err(|err| StorageError::from_io(path, err))
}

pub fn default_config_path() -> Option<PathBuf> {
    super::platform::app_config_dir().map(|dir| dir.join("config.toml"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_defaults_when_config_file_is_missing() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");

        let cfg = load_config_at(&path).unwrap();
        assert_eq!(cfg.sync.repo_name, "folio-notes");
        assert_eq!(cfg.sync.sync_folder, None);
        assert!(cfg.dark_mode);
    }

    #[test]
    fn roundtrips_sync_settings_to_toml_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested").join("config.toml");

        let cfg = StoredConfig {
            dark_mode: false,
            sync: SyncConfig {
                sync_folder: Some(PathBuf::from("C:/Notes")),
                repo_name: "my-notes".to_owned(),
                github_username: Some("octocat".to_owned()),
                auth_mode: Some(AuthMode::OAuthDeviceFlow),
                ..SyncConfig::default()
            },
            ..StoredConfig::default()
        };

        save_config_at(&path, &cfg).unwrap();
        let reloaded = load_config_at(&path).unwrap();
        assert_eq!(reloaded, cfg);
    }

    #[test]
    fn migrates_legacy_favorites_into_default_category_and_roundtrips_categories() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");

        std::fs::write(
            &path,
            "favorites = [\"C:/Notes/a.md\", \"C:/Notes/b.md\"]\n",
        )
        .unwrap();

        let migrated = load_config_at(&path).unwrap();
        assert!(migrated.favorites.is_empty());
        assert_eq!(
            migrated.favorite_categories,
            vec![FavoriteCategory {
                name: "Default".to_owned(),
                notes: vec![PathBuf::from("C:/Notes/a.md"), PathBuf::from("C:/Notes/b.md")],
            }]
        );

        let mut custom = migrated;
        custom.favorite_categories.push(FavoriteCategory {
            name: "Work".to_owned(),
            notes: vec![PathBuf::from("C:/Notes/work.md")],
        });
        save_config_at(&path, &custom).unwrap();
        let reloaded = load_config_at(&path).unwrap();
        assert_eq!(reloaded.favorite_categories.len(), 2);
        assert_eq!(reloaded.favorite_categories[1].name, "Work");
    }

    #[test]
    fn roundtrips_typography_and_color_defaults_and_stays_backwards_compatible() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");

        std::fs::write(&path, "editor_font_size = 17.5\ndark_mode = false\n").unwrap();
        let legacy = load_config_at(&path).unwrap();
        assert_eq!(legacy.editor_font_size, 17.5);
        assert_eq!(legacy.editor_text_color, None);

        let updated = StoredConfig {
            editor_font_family: "Georgia".to_owned(),
            editor_font_size: 18.0,
            editor_line_height: 28.0,
            editor_text_color: Some("#f8fafc".to_owned()),
            editor_accent_color: Some("#38bdf8".to_owned()),
            default_highlight_color: Some("#fef08a".to_owned()),
            ..legacy
        };
        save_config_at(&path, &updated).unwrap();
        let reloaded = load_config_at(&path).unwrap();
        assert_eq!(reloaded, updated);
    }

    #[test]
    fn update_preferences_default_on_and_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.toml");
        let legacy = load_config_at(&path).unwrap();
        assert!(legacy.check_updates_on_startup);
        assert!(!legacy.startup_prompt_answered);
        assert!(!legacy.launch_on_startup);

        let updated = StoredConfig {
            check_updates_on_startup: false,
            startup_prompt_answered: true,
            launch_on_startup: true,
            ..legacy
        };
        save_config_at(&path, &updated).unwrap();
        assert_eq!(load_config_at(&path).unwrap(), updated);
    }
}
