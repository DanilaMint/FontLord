//! Пиктограммы инструментов: встроенные SVG и их материализация на диске.
//!
//! Каталог установки приложения может быть доступен только для чтения, поэтому
//! встроенные пиктограммы сначала копируются в каталог конфигурации
//! (`<config>/icons/`), а уже оттуда читаются движком отрисовки.

use std::borrow::Cow;
use std::cell::RefCell;
use std::path::{Path, PathBuf};

use gpui::{AssetSource, SharedString};

use crate::settings::AppSettings;

/// Пиктограммы инструментов: имя файла и встроенное содержимое SVG.
///
/// Исходники лежат в общем каталоге `assets/icons/`, но каталог установки
/// может быть доступен только для чтения, поэтому пиктограммы копируются в
/// каталог конфигурации.
pub const ICON_SOURCES: &[(&str, &str)] = &[
    (
        "mouse-pointer-2.svg",
        include_str!("../../../../assets/icons/mouse-pointer-2.svg"),
    ),
    (
        "brush.svg",
        include_str!("../../../../assets/icons/brush.svg"),
    ),
    (
        "eraser.svg",
        include_str!("../../../../assets/icons/eraser.svg"),
    ),
    (
        "minus.svg",
        include_str!("../../../../assets/icons/minus.svg"),
    ),
    (
        "circle.svg",
        include_str!("../../../../assets/icons/circle.svg"),
    ),
    (
        "square.svg",
        include_str!("../../../../assets/icons/square.svg"),
    ),
    (
        "triangle.svg",
        include_str!("../../../../assets/icons/triangle.svg"),
    ),
    (
        "pen-tool.svg",
        include_str!("../../../../assets/icons/pen-tool.svg"),
    ),
    (
        "zoom-in.svg",
        include_str!("../../../../assets/icons/zoom-in.svg"),
    ),
    (
        "scan.svg",
        include_str!("../../../../assets/icons/scan.svg"),
    ),
];

/// Имя подкаталога с пиктограммами внутри каталога конфигурации.
const ICONS_DIR_NAME: &str = "icons";

thread_local! {
    /// Результат материализации пиктограмм: каталог с файлами (или `None`).
    static ICONS_DIR: RefCell<Option<Option<PathBuf>>> = const { RefCell::new(None) };

    /// Доступность файлов пиктограмм для источника ресурсов.
    static AVAILABLE: RefCell<std::collections::HashMap<String, bool>> =
        RefCell::new(std::collections::HashMap::new());
}

/// Каталог, в который кладутся пиктограммы.
fn icons_dir() -> Option<PathBuf> {
    AppSettings::config_dir().map(|dir| dir.join(ICONS_DIR_NAME))
}

/// Копирует встроенные пиктограммы в каталог конфигурации.
///
/// Результат кэшируется: файлы копируются только при первом обращении.
/// Если каталог недоступен для записи, возвращается `None` — вызывающий
/// покажет вместо пиктограммы текстовую подпись.
pub fn ensure_icons() -> Option<PathBuf> {
    ICONS_DIR.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some(cached) = cache.as_ref() {
            return cached.clone();
        }
        let prepared = materialize();
        *cache = Some(prepared.clone());
        prepared
    })
}

/// Копирование пиктограмм в каталог конфигурации.
fn materialize() -> Option<PathBuf> {
    let dir = icons_dir()?;
    std::fs::create_dir_all(&dir).ok()?;
    for (name, content) in ICON_SOURCES {
        let path = dir.join(name);
        // Файл перезаписывается, только если его содержимое изменилось:
        // иначе лишние записи на диск при каждом запуске.
        let needs_write = match std::fs::read_to_string(&path) {
            Ok(existing) => existing != *content,
            Err(_) => true,
        };
        if needs_write && std::fs::write(&path, content).is_err() {
            return None;
        }
    }
    Some(dir)
}

/// Путь к файлу пиктограммы (если файл доступен).
pub fn icon_path(name: &str) -> Option<PathBuf> {
    let dir = ensure_icons()?;
    let path = dir.join(name);
    if path.is_file() { Some(path) } else { None }
}

/// Может ли источник ресурсов отдать указанный файл.
///
/// Без настроенного источника ресурсов пиктограммы показать нечем, поэтому
/// вызывающий покажет текстовую подпись. Результат кэшируется: файл читается
/// один раз за сеанс работы.
pub fn asset_available(path: &Path, cx: &gpui::App) -> bool {
    let name = path.to_string_lossy().to_string();
    AVAILABLE.with(|cache| {
        if let Some(known) = cache.borrow().get(&name) {
            return *known;
        }
        let available = matches!(cx.asset_source().load(&name), Ok(Some(_)));
        cache.borrow_mut().insert(name, available);
        available
    })
}

/// Источник ресурсов приложения: отдаёт файлы по абсолютному пути.
///
/// Без него движок отрисовки не может показать SVG-пиктограммы.
pub struct FileAssetSource;

impl AssetSource for FileAssetSource {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        let path = Path::new(path);
        if !path.is_absolute() {
            return Ok(None);
        }
        match std::fs::read(path) {
            Ok(bytes) => Ok(Some(Cow::Owned(bytes))),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error.into()),
        }
    }

    fn list(&self, _path: &str) -> gpui::Result<Vec<SharedString>> {
        Ok(Vec::new())
    }
}
