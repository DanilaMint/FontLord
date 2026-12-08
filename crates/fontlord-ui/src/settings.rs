//! Сохранение настроек приложения между сессиями.
//!
//! Настройки лежат в пользовательском каталоге конфигурации:
//! `$XDG_CONFIG_HOME/fontlord/settings.json` (или `~/.config/fontlord/`).
//! Файл записывается атомарно: сначала во временный файл, затем переименование,
//! поэтому прерванная запись не портит прошлые настройки.

use std::path::{Path, PathBuf};

use fontlord_core::document::{Language, ThemeKind};
use fontlord_core::tools::OptimizationMode;
use serde::{Deserialize, Serialize};

use crate::dock::DockLayout;

/// Версия формата файла настроек.
pub const SETTINGS_VERSION: u32 = 1;

/// Имя каталога с настройками внутри каталога конфигурации.
const CONFIG_DIR_NAME: &str = "fontlord";

/// Имя файла настроек.
const SETTINGS_FILE_NAME: &str = "settings.json";

/// Настройки приложения, сохраняемые между сессиями.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AppSettings {
    /// Версия формата: нужна для будущей совместимости.
    #[serde(default = "default_version")]
    pub version: u32,
    /// Язык интерфейса.
    #[serde(default = "default_language")]
    pub language: Language,
    /// Тема оформления.
    #[serde(default = "default_theme")]
    pub theme: ThemeKind,
    /// Режим оптимизации росчерка кисти.
    #[serde(default)]
    pub optimization: OptimizationMode,
    /// Раскладка дока: области, порядок панелей и их ширины.
    #[serde(default)]
    pub layout: DockLayout,
}

fn default_version() -> u32 {
    SETTINGS_VERSION
}

/// Язык по умолчанию: английский.
fn default_language() -> Language {
    Language::English
}

/// Тема по умолчанию: системная.
fn default_theme() -> ThemeKind {
    ThemeKind::System
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            version: SETTINGS_VERSION,
            language: Language::English,
            theme: ThemeKind::System,
            optimization: OptimizationMode::default(),
            layout: DockLayout::default(),
        }
    }
}

impl AppSettings {
    /// Каталог с настройками приложения.
    ///
    /// Используется `$XDG_CONFIG_HOME`, если переменная задана, иначе
    /// `~/.config`. Если домашний каталог недоступен, настройки не сохраняются,
    /// но приложение продолжает работать.
    pub fn config_dir() -> Option<PathBuf> {
        if let Some(dir) = std::env::var_os("XDG_CONFIG_HOME") {
            let dir = PathBuf::from(dir);
            if !dir.as_os_str().is_empty() {
                return Some(dir.join(CONFIG_DIR_NAME));
            }
        }
        let home = std::env::var_os("HOME")?;
        let home = PathBuf::from(home);
        if home.as_os_str().is_empty() {
            return None;
        }
        Some(home.join(".config").join(CONFIG_DIR_NAME))
    }

    /// Путь к файлу настроек.
    pub fn config_path() -> Option<PathBuf> {
        Some(Self::config_dir()?.join(SETTINGS_FILE_NAME))
    }

    /// Загружает настройки из файла.
    ///
    /// Отсутствующий файл — обычная ситуация (первый запуск), поэтому
    /// возвращаются значения по умолчанию. Битый файл — ошибка: вызывающий
    /// покажет её пользователю и продолжит работу с настройками по умолчанию.
    pub fn load() -> Result<Self, String> {
        let Some(path) = Self::config_path() else {
            return Ok(Self::default());
        };
        load_from(&path)
    }

    /// Сохраняет настройки в файл.
    pub fn save(&self) -> Result<(), String> {
        let Some(path) = Self::config_path() else {
            return Err("не удалось определить каталог конфигурации".to_string());
        };
        save_to(self, &path)
    }
}

/// Загрузка настроек из указанного файла.
pub fn load_from(path: &Path) -> Result<AppSettings, String> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(AppSettings::default());
        }
        Err(error) => {
            return Err(format!("не удалось прочитать настройки: {error}"));
        }
    };
    serde_json::from_str(&text).map_err(|error| format!("не удалось разобрать настройки: {error}"))
}

/// Запись настроек в указанный файл.
pub fn save_to(settings: &AppSettings, path: &Path) -> Result<(), String> {
    let Some(dir) = path.parent() else {
        return Err("неверный путь к файлу настроек".to_string());
    };
    std::fs::create_dir_all(dir).map_err(|error| {
        format!("не удалось создать каталог настроек: {error}")
    })?;

    let json = serde_json::to_string_pretty(settings)
        .map_err(|error| format!("не удалось подготовить настройки: {error}"))?;

    // Запись идёт во временный файл: прерванная запись не портит прошлые настройки.
    let temporary = path.with_extension("json.tmp");
    std::fs::write(&temporary, json.as_bytes())
        .map_err(|error| format!("не удалось записать настройки: {error}"))?;
    std::fs::rename(&temporary, path).map_err(|error| {
        let _ = std::fs::remove_file(&temporary);
        format!("не удалось сохранить настройки: {error}")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_file_gives_default_settings() {
        let path = std::env::temp_dir().join("fontlord-settings-missing.json");
        let _ = std::fs::remove_file(&path);
        let settings = load_from(&path).expect("отсутствующий файл — дефолт");
        assert_eq!(settings, AppSettings::default());
    }

    #[test]
    fn settings_round_trip_through_file() {
        let path = std::env::temp_dir().join("fontlord-settings-round-trip.json");
        let settings = AppSettings {
            language: Language::Russian,
            theme: ThemeKind::Dark,
            optimization: OptimizationMode::Aggressive,
            ..AppSettings::default()
        };

        save_to(&settings, &path).expect("настройки сохраняются");
        let loaded = load_from(&path).expect("настройки читаются");
        assert_eq!(loaded, settings);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn broken_file_reports_error() {
        let path = std::env::temp_dir().join("fontlord-settings-broken.json");
        std::fs::write(&path, "{ это не json").expect("файл записан");
        let error = load_from(&path).expect_err("битый файл — ошибка");
        assert!(error.contains("настройки"));
        let _ = std::fs::remove_file(&path);
    }
}
