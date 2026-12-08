//! Сохранение настроек приложения между сессиями.
//!
//! Настройки лежат в пользовательском каталоге конфигурации:
//! `$XDG_CONFIG_HOME/fontlord/settings.json` (или `~/.config/fontlord/`).
//! Файл записывается атомарно: сначала во временный файл, затем переименование,
//! поэтому прерванная запись не портит прошлые настройки.

use std::cell::RefCell;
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

thread_local! {
    /// Кэш выбранного каталога настроек: проверка записи выполняется один раз.
    static CONFIG_DIR: RefCell<Option<Option<PathBuf>>> = const { RefCell::new(None) };
}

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
    /// Выбирается первый каталог из списка, в который действительно можно
    /// записать: `$XDG_CONFIG_HOME/fontlord`, `~/.config/fontlord`,
    /// `~/.local/share/fontlord`, а при их недоступности — временный каталог.
    /// Проверка настоящей записи обязательна: каталог может существовать,
    /// но быть смонтирован только для чтения.
    pub fn config_dir() -> Option<PathBuf> {
        CONFIG_DIR.with(|cache| {
            let mut cache = cache.borrow_mut();
            if let Some(cached) = cache.as_ref() {
                return cached.clone();
            }
            let prepared = Self::config_dir_candidates()
                .into_iter()
                .find(|candidate| Self::is_writable_dir(candidate));
            *cache = Some(prepared.clone());
            prepared
        })
    }

    /// Возможные каталоги настроек в порядке предпочтения.
    fn config_dir_candidates() -> Vec<PathBuf> {
        let mut candidates = Vec::new();
        if let Some(dir) = std::env::var_os("XDG_CONFIG_HOME").filter(|dir| !dir.is_empty()) {
            candidates.push(PathBuf::from(dir).join(CONFIG_DIR_NAME));
        }
        if let Some(home) = std::env::var_os("HOME").filter(|home| !home.is_empty()) {
            let home = PathBuf::from(home);
            candidates.push(home.join(".config").join(CONFIG_DIR_NAME));
            candidates.push(home.join(".local").join("share").join(CONFIG_DIR_NAME));
        }
        // Последний вариант — временный каталог: настройки не переживут
        // перезагрузку, но приложение продолжит работать.
        let user = std::env::var("USER").unwrap_or_else(|_| "user".to_string());
        candidates.push(std::env::temp_dir().join(format!("{CONFIG_DIR_NAME}-{user}")));
        candidates
    }

    /// Проверяет, что в каталог можно записать: он создаётся, если его нет,
    /// и в него записывается пробный файл.
    ///
    /// Каталог может существовать и при этом быть смонтирован только для
    /// чтения — одной проверки существования мало.
    fn is_writable_dir(dir: &Path) -> bool {
        if std::fs::create_dir_all(dir).is_err() {
            return false;
        }
        let probe = dir.join(".fontlord-probe");
        match std::fs::write(&probe, b"probe") {
            Ok(()) => {
                let _ = std::fs::remove_file(&probe);
                true
            }
            Err(_) => false,
        }
    }

    /// Каталог, из которого читаются настройки.
    ///
    /// Приоритет у каталога, где файл настроек уже есть: иначе приложение
    /// ищет настройки не там, где их положили в прошлый раз. Если файла
    /// нет нигде, берётся первый доступный для записи каталог.
    pub fn settings_dir() -> Option<PathBuf> {
        for candidate in Self::config_dir_candidates() {
            if candidate.join(SETTINGS_FILE_NAME).is_file() {
                return Some(candidate);
            }
        }
        Self::config_dir()
    }

    /// Путь к файлу настроек для чтения.
    pub fn config_path() -> Option<PathBuf> {
        Some(Self::settings_dir()?.join(SETTINGS_FILE_NAME))
    }

    /// Путь к файлу настроек для записи.
    pub fn write_path() -> Option<PathBuf> {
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
    ///
    /// Запись идёт в первый доступный для записи каталог: если основной
    /// каталог конфигурации смонтирован только для чтения, настройки
    /// сохраняются в запасной каталог, а не теряются.
    pub fn save(&self) -> Result<(), String> {
        let Some(path) = Self::write_path() else {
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
    std::fs::create_dir_all(dir)
        .map_err(|error| format!("не удалось создать каталог настроек: {error}"))?;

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
    fn config_dir_is_writable() {
        let dir = AppSettings::config_dir().expect("каталог настроек доступен");
        assert!(
            dir.is_dir(),
            "каталог {} должен существовать",
            dir.display()
        );
        let probe = dir.join(".probe");
        std::fs::write(&probe, "probe").expect("каталог доступен для записи");
        let _ = std::fs::remove_file(&probe);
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
