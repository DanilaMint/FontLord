//! Форматы FontLord: чтение и запись файлов шрифтов и проектов.
//!
//! Крейт отвечает за сохранение проекта (zip-архив `.flproj`), экспорт
//! шрифтов в TTF/OTF/WOFF/WOFF2/EOT и декомпиляцию готовых шрифтов
//! в глифы проекта. Зависит только от `fontlord-core`, без GUI.

pub mod decompile;
pub mod export;
pub mod project_io;
