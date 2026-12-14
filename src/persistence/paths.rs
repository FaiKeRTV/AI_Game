//! Каталоги конфигов, сейвов и экспорта.
//!
//! По умолчанию используется переносимый режим: все данные хранятся рядом с
//! исполняемым файлом (папки `config`, `saves`, `exports`, `assets`).
//! Музыка хранится в `assets/music/`. Это позволяет раздавать игру как単一 EXE-файл вместе с данными.

use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppPaths {
    base: PathBuf,
    config: PathBuf,
    saves: PathBuf,
    exports: PathBuf,
    assets: PathBuf,
    music: PathBuf,
}

impl AppPaths {
    /// Определяет базовый каталог приложения.
    ///
    /// Приоритет:
    /// 1. Папка с исполняемым файлом (переносимый режим) — если удалось определить.
    /// 2. Системная папка данных (`AppData\Roaming\AI_Game` на Windows) — фолбэк.
    /// 3. Относительные пути в текущей рабочей директории — последний фолбэк.
    pub fn discover() -> Self {
        // Пытаемся получить папку с EXE (переносимый режим)
        let base = std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(|p| p.to_path_buf()))
            .unwrap_or_else(|| {
                // Фолбэк: системная папка данных через directories crate
                directories::ProjectDirs::from("", "", "AI_Game")
                    .map(|dirs| dirs.data_dir().to_path_buf())
                    .unwrap_or_else(|| PathBuf::from("."))
            });

        let assets = base.join("assets");
        Self {
            config: base.join("config"),
            saves: base.join("saves"),
            exports: base.join("exports"),
            assets: assets.clone(),
            music: assets.join("music"),
            base,
        }
    }

    /// Базовая папка приложения (где лежит EXE или системная папка данных).
    pub fn base_dir(&self) -> &Path {
        &self.base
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

    /// Папка с ассетами (assets/).
    pub fn assets_dir(&self) -> &Path {
        &self.assets
    }

    /// Папка с музыкальными файлами (assets/music/).
    pub fn music_dir(&self) -> &Path {
        &self.music
    }

    /// Создаёт все каталоги, если их нет.
    pub fn ensure(&self) -> std::io::Result<()> {
        for dir in [&self.config, &self.saves, &self.exports, &self.assets, &self.music] {
            std::fs::create_dir_all(dir)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discover_returns_five_directories() {
        let paths = AppPaths::discover();
        assert!(!paths.config_dir().as_os_str().is_empty());
        assert!(!paths.saves_dir().as_os_str().is_empty());
        assert!(!paths.exports_dir().as_os_str().is_empty());
        assert!(!paths.assets_dir().as_os_str().is_empty());
        assert!(!paths.music_dir().as_os_str().is_empty());
        assert_ne!(paths.saves_dir(), paths.exports_dir());
        assert_ne!(paths.music_dir(), paths.saves_dir());
    }

    #[test]
    fn music_dir_is_under_assets() {
        let paths = AppPaths::discover();
        assert!(paths.music_dir().starts_with(paths.assets_dir()));
    }

    #[test]
    fn assets_dir_is_under_base() {
        let paths = AppPaths::discover();
        assert!(paths.assets_dir().starts_with(paths.base_dir()));
    }
}
