//! Каталоги конфигов, сейвов и экспорта.

use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppPaths {
    config: PathBuf,
    saves: PathBuf,
    exports: PathBuf,
}

impl AppPaths {
    /// Каталоги платформы; при отсутствии домашней папки — относительные пути.
    pub fn discover() -> Self {
        match directories::ProjectDirs::from("", "", "AI_Game") {
            Some(dirs) => {
                let base = dirs.data_dir();
                Self {
                    config: base.join("config"),
                    saves: base.join("saves"),
                    exports: base.join("exports"),
                }
            }
            None => Self {
                config: PathBuf::from("config"),
                saves: PathBuf::from("saves"),
                exports: PathBuf::from("exports"),
            },
        }
    }

    pub fn config_dir(&self) -> &Path {
        &self.config
    }

    pub fn saves_dir(&self) -> &Path {
        &self.saves
    }

    pub fn exports_dir(&self) -> &Path {
        &self.exports
    }

    /// Создаёт все каталоги, если их нет.
    pub fn ensure(&self) -> std::io::Result<()> {
        for dir in [&self.config, &self.saves, &self.exports] {
            std::fs::create_dir_all(dir)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discover_returns_three_directories() {
        let paths = AppPaths::discover();
        assert!(!paths.config_dir().as_os_str().is_empty());
        assert!(!paths.saves_dir().as_os_str().is_empty());
        assert!(!paths.exports_dir().as_os_str().is_empty());
        assert_ne!(paths.saves_dir(), paths.exports_dir());
    }
}
