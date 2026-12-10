//! Отладочное логирование приложения.
//!
//! Включается переменной окружения `FONTLORD_LOG=<путь к файлу>`: сообщения
//! пишутся в этот файл (по умолчанию — `fontlord-debug.log` во временном
//! каталоге системы). Если переменная не задана, логирование выключено и
//! ничего не стоит.

use std::fmt::Arguments;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::sync::Mutex;
use std::sync::OnceLock;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

/// Приёмник сообщений.
static SINK: OnceLock<Option<Mutex<File>>> = OnceLock::new();

/// Время запуска: в каждое сообщение добавляется время с момента старта.
static STARTED: OnceLock<Instant> = OnceLock::new();

/// Имя файла журнала по умолчанию (во временном каталоге системы).
const DEFAULT_LOG_FILE: &str = "fontlord-debug.log";

/// Определяет путь к файлу журнала.
///
/// Значение из `FONTLORD_LOG` имеет приоритет; иначе берётся файл
/// `fontlord-debug.log` во временном каталоге системы: на Linux это `/tmp`,
/// на Windows — `%TEMP%`.
fn resolve_log_path(env_value: Option<String>) -> std::path::PathBuf {
    match env_value {
        Some(path) => path.into(),
        None => std::env::temp_dir().join(DEFAULT_LOG_FILE),
    }
}

/// Инициализирует журнал: читает путь из `FONTLORD_LOG`.
///
/// Вызывать достаточно один раз при старте приложения.
pub fn init() {
    let path = resolve_log_path(std::env::var("FONTLORD_LOG").ok());
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .ok();
    let _ = SINK.set(file.map(Mutex::new));
    let _ = STARTED.set(Instant::now());
}

/// Включено ли логирование.
pub fn enabled() -> bool {
    SINK.get().and_then(|sink| sink.as_ref()).is_some()
}

/// Записывает сообщение в журнал.
pub fn write(arguments: Arguments<'_>) {
    let Some(Some(sink)) = SINK.get() else {
        return;
    };
    let elapsed = STARTED
        .get()
        .map(|start| start.elapsed().as_secs_f64())
        .unwrap_or(0.0);
    let wall = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_secs_f64())
        .unwrap_or(0.0);
    let mut sink = match sink.lock() {
        Ok(sink) => sink,
        Err(poisoned) => poisoned.into_inner(),
    };
    let _ = writeln!(sink, "[{elapsed:8.3} | {wall:.3}] {arguments}");
    let _ = sink.flush();
}

/// Записывает сообщение в журнал, если логирование включено.
#[macro_export]
macro_rules! log_debug {
    ($($arg:tt)*) => {
        if $crate::logging::enabled() {
            $crate::logging::write(format_args!($($arg)*));
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Путь из `FONTLORD_LOG` используется без изменений.
    #[test]
    fn explicit_path_wins() {
        let path = resolve_log_path(Some("/var/log/fontlord.log".to_string()));
        assert_eq!(path, std::path::Path::new("/var/log/fontlord.log"));
    }

    /// Без переменной окружения журнал лежит во временном каталоге системы:
    /// на Windows это `%TEMP%`, а не несуществующий `/tmp`.
    #[test]
    fn default_path_is_in_temp_dir() {
        let path = resolve_log_path(None);
        assert_eq!(path.file_name().unwrap(), DEFAULT_LOG_FILE);
        assert_eq!(path.parent().unwrap(), std::env::temp_dir());
    }
}
