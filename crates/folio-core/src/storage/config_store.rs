use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::error::StorageError;

pub const DEFAULT_SYNC_REPO_NAME: &str = "markdown-notepad-notes";
pub const DEFAULT_SYNC_DEBOUNCE_SECS: u64 = 45;
pub const DEFAULT_FAVORITE_CATEGORY: &str = "Default";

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

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StoredConfig {
    pub editor_font_family: String,
    pub ui_font_family: String,
    pub editor_font_size: f32,
    pub editor_line_height: f32,
    pub tab_size: usize,
    pub dark_mode: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub favorites: Vec<PathBuf>,
    pub favorite_categories: Vec<FavoriteCategory>,
    pub sync: SyncConfig,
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
            tab_size: 4,
            dark_mode: true,
            favorites: Vec::new(),
            favorite_categories: Vec::new(),
            sync: SyncConfig::default(),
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
        assert_eq!(cfg.sync.repo_name, "markdown-notepad-notes");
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
}
