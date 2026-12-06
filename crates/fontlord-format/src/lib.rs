//! Форматы FontLord: чтение и запись файлов шрифтов и проектов.
//!
//! Крейт отвечает за сохранение проекта (zip-архив `.flproj`), экспорт
//! шрифтов в TTF/OTF/WOFF/WOFF2/EOT и декомпиляцию готовых шрифтов
//! в глифы проекта. Зависит только от `fontlord-core`, без GUI.
//!
//! # Публичный API
//!
//! * [`project_io`] — хранение проекта: [`project_io::save_project`] и
//!   [`project_io::load_project`] работают с файлом `.flproj`,
//!   [`project_io::project_to_bytes`] и [`project_io::project_from_bytes`] —
//!   с байтами архива;
//! * [`export`] — экспорт проекта в шрифт: [`export::export_project`]
//!   возвращает байты файла нужного формата ([`export::ExportFormat`]),
//!   а [`export::export_project_to_file`] записывает их на диск;
//! * [`decompile`] — импорт готового шрифта в проект:
//!   [`decompile::decompile_font`] разбирает байты, а
//!   [`decompile::decompile_font_from_file`] читает файл
//!   ([`decompile::DecompileFormat`] задаёт формат).
//!
//! Все функции возвращают `Result` с понятным сообщением об ошибке:
//! битые или чужие данные приводят к ошибке, а не к панике.

pub mod decompile;
pub mod export;
pub mod project_io;
