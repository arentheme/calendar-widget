use std::fs::{File, OpenOptions};
use std::io::Write;
use std::sync::Mutex;

const MAX_BYTES: u64 = 256 * 1024;

static FILE: Mutex<Option<File>> = Mutex::new(None);

#[derive(Clone, Copy)]
pub enum Level {
    Info,
    Warn,
    Error,
}

pub fn write(level: Level, msg: &str) {
    let Ok(mut guard) = FILE.lock() else { return };
    let dir = crate::config::dir();
    let path = dir.join("log.txt");
    if guard.as_ref().and_then(|f| f.metadata().ok()).is_some_and(|m| m.len() > MAX_BYTES) {
        *guard = None;
        let _ = std::fs::rename(&path, dir.join("log.old.txt"));
    }
    if guard.is_none() {
        let _ = std::fs::create_dir_all(&dir);
        *guard = OpenOptions::new().create(true).append(true).open(&path).ok();
    }
    let Some(file) = guard.as_mut() else { return };
    let tag = match level {
        Level::Info => "INFO ",
        Level::Warn => "WARN ",
        Level::Error => "ERROR",
    };
    let now = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
    let msg = msg.replace(['\r', '\n'], " ");
    let _ = writeln!(file, "{now} {tag} {msg}");
}

pub fn install_panic_hook() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let location = info.location().map(|l| format!(" at {}:{}", l.file(), l.line())).unwrap_or_default();
        let payload = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_default();
        let thread = std::thread::current().name().unwrap_or("unnamed").to_string();
        write(Level::Error, &format!("crash in thread '{thread}'{location}: {payload}"));
        default(info);
    }));
}

macro_rules! info {
    ($($arg:tt)*) => { $crate::applog::write($crate::applog::Level::Info, &format!($($arg)*)) };
}
macro_rules! warning {
    ($($arg:tt)*) => { $crate::applog::write($crate::applog::Level::Warn, &format!($($arg)*)) };
}
macro_rules! error {
    ($($arg:tt)*) => { $crate::applog::write($crate::applog::Level::Error, &format!($($arg)*)) };
}
pub(crate) use {error, info, warning};
