use crate::model::Settings;
use anyhow::{Context, Result};
use directories::ProjectDirs;
use std::fs;
use std::path::{Path, PathBuf};

pub struct ConfigStore {
    path: PathBuf,
}

impl ConfigStore {
    pub fn default_path() -> Result<PathBuf> {
        let dirs = ProjectDirs::from("io.github", "winclip", "winclip")
            .context("Could not determine XDG config directory")?;
        Ok(dirs.config_dir().join("config.toml"))
    }

    pub fn data_dir() -> Result<PathBuf> {
        let dirs = ProjectDirs::from("io.github", "winclip", "winclip")
            .context("Could not determine XDG data directory")?;
        Ok(dirs.data_dir().to_path_buf())
    }

    pub fn cache_dir() -> Result<PathBuf> {
        let dirs = ProjectDirs::from("io.github", "winclip", "winclip")
            .context("Could not determine XDG cache directory")?;
        Ok(dirs.cache_dir().to_path_buf())
    }

    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn open_default() -> Result<Self> {
        Ok(Self::new(Self::default_path()?))
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn load(&self) -> Settings {
        match fs::read_to_string(&self.path) {
            Ok(content) => toml::from_str::<Settings>(&content).unwrap_or_default(),
            Err(_) => Settings::default(),
        }
    }

    pub fn save(&self, settings: &Settings) -> Result<()> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        let encoded = toml::to_string_pretty(settings)?;
        let tmp = self.path.with_extension("toml.tmp");
        fs::write(&tmp, encoded)?;
        fs::rename(&tmp, &self.path)?;
        Ok(())
    }
}
