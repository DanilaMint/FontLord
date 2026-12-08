//! Отладочное логирование приложения.
//!
//! Включается переменной окружения `FONTLORD_LOG=<путь к файлу>`: сообщения
//! пишутся в этот файл (по умолчанию — `/tmp/fontlord-debug.log`). Если
//! переменная не задана, логирование выключено и ничего не стоит.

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

/// Путь к файлу журнала по умолчанию.
const DEFAULT_LOG_PATH: &str = "/tmp/fontlord-debug.log";

/// Инициализирует журнал: читает путь из `FONTLORD_LOG`.
///
/// Вызывать достаточно один раз при старте приложения.
pub fn init() {
    let path = std::env::var("FONTLORD_LOG").unwrap_or_else(|_| DEFAULT_LOG_PATH.to_string());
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
