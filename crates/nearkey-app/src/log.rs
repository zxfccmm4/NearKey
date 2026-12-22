//! Append-only local log. Never write passwords or other secrets here.

use chrono::Utc;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::mpsc::{self, Sender};
use std::sync::OnceLock;
use std::thread;

fn log_file_path() -> PathBuf {
    let home = std::env::var_os("HOME").unwrap_or_default();
    PathBuf::from(home)
        .join("Library/Logs/NearKey")
        .join("nearkey.log")
}

fn sender() -> &'static Sender<String> {
    static TX: OnceLock<Sender<String>> = OnceLock::new();
    TX.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<String>();
        let path = log_file_path();
        thread::Builder::new()
            .name("nearkey-log".into())
            .spawn(move || {
                while let Ok(line) = rx.recv() {
                    if let Some(parent) = path.parent() {
                        let _ = fs::create_dir_all(parent);
                    }
                    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&path) {
                        let _ = file.write_all(line.as_bytes());
                    }
                }
            })
            .expect("spawn log thread");
        tx
    })
}

pub fn write(category: &str, message: &str) {
    let stamp = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    let line = format!("{stamp} [{category}] {message}\n");
    let _ = sender().send(line);
}
