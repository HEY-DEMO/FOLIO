use std::ops::{Deref, DerefMut};

use gpui::Global;
use serde::{Deserialize, Serialize};

use crate::storage::config_store::{
    StoredConfig, default_config_path, load_config_at, save_config_at,
};

/// Typed application settings backed by `config.toml`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Config(pub StoredConfig);

impl Deref for Config {
    type Target = StoredConfig;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl DerefMut for Config {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

impl Config {
    pub fn load_or_default() -> Self {
        let Some(path) = default_config_path() else {
            return Self::default();
        };
        load_config_at(&path).map(Self).unwrap_or_default()
    }

    pub fn persist(&self) {
        if let Some(path) = default_config_path() {
            let _ = save_config_at(&path, &self.0);
        }
    }
}

impl Global for Config {}
